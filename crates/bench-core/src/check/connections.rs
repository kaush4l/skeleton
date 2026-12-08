//! The connection checks: does each joined pair of pins fit, physically and electrically?

use crate::bench::{Bench, PinAt};
use crate::check::{Family, Finding, Severity, evidence_for};
use crate::part::{DataRole, PinKind, PowerRole};
use crate::source::{fmt_num, range_stricter, range_text, volts_text};

fn problem(check: &str, message: String) -> Finding {
  Finding::new(Severity::Problem, Family::Connections, check, message, Vec::new())
}

/// Every pin on the bench, in placement order then pin order.
fn all_pins(bench: &Bench) -> Vec<PinAt> {
  let mut found = Vec::new();
  for (placed, placement) in bench.placed.iter().enumerate() {
    for pin in 0..placement.part.pins.len() {
      found.push(PinAt { placed, pin });
    }
  }
  found
}

fn labels(bench: &Bench, ends: &[PinAt]) -> String {
  // `map(|&at| ...)` is a closure (Java lambda) in an iterator chain (a stream); `collect()` gathers it into a Vec.
  let names: Vec<String> = ends.iter().map(|&at| bench.label(at)).collect();
  names.join(", ")
}

// The pin at the other end of each join touching `at`, in join order.
fn other_ends(bench: &Bench, at: PinAt) -> Vec<PinAt> {
  bench.joins_at(at).into_iter().map(|(_, other)| other).collect()
}

/// Pins join only to a pin of the matching kind: power out to power in, TX to RX, and so on.
pub fn pin_kind_fit(bench: &Bench) -> Vec<Finding> {
  let mut found = Vec::new();
  for join in &bench.joins {
    let (kind_a, kind_b) = (bench.pin(join.a).kind, bench.pin(join.b).kind);
    if kinds_fit(kind_a, kind_b) {
      continue;
    }
    found.push(problem(
      "pin-kind",
      format!("{} ({}) can't join {} ({})", bench.label(join.a), kind_a.name(), bench.label(join.b), kind_b.name()),
    ));
  }
  found
}

fn kinds_fit(a: PinKind, b: PinKind) -> bool {
  // `use PinKind::*` imports every variant, so `Ground` can be written without `PinKind::` (Java: static import).
  use PinKind::*;
  // `matches!` is a pattern test returning bool (Java: a switch that yields true/false).
  let same_kind = a == b && matches!(a, Ground | I2c | UsbC | MotorTerminal);
  same_kind
    || matches!(
      (a, b),
      (PowerOut, PowerIn) | (PowerIn, PowerOut) | (LogicOut, LogicIn) | (LogicIn, LogicOut) | (UartTx, UartRx) | (UartRx, UartTx)
    )
}

/// A link end's plug must be the pin's socket, or `bare` where the pin has no socket.
pub fn plug_fit(bench: &Bench) -> Vec<Finding> {
  let mut found = Vec::new();
  for join in &bench.joins {
    for (i, at) in [join.a, join.b].into_iter().enumerate() {
      // `let ... else`: bind on a match, otherwise run the block, which must leave (a guard clause).
      let Some(end) = join.link.ends.get(i) else { continue };
      // `as_deref`: Option<String> -> Option<&str>, borrowing instead of copying.
      let socket = bench.pin(at).socket.as_deref();
      if end.plug == socket.unwrap_or("bare") {
        continue;
      }
      found.push(problem(
        "plug-fit",
        format!("{} end {} is a {} plug; {} takes {}", join.link.id, i, end.plug, bench.label(at), socket.unwrap_or("bare wire")),
      ));
    }
  }
  found
}

/// A socket takes one plug; two or more joins on it is a Problem.
pub fn socket_taken(bench: &Bench) -> Vec<Finding> {
  let mut found = Vec::new();
  for at in all_pins(bench) {
    if bench.pin(at).socket.is_none() {
      continue;
    }
    let others = other_ends(bench, at);
    if others.len() < 2 {
      continue;
    }
    found.push(problem(
      "socket-taken",
      format!("{} is one socket; {} plugs connect to it: {}", bench.label(at), others.len(), labels(bench, &others)),
    ));
  }
  found
}

/// One USB-C port can't take power from one end and data from another.
pub fn usb_c_roles(bench: &Bench) -> Vec<Finding> {
  let mut found = Vec::new();
  for at in all_pins(bench) {
    if bench.pin(at).kind != PinKind::UsbC {
      continue;
    }
    let others = other_ends(bench, at);
    if others.len() < 2 {
      continue;
    }
    let Some(source) = others.iter().copied().find(|&o| bench.pin(o).power == PowerRole::Source) else {
      continue;
    };
    let data_ends: Vec<PinAt> = others.iter().copied().filter(|&o| o != source && bench.pin(o).data != DataRole::None).collect();
    if data_ends.is_empty() {
      continue;
    }
    found.push(problem(
      "usb-c-shared-roles",
      format!(
        "{} would take power from {} and data from {} through one port",
        bench.label(at),
        bench.label(source),
        labels(bench, &data_ends)
      ),
    ));
  }
  found
}

/// A pin that gives a voltage must give one inside the range the joined pin accepts.
pub fn level_mismatch(bench: &Bench) -> Vec<Finding> {
  let mut found = Vec::new();
  for join in &bench.joins {
    found.extend(level_finding(bench, join.a, join.b));
    found.extend(level_finding(bench, join.b, join.a));
  }
  found
}

// One direction: `giver` gives a voltage, `taker` accepts a range. None when it fits cleanly.
fn level_finding(bench: &Bench, giver: PinAt, taker: PinAt) -> Option<Finding> {
  // `?` on an Option returns None from this function at once when the value is missing.
  let gives = bench.pin(giver).gives.as_ref()?;
  let accepts = bench.pin(taker).accepts.as_ref()?;
  let given = gives.pick(bench.trust(giver), |a, b| a.volts < b.volts);
  let taken = accepts.pick(bench.trust(taker), range_stricter);
  let volts = given.value.volts;
  let range = taken.value;
  let in_range = volts >= range.min_volts && volts <= range.max_volts;
  let disagree = !given.disagree.is_empty() || !taken.disagree.is_empty();
  if in_range && !disagree {
    return None;
  }
  let mut message = format!(
    "{} gives {} V; {} accepts {}–{} V",
    bench.label(giver),
    fmt_num(volts),
    bench.label(taker),
    fmt_num(range.min_volts),
    fmt_num(range.max_volts)
  );
  let severity = if in_range {
    message.push_str("; sources disagree");
    Severity::Note
  } else {
    Severity::Problem
  };
  let evidence = vec![
    evidence_for(bench, giver, format!("{} gives {}", bench.label(giver), volts_text(given.value)), &given),
    evidence_for(bench, taker, format!("{} accepts {}", bench.label(taker), range_text(taken.value)), &taken),
  ];
  Some(Finding::new(severity, Family::Connections, "level-mismatch", message, evidence))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::bench::{Bench, resolve};
  use crate::build::parse_build;
  use crate::check::{Finding, Severity, evidence_for};
  use crate::library::Library;
  use crate::part::parse_part;
  use crate::source::Fidelity;

  const WIRE: &str = "id = \"wire\"\nname = \"Wire\"\nkind = \"link\"\n\
        ends = [{ plug = \"bare\" }, { plug = \"bare\" }]\n";
  const CABLE: &str = "id = \"cable\"\nname = \"Cable\"\nkind = \"link\"\n\
        ends = [{ plug = \"usb-c\" }, { plug = \"usb-c\" }]\n";

  // A part with sources "s" (with a url) and "t", and the given pin tables.
  fn part(id: &str, pins: &str) -> String {
    format!(
      "id = \"{id}\"\nname = \"{id}\"\nkind = \"device\"\n\
             [[sources]]\nid = \"s\"\nurl = \"https://example.test/{id}\"\n\
             [[sources]]\nid = \"t\"\nwhat = \"a test source\"\n{pins}"
    )
  }

  fn claim(body: &str) -> String {
    format!("{body}fidelity = \"estimated\"\nsource = \"s\"\n")
  }

  // Builds a bench: `places` are (name, part id, trust), `joins` are (a, b, link id).
  fn bench_of(parts: &[String], places: &[(&str, &str, &str)], joins: &[(&str, &str, &str)]) -> Bench {
    let mut texts: Vec<String> = parts.to_vec();
    texts.push(WIRE.to_string());
    texts.push(CABLE.to_string());
    // `map(|t| ...)` is a closure (Java lambda); `collect()` gathers the iterator into a Vec.
    let library = Library::new(texts.iter().map(|t| parse_part(t).unwrap()).collect()).unwrap();
    let mut build = "name = \"b\"\nlibrary = \"x\"\n".to_string();
    for (name, part_id, trust) in places {
      build += &format!("[[place]]\nname = \"{name}\"\npart = \"{part_id}\"\n");
      if !trust.is_empty() {
        build += &format!("trust = \"{trust}\"\n");
      }
    }
    for (a, b, link) in joins {
      build += &format!("[[connect]]\na = \"{a}\"\nb = \"{b}\"\nlink = \"{link}\"\n");
    }
    resolve(&parse_build(&build).unwrap(), &library).unwrap()
  }

  fn messages(findings: &[Finding]) -> Vec<&str> {
    findings.iter().map(|f| f.message.as_str()).collect()
  }

  #[test]
  fn pin_kind_fit_flags_power_to_ground() {
    let pwr = part("pwr", "[[pins]]\nname = \"vout\"\nkind = \"power-out\"\n");
    let gnd = part("gnd", "[[pins]]\nname = \"g\"\nkind = \"ground\"\n");
    let bench = bench_of(&[pwr, gnd], &[("pwr", "pwr", ""), ("dev", "gnd", "")], &[("pwr.vout", "dev.g", "wire")]);
    let found = pin_kind_fit(&bench);
    assert_eq!(messages(&found), vec!["pwr.vout (power-out) can't join dev.g (ground)"]);
    assert_eq!(found[0].severity, Severity::Problem);
    assert_eq!(found[0].check, "pin-kind");
  }

  #[test]
  fn plug_fit_flags_bare_into_usb_c() {
    let a = part("a", "[[pins]]\nname = \"usb_c\"\nkind = \"usb-c\"\nsocket = \"usb-c\"\n");
    let b = part("b", "[[pins]]\nname = \"pad\"\nkind = \"usb-c\"\n");
    let bench = bench_of(&[a, b], &[("a", "a", ""), ("b", "b", "")], &[("a.usb_c", "b.pad", "wire")]);
    let found = plug_fit(&bench);
    assert_eq!(messages(&found), vec!["wire end 0 is a bare plug; a.usb_c takes usb-c"]);
    assert_eq!(found[0].check, "plug-fit");
  }

  #[test]
  fn socket_taken_counts_three() {
    let socket = "[[pins]]\nname = \"usb_c\"\nkind = \"usb-c\"\nsocket = \"usb-c\"\n";
    let parts = [
      part("ventuno-q", socket),
      part("anker-a1340", "[[pins]]\nname = \"usb_c1\"\nkind = \"usb-c\"\nsocket = \"usb-c\"\n"),
      part("screen", socket),
      part("hub", "[[pins]]\nname = \"upstream\"\nkind = \"usb-c\"\nsocket = \"usb-c\"\n"),
    ];
    let places = [("ventuno", "ventuno-q", ""), ("anker", "anker-a1340", ""), ("screen", "screen", ""), ("hub", "hub", "")];
    let joins =
      [("ventuno.usb_c", "anker.usb_c1", "cable"), ("screen.usb_c", "ventuno.usb_c", "cable"), ("ventuno.usb_c", "hub.upstream", "cable")];
    let found = socket_taken(&bench_of(&parts, &places, &joins));
    assert_eq!(messages(&found), vec!["ventuno.usb_c is one socket; 3 plugs connect to it: anker.usb_c1, screen.usb_c, hub.upstream"]);
    assert_eq!(found[0].check, "socket-taken");
  }

  fn roles_parts() -> Vec<String> {
    let port = |extra: &str| format!("[[pins]]\nname = \"usb_c\"\nkind = \"usb-c\"\nsocket = \"usb-c\"\n{extra}");
    vec![
      part("board", &port("power = \"sink\"\ndata = \"host\"\n")),
      part("pack", &port("power = \"source\"\n")),
      part("screen", &port("data = \"display-sink\"\n")),
    ]
  }

  const ROLE_PLACES: [(&str, &str, &str); 3] = [("board", "board", ""), ("pack", "pack", ""), ("screen", "screen", "")];

  #[test]
  fn usb_c_roles_flags_power_and_data_from_different_parts() {
    let joins = [("board.usb_c", "pack.usb_c", "cable"), ("board.usb_c", "screen.usb_c", "cable")];
    let found = usb_c_roles(&bench_of(&roles_parts(), &ROLE_PLACES, &joins));
    assert_eq!(messages(&found), vec!["board.usb_c would take power from pack.usb_c and data from screen.usb_c through one port"]);
    assert_eq!(found[0].check, "usb-c-shared-roles");
  }

  #[test]
  fn usb_c_roles_ignores_single_join() {
    let joins = [("board.usb_c", "pack.usb_c", "cable")];
    assert!(usb_c_roles(&bench_of(&roles_parts(), &ROLE_PLACES, &joins)).is_empty());
  }

  // A 3.3 V giver and a taker accepting `min`-5 V (plus any extra TOML under its accepts table).
  fn level_parts(accepts_extra: &str, min: &str) -> Vec<String> {
    let giver =
      part("driver-b", &format!("[[pins]]\nname = \"m1_enc_vcc\"\nkind = \"power-out\"\n[pins.gives]\n{}", claim("volts = 3.3\n")));
    let taker = part(
      "motor-b",
      &format!(
        "[[pins]]\nname = \"hall_vcc\"\nkind = \"power-in\"\n[pins.accepts]\n{}{accepts_extra}",
        claim(&format!("min_volts = {min}\nmax_volts = 5.0\n"))
      ),
    );
    vec![giver, taker]
  }

  fn level_bench(parts: &[String], trust: &str) -> Bench {
    let places = [("driver", "driver-b", ""), ("m1", "motor-b", trust)];
    bench_of(parts, &places, &[("driver.m1_enc_vcc", "m1.hall_vcc", "wire")])
  }

  #[test]
  fn level_mismatch_flags_3v3_into_3v5_min() {
    let found = level_mismatch(&level_bench(&level_parts("", "3.5"), ""));
    assert_eq!(messages(&found), vec!["driver.m1_enc_vcc gives 3.3 V; m1.hall_vcc accepts 3.5–5 V"]);
    assert_eq!(found[0].severity, Severity::Problem);
    assert_eq!(found[0].check, "level-mismatch");
    assert_eq!(found[0].evidence.len(), 2);
    assert!(found[0].evidence.iter().all(|e| e.fidelity == Fidelity::Estimated));
    assert_eq!(found[0].evidence[0].url.as_deref(), Some("https://example.test/driver-b"));
    assert_eq!(found[0].evidence[0].what, "driver.m1_enc_vcc gives 3.3 V");
    assert_eq!(found[0].evidence[1].what, "m1.hall_vcc accepts 3.5–5 V");
  }

  #[test]
  fn level_mismatch_passes_3v3_into_3v3_min() {
    assert!(level_mismatch(&level_bench(&level_parts("", "3.3"), "")).is_empty());
  }

  #[test]
  fn level_mismatch_note_when_sources_disagree_but_fit() {
    let other = "[[pins.accepts.others]]\nmin_volts = 3.5\nmax_volts = 5.0\nfidelity = \"estimated\"\nsource = \"t\"\n";
    let found = level_mismatch(&level_bench(&level_parts(other, "3.3"), "s"));
    assert_eq!(messages(&found), vec!["driver.m1_enc_vcc gives 3.3 V; m1.hall_vcc accepts 3.3–5 V; sources disagree"]);
    assert_eq!(found[0].severity, Severity::Note);
    let note = found[0].evidence[1].note.as_deref().unwrap();
    assert_eq!(note, "other sources disagree: t");
  }

  #[test]
  fn plug_fit_checks_end_1() {
    let a = part("a", "[[pins]]\nname = \"pad\"\nkind = \"usb-c\"\n");
    let b = part("b", "[[pins]]\nname = \"usb_c\"\nkind = \"usb-c\"\nsocket = \"usb-c\"\n");
    let bench = bench_of(&[a, b], &[("a", "a", ""), ("b", "b", "")], &[("a.pad", "b.usb_c", "wire")]);
    assert_eq!(messages(&plug_fit(&bench)), vec!["wire end 1 is a bare plug; b.usb_c takes usb-c"]);
  }

  #[test]
  fn plug_fit_flags_wrong_socket() {
    let a = part("a", "[[pins]]\nname = \"jack\"\nkind = \"power-in\"\nsocket = \"barrel\"\n");
    let b = part("b", "[[pins]]\nname = \"usb_c\"\nkind = \"usb-c\"\nsocket = \"usb-c\"\n");
    let bench = bench_of(&[a, b], &[("a", "a", ""), ("b", "b", "")], &[("a.jack", "b.usb_c", "cable")]);
    assert_eq!(messages(&plug_fit(&bench)), vec!["cable end 0 is a usb-c plug; a.jack takes barrel"]);
  }

  #[test]
  fn pin_kind_fit_allows_valid_pairs() {
    let pin = |name: &str, kind: &str| format!("[[pins]]\nname = \"{name}\"\nkind = \"{kind}\"\n");
    let parts = [
      part("p", &(pin("tx", "uart-tx") + &pin("rx", "uart-rx") + &pin("out", "power-out"))),
      part("q", &(pin("tx", "uart-tx") + &pin("rx", "uart-rx") + &pin("in", "power-in"))),
    ];
    let joins = [("p.tx", "q.rx", "wire"), ("q.tx", "p.rx", "wire"), ("p.out", "q.in", "wire")];
    let bench = bench_of(&parts, &[("p", "p", ""), ("q", "q", "")], &joins);
    assert!(pin_kind_fit(&bench).is_empty());
  }

  #[test]
  fn evidence_for_appends_disagree_to_note() {
    let pins = "[[pins]]\nname = \"v\"\nkind = \"power-in\"\n[pins.accepts]\nmin_volts = 3.3\nmax_volts = 5.0\n\
            fidelity = \"estimated\"\nsource = \"s\"\nnote = \"from the datasheet\"\n\
            [[pins.accepts.others]]\nmin_volts = 3.5\nmax_volts = 5.0\nfidelity = \"estimated\"\nsource = \"t\"\n";
    let bench = bench_of(&[part("m", pins)], &[("m", "m", "s")], &[]);
    let at = PinAt { placed: 0, pin: 0 };
    let picked = bench.pin(at).accepts.as_ref().unwrap().pick(bench.trust(at), range_stricter);
    let evidence = evidence_for(&bench, at, "m.v accepts 3.3–5 V".to_string(), &picked);
    assert_eq!(evidence.note.as_deref(), Some("from the datasheet; other sources disagree: t"));
  }

  #[test]
  fn check_runs_in_drawing_order() {
    let giver = part("g", &format!("[[pins]]\nname = \"out\"\nkind = \"power-out\"\n[pins.gives]\n{}", claim("volts = 3.3\n")));
    let taker =
      part("k", &format!("[[pins]]\nname = \"inn\"\nkind = \"power-in\"\n[pins.accepts]\n{}", claim("min_volts = 3.5\nmax_volts = 5.0\n")));
    let gnd = part("n", "[[pins]]\nname = \"gnd\"\nkind = \"ground\"\n");
    let places = [("g", "g", ""), ("k", "k", ""), ("n", "n", "")];
    let joins = [("g.out", "k.inn", "wire"), ("g.out", "n.gnd", "wire")];
    let report = crate::check::check(&bench_of(&[giver, taker, gnd], &places, &joins));
    let checks: Vec<&str> = report.findings.iter().map(|f| f.check.as_str()).collect();
    assert_eq!(checks, vec!["pin-kind", "level-mismatch"]);
    assert_eq!(report.count(Severity::Problem), 2);
  }
}
