//! The power checks: does a USB-C PD source give the joined sink the power it needs?

use crate::bench::{Bench, PinAt};
use crate::check::{Evidence, Family, Finding, Severity, evidence_for};
use crate::part::{PinKind, PowerRole};
use crate::source::{
  Amps, PdOffer, PdOffers, Picked, VoltRange, Watts, amps_text, fmt_num, offers_poorer, offers_text, range_stricter, range_text, watts_text,
};

/// A USB-C source with PD offers, joined to a USB-C sink that accepts a voltage range, must have a contract.
pub fn pd_contract(bench: &Bench) -> Vec<Finding> {
  let mut found = Vec::new();
  for join in &bench.joins {
    // A join counts in either order; at most one order fits, since the roles differ.
    // `extend` takes an Option like a list of zero or one items.
    found.extend(contract_finding(bench, join.a, join.b));
    found.extend(contract_finding(bench, join.b, join.a));
  }
  found
}

fn has_role(bench: &Bench, at: PinAt, role: PowerRole) -> bool {
  let pin = bench.pin(at);
  pin.kind == PinKind::UsbC && pin.power == role
}

// One direction: `source` offers, `sink` accepts. None when the pair is not a PD pair.
fn contract_finding(bench: &Bench, source: PinAt, sink: PinAt) -> Option<Finding> {
  if !has_role(bench, source, PowerRole::Source) || !has_role(bench, sink, PowerRole::Sink) {
    return None;
  }
  // `?` on an Option returns None from this function at once when the value is missing.
  let offers = bench.pin(source).pd_offers.as_ref()?.pick(bench.trust(source), offers_poorer);
  let accepts = bench.pin(sink).accepts.as_ref()?.pick(bench.trust(sink), range_stricter);
  let offers_evidence = evidence_for(bench, source, format!("{} offers {}", bench.label(source), offers_text(offers.value)), &offers);
  let accepts_evidence = evidence_for(bench, sink, format!("{} accepts {}", bench.label(sink), range_text(accepts.value)), &accepts);
  // `let ... else`: bind on a match, otherwise run the block, which must return (a guard clause).
  let Some(offer) = highest_in_range(offers.value, accepts.value) else {
    // The message names the sink first, so its evidence comes first.
    let message = no_contract_message(bench, source, sink, offers.value, accepts.value);
    return Some(finding(Severity::Problem, message, vec![accepts_evidence, offers_evidence]));
  };
  let mut evidence = vec![offers_evidence, accepts_evidence];
  let (amps, mut limits) = contract_amps(bench, sink, offer.amps);
  evidence.append(&mut limits);
  let watts = offer.volts * amps;
  let (volts, amps_text, watts_text) = (fmt_num(offer.volts), fmt_num(amps), fmt_num(watts));
  let (source_name, sink_name) = (bench.label(source), bench.label(sink));
  let (needs, mut need_evidence) = sink_needs(bench, sink);
  evidence.append(&mut need_evidence);
  // `if let`: run the block only when the Option holds a value; `filter(|&n| ...)` is a closure that drops it if the test fails.
  if let Some(needed) = needs.filter(|&n| watts < n) {
    let message =
      format!("{source_name} gives {sink_name} {volts} V at up to {amps_text} A ({watts_text} W); it needs {} W", fmt_num(needed));
    return Some(finding(Severity::Problem, message, evidence));
  }
  let message = format!(
    "PD contract {source_name} → {sink_name}: {volts} V at up to {amps_text} A ({watts_text} W). \
         Sink's request rule is estimated: highest offered voltage in range."
  );
  Some(finding(Severity::Note, message, evidence))
}

fn finding(severity: Severity, message: String, evidence: Vec<Evidence>) -> Finding {
  Finding::new(severity, Family::Power, "pd-contract", message, evidence)
}

// The offer with the highest volts inside the sink's range; the first one wins a tie.
fn highest_in_range<'a>(offers: &'a PdOffers, range: &VoltRange) -> Option<&'a PdOffer> {
  let mut best: Option<&PdOffer> = None;
  for offer in &offers.offers {
    let in_range = offer.volts >= range.min_volts && offer.volts <= range.max_volts;
    // `is_none_or(f)`: true when `best` is empty, else the closure's answer.
    if in_range && best.is_none_or(|b| offer.volts > b.volts) {
      best = Some(offer);
    }
  }
  best
}

fn no_contract_message(bench: &Bench, source: PinAt, sink: PinAt, offers: &PdOffers, range: &VoltRange) -> String {
  // `map(|o| ...)` is a closure (Java lambda) in an iterator chain (a stream); `collect()` gathers it into a Vec.
  let volts: Vec<String> = offers.offers.iter().map(|o| fmt_num(o.volts)).collect();
  format!(
    "{} accepts {}–{} V over USB-C PD; {} offers {} V. No contract.",
    bench.label(sink),
    fmt_num(range.min_volts),
    fmt_num(range.max_volts),
    bench.label(source),
    volts.join(", ")
  )
}

// The offer's amps, cut down to the sink's `max_amps` when it has one, and that claim's evidence.
fn contract_amps(bench: &Bench, sink: PinAt, offered: f64) -> (f64, Vec<Evidence>) {
  let Some(claim) = &bench.pin(sink).max_amps else {
    return (offered, Vec::new());
  };
  // Lower amps is worse. `|a, b| ...` is a closure (Java lambda) passed as the "worse" test.
  let picked: Picked<Amps> = claim.pick(bench.trust(sink), |a, b| a.amps < b.amps);
  let evidence = vec![evidence_for(bench, sink, format!("{} takes at most {}", bench.label(sink), amps_text(picked.value)), &picked)];
  (offered.min(picked.value.amps), evidence)
}

// The sink's `needs` in watts, when it has one, and that claim's evidence.
fn sink_needs(bench: &Bench, sink: PinAt) -> (Option<f64>, Vec<Evidence>) {
  let Some(claim) = &bench.pin(sink).needs else {
    return (None, Vec::new());
  };
  // Higher watts is worse.
  let picked: Picked<Watts> = claim.pick(bench.trust(sink), |a, b| a.watts > b.watts);
  let evidence = vec![evidence_for(bench, sink, format!("{} needs {}", bench.label(sink), watts_text(picked.value)), &picked)];
  (Some(picked.value.watts), evidence)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::bench::{Bench, resolve};
  use crate::build::parse_build;
  use crate::check::Severity;
  use crate::library::Library;
  use crate::part::parse_part;
  use crate::source::Fidelity;

  const CABLE: &str = "id = \"cable\"\nname = \"Cable\"\nkind = \"link\"\n\
        ends = [{ plug = \"usb-c\" }, { plug = \"usb-c\" }]\n";

  const SUPPLY_5V: &str = "id = \"supply-5v\"\nname = \"5 V supply\"\nkind = \"pd-source\"\n\
        [[sources]]\nid = \"s\"\nurl = \"https://example.test/supply\"\n\
        [[pins]]\nname = \"usb_c\"\nkind = \"usb-c\"\nsocket = \"usb-c\"\npower = \"source\"\n\
        [pins.pd_offers]\noffers = [{ volts = 5.0, amps = 3.0 }]\nfidelity = \"derived\"\nsource = \"s\"\n";

  // The real Anker A1340 offer lists: anker-com, and anker-jp with 12 V at 1.5 A.
  const ANKER: &str = "id = \"anker-a1340\"\nname = \"Anker A1340\"\nkind = \"pd-source\"\n\
        [[sources]]\nid = \"anker-com\"\nurl = \"https://www.anker.com/products/a1340-250w-power-bank\"\n\
        [[sources]]\nid = \"anker-jp\"\nurl = \"https://www.ankerjapan.com/products/a1340\"\n\
        [[pins]]\nname = \"usb_c1\"\nkind = \"usb-c\"\nsocket = \"usb-c\"\npower = \"source\"\n\
        [pins.pd_offers]\n\
        offers = [{ volts = 5.0, amps = 3.0 }, { volts = 9.0, amps = 3.0 }, { volts = 12.0, amps = 3.0 },\n\
                  { volts = 15.0, amps = 3.0 }, { volts = 20.0, amps = 5.0 }, { volts = 28.0, amps = 5.0 }]\n\
        fidelity = \"verified\"\nsource = \"anker-com\"\n\
        [[pins.pd_offers.others]]\n\
        offers = [{ volts = 5.0, amps = 3.0 }, { volts = 9.0, amps = 3.0 }, { volts = 12.0, amps = 1.5 },\n\
                  { volts = 15.0, amps = 3.0 }, { volts = 20.0, amps = 5.0 }, { volts = 28.0, amps = 5.0 }]\n\
        fidelity = \"verified\"\nsource = \"anker-jp\"\nnote = \"Anker Japan lists 12 V at 1.5 A\"\n";

  // A sink part `id` with a usb-c pin `usb_c` taking `min`-`max` V, plus any extra claim tables.
  fn sink(id: &str, min: &str, max: &str, note: &str, extra: &str) -> String {
    format!(
      "id = \"{id}\"\nname = \"{id}\"\nkind = \"device\"\n\
             [[sources]]\nid = \"s\"\nurl = \"https://example.test/{id}\"\n\
             [[pins]]\nname = \"usb_c\"\nkind = \"usb-c\"\nsocket = \"usb-c\"\npower = \"sink\"\n\
             [pins.accepts]\nmin_volts = {min}\nmax_volts = {max}\nfidelity = \"verified\"\nsource = \"s\"\n{note}{extra}"
    )
  }

  fn bench_of(parts: &[&str], places: &[(&str, &str, &str)], joins: &[(&str, &str)]) -> Bench {
    let mut texts: Vec<&str> = parts.to_vec();
    texts.push(CABLE);
    // `map(|t| ...)` is a closure (Java lambda); `collect()` gathers the iterator into a Vec.
    let library = Library::new(texts.iter().map(|t| parse_part(t).unwrap()).collect()).unwrap();
    let mut build = "name = \"b\"\nlibrary = \"x\"\n".to_string();
    for (name, part_id, trust) in places {
      build += &format!("[[place]]\nname = \"{name}\"\npart = \"{part_id}\"\n");
      if !trust.is_empty() {
        build += &format!("trust = \"{trust}\"\n");
      }
    }
    for (a, b) in joins {
      build += &format!("[[connect]]\na = \"{a}\"\nb = \"{b}\"\nlink = \"cable\"\n");
    }
    resolve(&parse_build(&build).unwrap(), &library).unwrap()
  }

  fn messages(findings: &[Finding]) -> Vec<&str> {
    findings.iter().map(|f| f.message.as_str()).collect()
  }

  #[test]
  fn pd_contract_fails_on_5v_only() {
    let note = "note = \"5 V alone causes a fault\"\n";
    let ventuno = sink("ventuno", "9.0", "20.0", note, "");
    let bench =
      bench_of(&[SUPPLY_5V, &ventuno], &[("supply", "supply-5v", ""), ("ventuno", "ventuno", "")], &[("supply.usb_c", "ventuno.usb_c")]);
    let found = pd_contract(&bench);
    assert_eq!(messages(&found), vec!["ventuno.usb_c accepts 9–20 V over USB-C PD; supply.usb_c offers 5 V. No contract."]);
    assert_eq!(found[0].severity, Severity::Problem);
    assert_eq!(found[0].check, "pd-contract");
    let accepts = found[0].evidence.iter().find(|e| e.what == "ventuno.usb_c accepts 9–20 V").unwrap();
    assert!(accepts.note.as_deref().unwrap().contains("5 V alone causes a fault"));
    let whats: Vec<&str> = found[0].evidence.iter().map(|e| e.what.as_str()).collect();
    assert_eq!(whats, ["ventuno.usb_c accepts 9–20 V", "supply.usb_c offers 5 V at 3 A"]);
  }

  #[test]
  fn pd_contract_picks_highest_in_range() {
    let extra = "[pins.max_amps]\namps = 3.0\nfidelity = \"verified\"\nsource = \"s\"\n\
                     [pins.needs]\nwatts = 25.0\nfidelity = \"verified\"\nsource = \"s\"\n";
    let board = sink("board", "9.0", "20.0", "", extra);
    let bench = bench_of(&[ANKER, &board], &[("anker", "anker-a1340", ""), ("board", "board", "")], &[("board.usb_c", "anker.usb_c1")]);
    let found = pd_contract(&bench);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].severity, Severity::Note);
    assert!(found[0].message.contains("20 V at up to 3 A (60 W)"), "{}", found[0].message);
    assert!(found[0].message.starts_with("PD contract anker.usb_c1 → board.usb_c: "));
  }

  fn trigger() -> String {
    let extra = "[pins.needs]\nwatts = 24.0\nfidelity = \"estimated\"\nsource = \"s\"\n";
    sink("trigger", "12.0", "12.0", "", extra)
  }

  #[test]
  fn pd_contract_worst_case_uses_anker_jp() {
    let trigger = trigger();
    let bench =
      bench_of(&[ANKER, &trigger], &[("anker", "anker-a1340", ""), ("trigger", "trigger", "")], &[("anker.usb_c1", "trigger.usb_c")]);
    let found = pd_contract(&bench);
    assert_eq!(messages(&found), vec!["anker.usb_c1 gives trigger.usb_c 12 V at up to 1.5 A (18 W); it needs 24 W"]);
    assert_eq!(found[0].severity, Severity::Problem);
    let offers = found[0].evidence.iter().find(|e| e.what.starts_with("anker.usb_c1 offers ")).unwrap();
    assert_eq!(offers.source, "anker-jp");
    assert_eq!(offers.fidelity, Fidelity::Verified);
    assert!(offers.note.as_deref().unwrap().contains("other sources disagree: anker-com"));
  }

  #[test]
  fn pd_contract_trusted_anker_com_passes() {
    let trigger = trigger();
    let bench = bench_of(
      &[ANKER, &trigger],
      &[("anker", "anker-a1340", "anker-com"), ("trigger", "trigger", "")],
      &[("anker.usb_c1", "trigger.usb_c")],
    );
    let found = pd_contract(&bench);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].severity, Severity::Note);
    assert!(found[0].message.contains("12 V at up to 3 A (36 W)"), "{}", found[0].message);
  }

  #[test]
  fn pd_contract_skips_non_pd_joins() {
    let a = sink("a", "9.0", "20.0", "", "");
    let b = sink("b", "9.0", "20.0", "", "");
    let bench = bench_of(&[&a, &b], &[("a", "a", ""), ("b", "b", "")], &[("a.usb_c", "b.usb_c")]);
    assert!(pd_contract(&bench).is_empty());
  }

  #[test]
  fn pd_contract_uses_sink_trust() {
    // The sink's second source says 5–20 V; the first says 12–20 V, so worst case wants 12 V or more.
    let other = "[[pins.accepts.others]]\nmin_volts = 5.0\nmax_volts = 20.0\nfidelity = \"verified\"\nsource = \"t\"\n";
    let text = sink("wide", "12.0", "20.0", "", other)
      .replace("[[sources]]\nid = \"s\"", "[[sources]]\nid = \"t\"\nwhat = \"a test source\"\n[[sources]]\nid = \"s\"");
    let places = |trust: &'static str| [("pack", "supply-5v", ""), ("wide", "wide", trust)];
    let joins = [("pack.usb_c", "wide.usb_c")];
    // Worst case: 12-20 V, the 5 V supply has no offer in it.
    let worst = pd_contract(&bench_of(&[SUPPLY_5V, &text], &places(""), &joins));
    assert_eq!(worst[0].severity, Severity::Problem);
    // Trusting "t": 5–20 V, so the 5 V offer makes a contract.
    let trusted = pd_contract(&bench_of(&[SUPPLY_5V, &text], &places("t"), &joins));
    assert_eq!(trusted.len(), 1);
    assert_eq!(trusted[0].severity, Severity::Note);
    assert!(trusted[0].message.contains("5 V at up to 3 A (15 W)"), "{}", trusted[0].message);
  }

  #[test]
  fn pd_contract_evidence_lists_max_amps_and_needs() {
    let extra = "[pins.max_amps]\namps = 3.0\nfidelity = \"verified\"\nsource = \"s\"\n\
                     [pins.needs]\nwatts = 25.0\nfidelity = \"verified\"\nsource = \"s\"\n";
    let board = sink("board", "9.0", "20.0", "", extra);
    let bench = bench_of(&[ANKER, &board], &[("anker", "anker-a1340", ""), ("board", "board", "")], &[("anker.usb_c1", "board.usb_c")]);
    let found = pd_contract(&bench);
    let labels: Vec<&str> = found[0].evidence.iter().map(|e| e.what.as_str()).collect();
    assert!(labels.contains(&"board.usb_c takes at most 3 A"), "{labels:?}");
    assert!(labels.contains(&"board.usb_c needs 25 W"), "{labels:?}");
  }

  #[test]
  fn pd_contract_note_without_limits() {
    let board = sink("board", "9.0", "20.0", "", "");
    let bench = bench_of(&[ANKER, &board], &[("anker", "anker-a1340", ""), ("board", "board", "")], &[("anker.usb_c1", "board.usb_c")]);
    let found = pd_contract(&bench);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].severity, Severity::Note);
    assert!(found[0].message.contains("20 V at up to 5 A (100 W)"), "{}", found[0].message);
  }
}
