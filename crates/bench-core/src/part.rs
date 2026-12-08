//! A part: its pins, what each pin accepts or gives, and where each number came from.

use serde::{Deserialize, Serialize};

use crate::error::DataError;
use crate::source::{Amps, Claim, PdOffers, SourceRef, VoltRange, Volts, Watts, fmt_num};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
// kebab-case: the variant `PdSource` is written "pd-source" in TOML.
#[serde(rename_all = "kebab-case")]
pub enum PartKind {
  PdSource,
  BatteryPack,
  Converter,
  Link,
  Protection,
  BoardLinux,
  DeviceByProtocol,
  McuEmulated,
  MotorDcBrushed,
  MotorBldcEsc,
  Prop,
  Body,
  Device,
}

impl PartKind {
  pub fn describe(self) -> &'static str {
    match self {
      PartKind::PdSource => "a USB-C power source that offers PD voltages",
      PartKind::BatteryPack => "a pack of cells with its own plug",
      PartKind::Converter => "turns one voltage into another",
      PartKind::Link => "a cable, lead or wire that joins two pins",
      PartKind::Protection => "a fuse or switch",
      PartKind::BoardLinux => "a Linux board",
      PartKind::DeviceByProtocol => "a device modelled by the messages it sends and answers",
      PartKind::McuEmulated => "a microcontroller running real firmware in an emulator",
      PartKind::MotorDcBrushed => "a brushed DC motor",
      PartKind::MotorBldcEsc => "a brushless motor with its speed controller",
      PartKind::Prop => "a propeller",
      PartKind::Body => "a frame that carries parts",
      PartKind::Device => "pins and power needs only; no behaviour over time yet",
    }
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PinKind {
  PowerIn,
  PowerOut,
  Ground,
  LogicIn,
  LogicOut,
  UartTx,
  UartRx,
  I2c,
  UsbC,
  MotorTerminal,
}

impl PinKind {
  /// The kebab-case name, the same text a part file writes.
  pub fn name(self) -> &'static str {
    match self {
      PinKind::PowerIn => "power-in",
      PinKind::PowerOut => "power-out",
      PinKind::Ground => "ground",
      PinKind::LogicIn => "logic-in",
      PinKind::LogicOut => "logic-out",
      PinKind::UartTx => "uart-tx",
      PinKind::UartRx => "uart-rx",
      PinKind::I2c => "i2c",
      PinKind::UsbC => "usb-c",
      PinKind::MotorTerminal => "motor-terminal",
    }
  }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PowerRole {
  #[default]
  None,
  Sink,
  Source,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DataRole {
  #[default]
  None,
  Host,
  Device,
  DisplaySink,
}

// `deny_unknown_fields`: a misspelt key in a part file is an error, not silently ignored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
  pub name: String,
  pub kind: PinKind,
  #[serde(default)]
  pub socket: Option<String>,
  #[serde(default)]
  pub power: PowerRole,
  #[serde(default)]
  pub data: DataRole,
  #[serde(default)]
  pub accepts: Option<Claim<VoltRange>>,
  #[serde(default)]
  pub gives: Option<Claim<Volts>>,
  #[serde(default)]
  pub max_amps: Option<Claim<Amps>>,
  #[serde(default)]
  pub needs: Option<Claim<Watts>>,
  #[serde(default)]
  pub pd_offers: Option<Claim<PdOffers>>,
}

/// One end of a link: the plug that goes into a socket.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plug {
  pub plug: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
  pub id: String,
  pub name: String,
  pub kind: PartKind,
  #[serde(default)]
  pub why: Option<String>,
  #[serde(default)]
  pub sources: Vec<SourceRef>,
  #[serde(default)]
  pub pins: Vec<Pin>,
  #[serde(default)]
  pub ends: Vec<Plug>,
}

impl Part {
  /// The pin with this name, and its index in `pins`.
  pub fn pin(&self, name: &str) -> Option<(usize, &Pin)> {
    self.pins.iter().enumerate().find(|(_, pin)| pin.name == name)
  }

  pub fn source(&self, id: &str) -> Option<&SourceRef> {
    self.sources.iter().find(|source| source.id == id)
  }
}

/// Reads a part file's text and checks it holds together.
pub fn parse_part(text: &str) -> Result<Part, DataError> {
  let part: Part = toml::from_str(text)?;
  check_pin_names_unique(&part)?;
  check_sources_listed(&part)?;
  check_shape(&part)?;
  check_sources_declared(&part)?;
  check_claim_keys(&part)?;
  check_claim_signs(&part)?;
  check_claim_values(&part)?;
  Ok(part)
}

fn check_pin_names_unique(part: &Part) -> Result<(), DataError> {
  for (i, pin) in part.pins.iter().enumerate() {
    // `[..i]` is a slice (Java: `subList(0, i)`): the pins before this one, no copy.
    if part.pins[..i].iter().any(|earlier| earlier.name == pin.name) {
      return Err(DataError::new(format!("part {}: pin \"{}\" is listed twice; pin names must be unique", part.id, pin.name)));
    }
  }
  Ok(())
}

// Each source id once, and each one says where to look: a url or a `what`.
fn check_sources_listed(part: &Part) -> Result<(), DataError> {
  for (i, source) in part.sources.iter().enumerate() {
    if part.sources[..i].iter().any(|earlier| earlier.id == source.id) {
      return Err(DataError::new(format!("part {}: source \"{}\" is listed twice; source ids must be unique", part.id, source.id)));
    }
    if source.url.is_none() && source.what.is_none() {
      return Err(DataError::new(format!("part {}: source \"{}\" has neither url nor what", part.id, source.id)));
    }
  }
  Ok(())
}

// A link has two ends and no pins; any other part has pins and no ends.
fn check_shape(part: &Part) -> Result<(), DataError> {
  if part.kind != PartKind::Link {
    if part.ends.is_empty() {
      return Ok(());
    }
    return Err(DataError::new(format!("part {}: only a link has ends", part.id)));
  }
  if !part.pins.is_empty() {
    return Err(DataError::new(format!("part {}: a link has ends, not pins", part.id)));
  }
  check_link_ends(part)
}

fn check_link_ends(part: &Part) -> Result<(), DataError> {
  if part.ends.len() == 2 {
    return Ok(());
  }
  Err(DataError::new(format!("part {}: a link needs exactly 2 ends, found {}", part.id, part.ends.len())))
}

fn check_sources_declared(part: &Part) -> Result<(), DataError> {
  for pin in &part.pins {
    check_claim_sources(part, pin, "accepts", &pin.accepts)?;
    check_claim_sources(part, pin, "gives", &pin.gives)?;
    check_claim_sources(part, pin, "max_amps", &pin.max_amps)?;
    check_claim_sources(part, pin, "needs", &pin.needs)?;
    check_claim_sources(part, pin, "pd_offers", &pin.pd_offers)?;
  }
  Ok(())
}

fn check_claim_sources<T>(part: &Part, pin: &Pin, field: &str, claim: &Option<Claim<T>>) -> Result<(), DataError> {
  // `let ... else`: bind on a match, otherwise run the block, which must return (a guard clause).
  let Some(claim) = claim else { return Ok(()) };
  for id in cited_sources(claim) {
    if part.source(id).is_none() {
      return Err(DataError::new(format!(
        "pin {}: {field} cites source \"{id}\", which this part does not declare in [[sources]]",
        pin.name
      )));
    }
  }
  Ok(())
}

// A key the claim does not know is a typo (`notes` for `note`, `other` for `others`): refuse it.
fn check_claim_keys(part: &Part) -> Result<(), DataError> {
  for pin in &part.pins {
    check_unknown_keys(pin, "accepts", &pin.accepts)?;
    check_unknown_keys(pin, "gives", &pin.gives)?;
    check_unknown_keys(pin, "max_amps", &pin.max_amps)?;
    check_unknown_keys(pin, "needs", &pin.needs)?;
    check_unknown_keys(pin, "pd_offers", &pin.pd_offers)?;
  }
  Ok(())
}

fn check_unknown_keys<T>(pin: &Pin, field: &str, claim: &Option<Claim<T>>) -> Result<(), DataError> {
  let Some(claim) = claim else { return Ok(()) };
  let mut leftovers = claim.unknown.keys().chain(claim.others.iter().flat_map(|o| o.unknown.keys()));
  // `iterator.next()` is an Option: the first leftover key, or None when the iterator is empty.
  if let Some(key) = leftovers.next() {
    return Err(DataError::new(format!("pin {}: {field} has unknown key \"{key}\"", pin.name)));
  }
  Ok(())
}

// No voltage, current or power is below zero, in a claim or in any of its others.
fn check_claim_signs(part: &Part) -> Result<(), DataError> {
  for pin in &part.pins {
    check_not_negative(pin, "accepts", &pin.accepts, |r| vec![("min_volts", r.min_volts), ("max_volts", r.max_volts)])?;
    check_not_negative(pin, "gives", &pin.gives, |v| vec![("volts", v.volts)])?;
    check_not_negative(pin, "max_amps", &pin.max_amps, |a| vec![("amps", a.amps)])?;
    check_not_negative(pin, "needs", &pin.needs, |w| vec![("watts", w.watts)])?;
    check_not_negative(pin, "pd_offers", &pin.pd_offers, offer_numbers)?;
  }
  Ok(())
}

// `numbers` is a closure (Java lambda) that lists a value's named numbers; `fn(&T) -> ..` is its type.
fn check_not_negative<T>(
  pin: &Pin,
  field: &str,
  claim: &Option<Claim<T>>,
  numbers: fn(&T) -> Vec<(&'static str, f64)>,
) -> Result<(), DataError> {
  let Some(claim) = claim else { return Ok(()) };
  // `once(x).chain(more)` is one iterator (Java: a stream) over `x` and then everything in `more`.
  let values = std::iter::once(&claim.value).chain(claim.others.iter().map(|o| &o.value));
  for value in values {
    for (name, number) in numbers(value) {
      if number < 0.0 {
        return Err(DataError::new(format!("pin {}: {field} {name} is negative ({})", pin.name, fmt_num(number))));
      }
    }
  }
  Ok(())
}

fn offer_numbers(list: &PdOffers) -> Vec<(&'static str, f64)> {
  list.offers.iter().flat_map(|o| [("volts", o.volts), ("amps", o.amps)]).collect()
}

// Values that can never be right: a PD offer list with no offers, a voltage range with min above max.
fn check_claim_values(part: &Part) -> Result<(), DataError> {
  for pin in &part.pins {
    if let Some(claim) = &pin.pd_offers {
      check_offers_listed(pin, &claim.source, &claim.value, !claim.others.is_empty())?;
      for other in &claim.others {
        check_offers_listed(pin, &other.source, &other.value, true)?;
      }
    }
    if let Some(claim) = &pin.accepts {
      check_range_order(pin, &claim.value)?;
      for other in &claim.others {
        check_range_order(pin, &other.value)?;
      }
    }
  }
  Ok(())
}

// The source id is named only when the claim has several sources, so the reader can tell which one.
fn check_offers_listed(pin: &Pin, source: &str, offers: &PdOffers, name_source: bool) -> Result<(), DataError> {
  if !offers.offers.is_empty() {
    return Ok(());
  }
  let from = if name_source { format!(" (source \"{source}\")") } else { String::new() };
  Err(DataError::new(format!("pin {}: pd_offers lists no offers{from}", pin.name)))
}

fn check_range_order(pin: &Pin, range: &VoltRange) -> Result<(), DataError> {
  if range.min_volts <= range.max_volts {
    return Ok(());
  }
  Err(DataError::new(format!("pin {}: accepts {}–{} V has min above max", pin.name, fmt_num(range.min_volts), fmt_num(range.max_volts))))
}

// Every source id a claim names: its own, then each of its others'.
// `impl Iterator<Item = &str>` returns "some iterator of strings" without naming its concrete type (Java: `Stream<String>`).
fn cited_sources<T>(claim: &Claim<T>) -> impl Iterator<Item = &str> {
  std::iter::once(claim.source.as_str()).chain(claim.others.iter().map(|o| o.source.as_str()))
}

#[cfg(test)]
mod tests {
  use super::*;

  const ANKER: &str = r#"
id = "anker-a1340"
name = "Anker Prime Power Bank 27,650mAh 250W (A1340)"
kind = "pd-source"
why = "one of two identical packs (owner 12-07)"

[[sources]]
id = "anker-com"
url = "https://www.anker.com/products/a1340-250w-power-bank"
read = "2026-12-07"
[[sources]]
id = "anker-jp"
url = "https://www.ankerjapan.com/products/a1340"
read = "2026-12-07"

[[pins]]
name = "usb_c1"
kind = "usb-c"
socket = "usb-c"
power = "source"
data = "none"
[pins.pd_offers]
offers = [{ volts = 5.0, amps = 3.0 }, { volts = 9.0, amps = 3.0 }, { volts = 12.0, amps = 3.0 },
          { volts = 15.0, amps = 3.0 }, { volts = 20.0, amps = 5.0 }, { volts = 28.0, amps = 5.0 }]
fidelity = "verified"
source = "anker-com"
[[pins.pd_offers.others]]
offers = [{ volts = 5.0, amps = 3.0 }, { volts = 9.0, amps = 3.0 }, { volts = 12.0, amps = 1.5 },
          { volts = 15.0, amps = 3.0 }, { volts = 20.0, amps = 5.0 }, { volts = 28.0, amps = 5.0 }]
fidelity = "verified"
source = "anker-jp"
note = "Anker Japan lists 12 V at 1.5 A"
"#;

  // A device with one power-in pin whose `accepts` claim is the given TOML lines.
  fn with_accepts(claim_lines: &str, sources: &str) -> String {
    format!(
      "id = \"p\"\nname = \"P\"\nkind = \"device\"\n{sources}\n[[pins]]\nname = \"usb_c\"\nkind = \"power-in\"\n[pins.accepts]\n{claim_lines}\n"
    )
  }

  const SRC_A: &str = "[[sources]]\nid = \"a\"\nwhat = \"a test source\"\n";

  #[test]
  fn parse_part_reads_anker_offers() {
    let part = parse_part(ANKER).unwrap();
    let claim = part.pins[0].pd_offers.as_ref().unwrap();
    assert_eq!(claim.value.offers.len(), 6);
    assert_eq!(claim.others[0].source, "anker-jp");
    let twelve = claim.others[0].value.offers.iter().find(|o| o.volts == 12.0).unwrap();
    assert_eq!(twelve.amps, 1.5);
  }

  #[test]
  fn parse_part_accepts_integer_numbers() {
    let text = with_accepts("min_volts = 9\nmax_volts = 20\nfidelity = \"verified\"\nsource = \"a\"", SRC_A);
    let part = parse_part(&text).unwrap();
    let accepts = part.pins[0].accepts.as_ref().unwrap();
    assert_eq!(accepts.value.min_volts, 9.0);
    assert_eq!(accepts.value.max_volts, 20.0);
  }

  #[test]
  fn parse_part_rejects_unknown_fidelity() {
    let text = with_accepts("min_volts = 9\nmax_volts = 20\nfidelity = \"verifed\"\nsource = \"a\"", SRC_A);
    let err = parse_part(&text).unwrap_err();
    assert!(err.what.contains("verifed"), "{}", err.what);
  }

  #[test]
  fn parse_part_rejects_missing_source() {
    let text = with_accepts("min_volts = 9\nmax_volts = 20\nfidelity = \"verified\"", SRC_A);
    let err = parse_part(&text).unwrap_err();
    assert!(err.what.contains("source"), "{}", err.what);
  }

  #[test]
  fn parse_part_rejects_undeclared_source() {
    let text = with_accepts("min_volts = 9\nmax_volts = 20\nfidelity = \"verified\"\nsource = \"ghost\"", SRC_A);
    let err = parse_part(&text).unwrap_err();
    assert!(err.what.contains("ghost"), "{}", err.what);
  }

  #[test]
  fn parse_part_rejects_empty_offers() {
    let pin = "[[pins]]\nname = \"usb_c1\"\nkind = \"usb-c\"\npower = \"source\"\n[pins.pd_offers]\n";
    let head =
      "id = \"p\"\nname = \"P\"\nkind = \"pd-source\"\n[[sources]]\nid = \"a\"\nwhat = \"x\"\n[[sources]]\nid = \"b\"\nwhat = \"y\"\n";
    let main = "offers = []\nfidelity = \"verified\"\nsource = \"a\"\n";
    let err = parse_part(&format!("{head}{pin}{main}")).unwrap_err();
    assert_eq!(err.what, "pin usb_c1: pd_offers lists no offers");
    let good = "offers = [{ volts = 5.0, amps = 3.0 }]\nfidelity = \"verified\"\nsource = \"a\"\n";
    let other = "[[pins.pd_offers.others]]\noffers = []\nfidelity = \"verified\"\nsource = \"b\"\n";
    let err = parse_part(&format!("{head}{pin}{good}{other}")).unwrap_err();
    assert_eq!(err.what, "pin usb_c1: pd_offers lists no offers (source \"b\")");
  }

  #[test]
  fn parse_part_rejects_inverted_range() {
    let main = "min_volts = 5.0\nmax_volts = 3.5\nfidelity = \"verified\"\nsource = \"a\"";
    let err = parse_part(&with_accepts(main, SRC_A)).unwrap_err();
    assert_eq!(err.what, "pin usb_c: accepts 5–3.5 V has min above max");
    let good = "min_volts = 3.5\nmax_volts = 5.0\nfidelity = \"verified\"\nsource = \"a\"\n";
    let other = "[[pins.accepts.others]]\nmin_volts = 9.0\nmax_volts = 2.0\nfidelity = \"verified\"\nsource = \"a\"";
    let err = parse_part(&with_accepts(&format!("{good}{other}"), SRC_A)).unwrap_err();
    assert_eq!(err.what, "pin usb_c: accepts 9–2 V has min above max");
  }

  #[test]
  fn parse_part_rejects_duplicate_pin() {
    let text = "id = \"p\"\nname = \"P\"\nkind = \"device\"\n\
            [[pins]]\nname = \"usb_c\"\nkind = \"usb-c\"\n\
            [[pins]]\nname = \"usb_c\"\nkind = \"usb-c\"\n";
    let err = parse_part(text).unwrap_err();
    assert!(err.what.contains("usb_c"), "{}", err.what);
  }

  #[test]
  fn parse_part_rejects_claim_key_typo() {
    let text = with_accepts("min_volts = 9\nmax_volts = 20\nfidelity = \"verified\"\nsource = \"a\"\nnotes = \"x\"", SRC_A);
    let err = parse_part(&text).unwrap_err();
    assert_eq!(err.what, "pin usb_c: accepts has unknown key \"notes\"");
  }

  #[test]
  fn parse_part_rejects_others_typo() {
    let main = "min_volts = 3.5\nmax_volts = 5.0\nfidelity = \"verified\"\nsource = \"a\"\n";
    let typo = "[[pins.accepts.other]]\nmin_volts = 3.0\nmax_volts = 5.0\nfidelity = \"verified\"\nsource = \"a\"";
    let err = parse_part(&with_accepts(&format!("{main}{typo}"), SRC_A)).unwrap_err();
    assert_eq!(err.what, "pin usb_c: accepts has unknown key \"other\"");
    let stray = "[[pins.accepts.others]]\nmin_volts = 3.0\nmax_volts = 5.0\nfidelity = \"verified\"\nsource = \"a\"\nnotes = \"x\"";
    let err = parse_part(&with_accepts(&format!("{main}{stray}"), SRC_A)).unwrap_err();
    assert_eq!(err.what, "pin usb_c: accepts has unknown key \"notes\"");
  }

  #[test]
  fn parse_part_rejects_offer_key_typo() {
    let head = "id = \"p\"\nname = \"P\"\nkind = \"pd-source\"\n[[sources]]\nid = \"a\"\nwhat = \"x\"\n";
    let pin = "[[pins]]\nname = \"usb_c1\"\nkind = \"usb-c\"\n[pins.pd_offers]\n";
    let main = "offers = [{ volts = 5.0, amp = 3.0 }]\nfidelity = \"verified\"\nsource = \"a\"\n";
    let err = parse_part(&format!("{head}{pin}{main}")).unwrap_err();
    assert!(err.what.contains("unknown field `amp`"), "{}", err.what);
  }

  #[test]
  fn parse_part_rejects_undeclared_source_in_others() {
    let main = "min_volts = 3.5\nmax_volts = 5.0\nfidelity = \"verified\"\nsource = \"a\"\n";
    let other = "[[pins.accepts.others]]\nmin_volts = 3.0\nmax_volts = 5.0\nfidelity = \"verified\"\nsource = \"ghost\"";
    let err = parse_part(&with_accepts(&format!("{main}{other}"), SRC_A)).unwrap_err();
    assert_eq!(err.what, "pin usb_c: accepts cites source \"ghost\", which this part does not declare in [[sources]]");
  }

  #[test]
  fn parse_part_rejects_duplicate_source() {
    let text =
      "id = \"p\"\nname = \"P\"\nkind = \"device\"\n[[sources]]\nid = \"a\"\nwhat = \"x\"\n[[sources]]\nid = \"a\"\nwhat = \"y\"\n";
    let err = parse_part(text).unwrap_err();
    assert_eq!(err.what, "part p: source \"a\" is listed twice; source ids must be unique");
  }

  #[test]
  fn parse_part_rejects_source_without_url_or_what() {
    let text = "id = \"p\"\nname = \"P\"\nkind = \"device\"\n[[sources]]\nid = \"a\"\nread = \"2026-12-07\"\n";
    let err = parse_part(text).unwrap_err();
    assert_eq!(err.what, "part p: source \"a\" has neither url nor what");
  }

  #[test]
  fn parse_part_rejects_ends_on_non_link() {
    let text = "id = \"p\"\nname = \"P\"\nkind = \"device\"\nends = [{ plug = \"usb-c\" }, { plug = \"usb-c\" }]\n";
    let err = parse_part(text).unwrap_err();
    assert_eq!(err.what, "part p: only a link has ends");
  }

  #[test]
  fn parse_part_rejects_pins_on_link() {
    let text = "id = \"l\"\nname = \"L\"\nkind = \"link\"\nends = [{ plug = \"a\" }, { plug = \"b\" }]\n\
            [[pins]]\nname = \"x\"\nkind = \"usb-c\"\n";
    let err = parse_part(text).unwrap_err();
    assert_eq!(err.what, "part l: a link has ends, not pins");
  }

  #[test]
  fn parse_part_rejects_negative_value() {
    let gives = "[[pins]]\nname = \"out\"\nkind = \"power-out\"\n[pins.gives]\nvolts = -5.0\nfidelity = \"verified\"\nsource = \"a\"\n";
    let head = format!("id = \"p\"\nname = \"P\"\nkind = \"device\"\n{SRC_A}");
    let err = parse_part(&format!("{head}{gives}")).unwrap_err();
    assert_eq!(err.what, "pin out: gives volts is negative (-5)");
    let amps = "[[pins]]\nname = \"out\"\nkind = \"power-out\"\n[pins.max_amps]\namps = 3.0\nfidelity = \"verified\"\nsource = \"a\"\n\
            [[pins.max_amps.others]]\namps = -1.5\nfidelity = \"verified\"\nsource = \"a\"\n";
    let err = parse_part(&format!("{head}{amps}")).unwrap_err();
    assert_eq!(err.what, "pin out: max_amps amps is negative (-1.5)");
    let needs = "[[pins]]\nname = \"in\"\nkind = \"power-in\"\n[pins.needs]\nwatts = -2.0\nfidelity = \"verified\"\nsource = \"a\"\n";
    let err = parse_part(&format!("{head}{needs}")).unwrap_err();
    assert_eq!(err.what, "pin in: needs watts is negative (-2)");
  }

  #[test]
  fn link_needs_two_ends() {
    let text = "id = \"l\"\nname = \"L\"\nkind = \"link\"\nends = [{ plug = \"usb-c\" }]\n";
    assert!(parse_part(text).is_err());
  }
}
