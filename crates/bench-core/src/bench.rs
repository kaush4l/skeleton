//! The bench: a build resolved against the library, so every name is a real part and pin.

use serde::Serialize;

use crate::build::{Build, Connect};
use crate::error::DataError;
use crate::library::Library;
use crate::part::{Part, PartKind, Pin};

/// One pin on the bench: which placement, and which pin of its part.
/// A `PinAt` is only valid for the bench that made it; indexing with another may panic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PinAt {
  pub placed: usize,
  pub pin: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Placed {
  pub name: String,
  pub part: Part,
  pub trust: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Join {
  pub a: PinAt,
  pub b: PinAt,
  pub link: Part,
}

#[derive(Debug, Clone, Serialize)]
pub struct Bench {
  pub name: String,
  pub placed: Vec<Placed>,
  pub joins: Vec<Join>,
}

impl Bench {
  pub fn part_at(&self, at: PinAt) -> &Part {
    &self.placed[at.placed].part
  }

  pub fn pin(&self, at: PinAt) -> &Pin {
    &self.part_at(at).pins[at.pin]
  }

  /// `"<placement name>.<pin name>"`, e.g. `ventuno.usb_c`.
  pub fn label(&self, at: PinAt) -> String {
    format!("{}.{}", self.placed[at.placed].name, self.pin(at).name)
  }

  pub fn trust(&self, at: PinAt) -> Option<&str> {
    // `as_deref`: Option<String> -> Option<&str>, borrowing instead of copying.
    self.placed[at.placed].trust.as_deref()
  }

  /// Every join touching this pin: (join index, the pin at the other end), in join order.
  pub fn joins_at(&self, at: PinAt) -> Vec<(usize, PinAt)> {
    let mut found = Vec::new();
    for (i, join) in self.joins.iter().enumerate() {
      if join.a == at {
        found.push((i, join.b));
      } else if join.b == at {
        found.push((i, join.a));
      }
    }
    found
  }
}

/// Checks a build against the library and builds the bench; the first bad name is the error.
pub fn resolve(build: &Build, library: &Library) -> Result<Bench, DataError> {
  let placed = resolve_placements(build, library)?;
  let mut bench = Bench { name: build.name.clone(), placed, joins: Vec::new() };
  for connect in &build.connect {
    let join = resolve_connect(&bench, connect, library)?;
    bench.joins.push(join);
  }
  Ok(bench)
}

fn resolve_placements(build: &Build, library: &Library) -> Result<Vec<Placed>, DataError> {
  let mut placed: Vec<Placed> = Vec::new();
  for place in &build.place {
    if placed.iter().any(|earlier| earlier.name == place.name) {
      return Err(DataError::new(format!("place \"{}\" is listed twice; placement names must be unique", place.name)));
    }
    // `let ... else`: bind on a match, otherwise run the block, which must return (a guard clause).
    let Some(part) = library.get(&place.part) else {
      return Err(DataError::new(format!("place \"{}\": part \"{}\" is not in the library", place.name, place.part)));
    };
    // `if let ... && ...`: a let-chain; run the block only when the Option holds a value (bound as `trust`) and the next test also holds.
    if let Some(trust) = &place.trust
      && part.source(trust).is_none()
    {
      return Err(DataError::new(format!(
        "place \"{}\": trust names source \"{trust}\", which part \"{}\" does not declare in [[sources]]",
        place.name, part.id
      )));
    }
    placed.push(Placed { name: place.name.clone(), part: part.clone(), trust: place.trust.clone() });
  }
  Ok(placed)
}

fn resolve_connect(bench: &Bench, connect: &Connect, library: &Library) -> Result<Join, DataError> {
  let a = find_pin(&bench.placed, &connect.a)?;
  let b = find_pin(&bench.placed, &connect.b)?;
  let Some(link) = library.get(&connect.link) else {
    return Err(DataError::new(format!("connect {} to {}: link \"{}\" is not in the library", connect.a, connect.b, connect.link)));
  };
  if link.kind != PartKind::Link {
    return Err(DataError::new(format!("connect {} to {}: \"{}\" is not a link part", connect.a, connect.b, connect.link)));
  }
  if a == b {
    return Err(DataError::new(format!("connect {} to itself", connect.a)));
  }
  if bench.joins.iter().any(|join| same_pair(join, a, b)) {
    return Err(DataError::new(format!("{} and {} are already joined", connect.a, connect.b)));
  }
  Ok(Join { a, b, link: link.clone() })
}

// The same two pins, in either order.
fn same_pair(join: &Join, a: PinAt, b: PinAt) -> bool {
  (join.a == a && join.b == b) || (join.a == b && join.b == a)
}

fn find_pin(placed: &[Placed], address: &str) -> Result<PinAt, DataError> {
  // `split_once` cuts at the first dot: ("ventuno", "usb_c").
  let Some((place_name, pin_name)) = address.split_once('.') else {
    return Err(bad_address(address));
  };
  if place_name.is_empty() || pin_name.is_empty() {
    return Err(bad_address(address));
  }
  let Some(index) = placed.iter().position(|p| p.name == place_name) else {
    return Err(DataError::new(format!("pin \"{address}\": no placement named \"{place_name}\"")));
  };
  let Some((pin, _)) = placed[index].part.pin(pin_name) else {
    return Err(DataError::new(format!("pin \"{address}\": part \"{}\" has no pin \"{pin_name}\"", placed[index].part.id)));
  };
  Ok(PinAt { placed: index, pin })
}

fn bad_address(address: &str) -> DataError {
  DataError::new(format!("pin address \"{address}\" must look like <placement>.<pin>"))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::build::parse_build;
  use crate::part::parse_part;

  const SUPPLY: &str = "id = \"supply\"\nname = \"Supply\"\nkind = \"pd-source\"\n\
        [[sources]]\nid = \"src\"\nwhat = \"a test source\"\n\
        [[pins]]\nname = \"usb_c\"\nkind = \"usb-c\"\nsocket = \"usb-c\"\npower = \"source\"\n";
  const VENTUNO: &str = "id = \"ventuno-q\"\nname = \"Ventuno\"\nkind = \"board-linux\"\n\
        [[pins]]\nname = \"usb_c\"\nkind = \"usb-c\"\nsocket = \"usb-c\"\npower = \"sink\"\n";
  const CABLE: &str = "id = \"cable\"\nname = \"Cable\"\nkind = \"link\"\n\
        ends = [{ plug = \"usb-c\" }, { plug = \"usb-c\" }]\n";

  fn library() -> Library {
    let parts = [SUPPLY, VENTUNO, CABLE].iter().map(|t| parse_part(t).unwrap()).collect();
    Library::new(parts).unwrap()
  }

  // A build placing supply and ventuno, plus the given extra TOML (connections etc.).
  fn build_with(extra: &str) -> Build {
    let head = "name = \"b\"\nlibrary = \"x\"\n\
            [[place]]\nname = \"supply\"\npart = \"supply\"\n\
            [[place]]\nname = \"ventuno\"\npart = \"ventuno-q\"\n";
    parse_build(&format!("{head}{extra}")).unwrap()
  }

  fn connect(a: &str, b: &str, link: &str) -> String {
    format!("[[connect]]\na = \"{a}\"\nb = \"{b}\"\nlink = \"{link}\"\n")
  }

  fn refusal(build: &Build) -> String {
    resolve(build, &library()).unwrap_err().what
  }

  #[test]
  fn resolve_joins_two_pins() {
    let build = build_with(&connect("supply.usb_c", "ventuno.usb_c", "cable"));
    let bench = resolve(&build, &library()).unwrap();
    assert_eq!(bench.joins.len(), 1);
    assert_eq!(bench.label(bench.joins[0].a), "supply.usb_c");
    assert_eq!(bench.label(bench.joins[0].b), "ventuno.usb_c");
    assert_eq!(bench.joins_at(bench.joins[0].a), vec![(0, bench.joins[0].b)]);
  }

  #[test]
  fn resolve_rejects_unknown_part() {
    let build = parse_build("name = \"b\"\nlibrary = \"x\"\n[[place]]\nname = \"ventuno\"\npart = \"ventuno-qq\"\n").unwrap();
    let what = refusal(&build);
    assert!(what.contains("place \"ventuno\": part \"ventuno-qq\" is not in the library"), "{what}");
  }

  #[test]
  fn resolve_rejects_unknown_placement() {
    let what = refusal(&build_with(&connect("supply.usb_c", "motor.usb_c", "cable")));
    assert!(what.contains("no placement named \"motor\""), "{what}");
  }

  #[test]
  fn resolve_rejects_empty_pin_side() {
    let what = refusal(&build_with(&connect("supply.usb_c", "ventuno.", "cable")));
    assert!(what.contains("\"ventuno.\" must look like <placement>.<pin>"), "{what}");
  }

  #[test]
  fn resolve_keeps_declared_trust() {
    let build = parse_build("name = \"b\"\nlibrary = \"x\"\n[[place]]\nname = \"s\"\npart = \"supply\"\ntrust = \"src\"\n").unwrap();
    let bench = resolve(&build, &library()).unwrap();
    let at = PinAt { placed: 0, pin: 0 };
    assert_eq!(bench.trust(at), Some("src"));
  }

  #[test]
  fn resolve_rejects_unknown_pin() {
    let what = refusal(&build_with(&connect("supply.usb_c", "ventuno.usb_x", "cable")));
    assert!(what.contains("ventuno.usb_x"), "{what}");
  }

  #[test]
  fn resolve_rejects_unknown_link() {
    let what = refusal(&build_with(&connect("supply.usb_c", "ventuno.usb_c", "rope")));
    assert!(what.contains("link \"rope\" is not in the library"), "{what}");
  }

  #[test]
  fn resolve_rejects_bad_pin_address() {
    let what = refusal(&build_with(&connect("supply.usb_c", "ventuno", "cable")));
    assert!(what.contains("\"ventuno\" must look like <placement>.<pin>"), "{what}");
  }

  #[test]
  fn resolve_rejects_self_connection() {
    let what = refusal(&build_with(&connect("supply.usb_c", "supply.usb_c", "cable")));
    assert!(what.contains("supply.usb_c to itself"), "{what}");
  }

  #[test]
  fn resolve_rejects_repeated_pair() {
    let twice = connect("supply.usb_c", "ventuno.usb_c", "cable") + &connect("ventuno.usb_c", "supply.usb_c", "cable");
    let what = refusal(&build_with(&twice));
    assert!(what.contains("ventuno.usb_c and supply.usb_c are already joined"), "{what}");
  }

  #[test]
  fn resolve_rejects_duplicate_placement_name() {
    let build = parse_build(
      "name = \"b\"\nlibrary = \"x\"\n\
            [[place]]\nname = \"p\"\npart = \"supply\"\n[[place]]\nname = \"p\"\npart = \"ventuno-q\"\n",
    )
    .unwrap();
    let what = refusal(&build);
    assert!(what.contains("place \"p\" is listed twice"), "{what}");
  }

  #[test]
  fn resolve_rejects_link_kind() {
    let what = refusal(&build_with(&connect("supply.usb_c", "ventuno.usb_c", "supply")));
    assert!(what.contains("\"supply\" is not a link part"), "{what}");
  }

  #[test]
  fn resolve_rejects_undeclared_trust() {
    let build = parse_build("name = \"b\"\nlibrary = \"x\"\n[[place]]\nname = \"s\"\npart = \"supply\"\ntrust = \"ghost\"\n").unwrap();
    let what = refusal(&build);
    assert!(what.contains("ghost"), "{what}");
    assert!(what.contains("place \"s\""), "{what}");
    assert!(what.contains("part \"supply\""), "{what}");
  }
}
