//! Where a number came from. Every number in a part file is a `Claim<T>`: the
//! value, how well it is known (`Fidelity`), and the id of the source that
//! gave it. `pick` chooses which source's value the checks use.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

// `#[serde(rename_all = "lowercase")]`: in TOML the variant `Verified` is written "verified".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fidelity {
  /// read on the maker's or a measuring lab's page
  Verified,
  /// measured by us on the real part
  Measured,
  /// worked out from other numbers
  Derived,
  /// a guess with a stated reason
  Estimated,
}

impl Fidelity {
  /// The word the file and the reports use for it.
  pub fn name(self) -> &'static str {
    match self {
      Fidelity::Verified => "verified",
      Fidelity::Measured => "measured",
      Fidelity::Derived => "derived",
      Fidelity::Estimated => "estimated",
    }
  }

  pub fn describe(self) -> &'static str {
    match self {
      Fidelity::Verified => "read on the maker's or a measuring lab's page",
      Fidelity::Measured => "measured by us on the real part",
      Fidelity::Derived => "worked out from other numbers",
      Fidelity::Estimated => "a guess with a stated reason",
    }
  }
}

/// A place a number was found: an id the claims point at, and where to look.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceRef {
  pub id: String,
  #[serde(default)]
  pub url: Option<String>,
  #[serde(default)]
  pub read: Option<String>,
  #[serde(default)]
  pub what: Option<String>,
}

// `#[serde(flatten)]` on `value`: the value's own fields (say `min_volts`) sit in the
// same TOML table as `fidelity` and `source`, instead of under a nested `value` table.
/// A value with its fidelity and source, and any other sources that disagree or agree.
// `bound(deserialize = ..)`: without it serde demands `T: Default` because `others` has a
// default, which the value types do not (and need not) implement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(bound(deserialize = "T: Deserialize<'de>"))]
pub struct Claim<T> {
  #[serde(flatten)]
  pub value: T,
  pub fidelity: Fidelity,
  pub source: String,
  #[serde(default)]
  pub note: Option<String>,
  #[serde(default)]
  pub others: Vec<Other<T>>,
  // A second `#[serde(flatten)]` map takes every key the value and the fields above did not
  // (Java: a catch-all `@JsonAnySetter` map); `parse_part` refuses a non-empty one, which is a typo.
  #[serde(flatten, skip_serializing)]
  pub unknown: BTreeMap<String, toml::Value>,
}

/// Another source's value for the same claim.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(bound(deserialize = "T: Deserialize<'de>"))]
pub struct Other<T> {
  #[serde(flatten)]
  pub value: T,
  pub fidelity: Fidelity,
  pub source: String,
  #[serde(default)]
  pub note: Option<String>,
  // The same catch-all as on `Claim`: any key left over is a typo.
  #[serde(flatten, skip_serializing)]
  pub unknown: BTreeMap<String, toml::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoltRange {
  pub min_volts: f64,
  pub max_volts: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Volts {
  pub volts: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Amps {
  pub amps: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Watts {
  pub watts: f64,
}

// `deny_unknown_fields` works here because `PdOffer` is not flattened into another struct.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PdOffer {
  pub volts: f64,
  pub amps: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PdOffers {
  pub offers: Vec<PdOffer>,
}

// `'a` is a lifetime: every reference inside `Picked` borrows from the claim it was
// picked from, so a `Picked` cannot outlive that claim (Java: no dangling reference).
/// The source whose value the checks use, and who else disagreed.
#[derive(Debug)]
pub struct Picked<'a, T> {
  pub value: &'a T,
  pub fidelity: Fidelity,
  pub source: &'a str,
  pub note: Option<&'a str>,
  /// true when the caller named this source, false when it is the worst case
  pub trusted: bool,
  /// ids of the other sources whose value differs from the picked one
  pub disagree: Vec<&'a str>,
}

// One source's entry, primary or other, borrowed so `pick` treats them alike.
struct Candidate<'a, T> {
  value: &'a T,
  fidelity: Fidelity,
  source: &'a str,
  note: Option<&'a str>,
}

impl<T: PartialEq> Claim<T> {
  /// Picks the trusted source's value, or the worst case when no valid trust is named.
  /// `worse` is a function pointer (Java: a `BiPredicate`): true when `a` is worse than `b`.
  pub fn pick(&self, trust: Option<&str>, worse: fn(&T, &T) -> bool) -> Picked<'_, T> {
    let candidates = self.candidates();
    // `and_then` runs the closure only if `trust` holds a value (Java: `Optional.flatMap`); `position` is the index of the first match.
    let trusted_index = trust.and_then(|id| candidates.iter().position(|c| c.source == id));
    // `unwrap_or_else`: the trusted index if there is one, else compute the worst (Java: `Optional.orElseGet`).
    let index = trusted_index.unwrap_or_else(|| worst_index(&candidates, worse));
    let disagree =
      candidates.iter().enumerate().filter(|(i, c)| *i != index && c.value != candidates[index].value).map(|(_, c)| c.source).collect();
    let chosen = &candidates[index];
    Picked {
      value: chosen.value,
      fidelity: chosen.fidelity,
      source: chosen.source,
      note: chosen.note,
      trusted: trusted_index.is_some(),
      disagree,
    }
  }

  // The primary claim first, then the others in the order the file lists them.
  fn candidates(&self) -> Vec<Candidate<'_, T>> {
    let primary = Candidate {
      value: &self.value,
      fidelity: self.fidelity,
      source: &self.source,
      // `as_deref` turns an `Option<String>` into an `Option<&str>`: a borrow, no copy.
      note: self.note.as_deref(),
    };
    let others =
      self.others.iter().map(|o| Candidate { value: &o.value, fidelity: o.fidelity, source: &o.source, note: o.note.as_deref() });
    // `once(x).chain(more)` is one iterator (Java: a stream) over `x` and then `more`; `collect` gathers it into a Vec.
    std::iter::once(primary).chain(others).collect()
  }
}

// Index of the worst candidate; on a tie the earlier one stays.
fn worst_index<T>(candidates: &[Candidate<'_, T>], worse: fn(&T, &T) -> bool) -> usize {
  let mut worst = 0;
  for (i, candidate) in candidates.iter().enumerate().skip(1) {
    if worse(candidate.value, candidates[worst].value) {
      worst = i;
    }
  }
  worst
}

/// A range is worse (stricter) when its floor is higher; on a tie, when its ceiling is lower.
pub fn range_stricter(a: &VoltRange, b: &VoltRange) -> bool {
  if a.min_volts != b.min_volts {
    return a.min_volts > b.min_volts;
  }
  a.max_volts < b.max_volts
}

/// An offer list is poorer when its offers add up to fewer watts.
pub fn offers_poorer(a: &PdOffers, b: &PdOffers) -> bool {
  total_watts(a) < total_watts(b)
}

fn total_watts(list: &PdOffers) -> f64 {
  list.offers.iter().map(|o| o.volts * o.amps).sum()
}

/// A number as text: at most 3 decimals, no trailing zeros (`9.0` is "9", `3.30` is "3.3").
pub fn fmt_num(x: f64) -> String {
  let text = format!("{x:.3}");
  text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// `3.3 V`
pub fn volts_text(v: &Volts) -> String {
  format!("{} V", fmt_num(v.volts))
}

/// `9–20 V`
pub fn range_text(r: &VoltRange) -> String {
  format!("{}–{} V", fmt_num(r.min_volts), fmt_num(r.max_volts))
}

/// `3 A`
pub fn amps_text(a: &Amps) -> String {
  format!("{} A", fmt_num(a.amps))
}

/// `25 W`
pub fn watts_text(w: &Watts) -> String {
  format!("{} W", fmt_num(w.watts))
}

/// `5 V at 3 A, 9 V at 3 A`: every offer, in the list's order.
pub fn offers_text(list: &PdOffers) -> String {
  // `map(|o| ...)` is a closure (Java lambda) in an iterator chain (a stream); `collect()` gathers it into a Vec.
  let each: Vec<String> = list.offers.iter().map(|o| format!("{} V at {} A", fmt_num(o.volts), fmt_num(o.amps))).collect();
  each.join(", ")
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn fidelity_name_matches_serde() {
    let names = [Fidelity::Verified, Fidelity::Measured, Fidelity::Derived, Fidelity::Estimated].map(Fidelity::name);
    assert_eq!(names, ["verified", "measured", "derived", "estimated"]);
  }

  fn range(min_volts: f64, max_volts: f64) -> VoltRange {
    VoltRange { min_volts, max_volts }
  }

  // A claim of 3.3-5 V from src-a, with a second source saying 3.5-5 V.
  fn two_source_claim() -> Claim<VoltRange> {
    Claim {
      value: range(3.3, 5.0),
      fidelity: Fidelity::Verified,
      source: "src-a".to_string(),
      note: None,
      others: vec![Other {
        value: range(3.5, 5.0),
        fidelity: Fidelity::Measured,
        source: "src-b".to_string(),
        note: None,
        unknown: BTreeMap::new(),
      }],
      unknown: BTreeMap::new(),
    }
  }

  fn offers(list: &[(f64, f64)]) -> PdOffers {
    PdOffers { offers: list.iter().map(|&(volts, amps)| PdOffer { volts, amps }).collect() }
  }

  #[test]
  fn pick_without_trust_takes_worst() {
    let claim = two_source_claim();
    let picked = claim.pick(None, range_stricter);
    assert_eq!(*picked.value, range(3.5, 5.0));
    assert_eq!(picked.source, "src-b");
    assert!(!picked.trusted);
    assert_eq!(picked.disagree, vec!["src-a"]);
  }

  #[test]
  fn pick_with_trust_takes_named_source() {
    let claim = two_source_claim();
    let picked = claim.pick(Some("src-a"), range_stricter);
    assert_eq!(*picked.value, range(3.3, 5.0));
    assert!(picked.trusted);
    assert_eq!(picked.disagree, vec!["src-b"]);
  }

  #[test]
  fn pick_ignores_unknown_trust() {
    let claim = two_source_claim();
    let picked = claim.pick(Some("nope"), range_stricter);
    assert_eq!(*picked.value, range(3.5, 5.0));
    assert!(!picked.trusted);
  }

  #[test]
  fn offers_poorer_prefers_lower_watts() {
    // The real Anker A1340 lists (parts/anker-a1340/part.toml): the six offers are the same
    // except 12 V, at 3 A on anker-com and 1.5 A on anker-jp.
    let com = offers(&[(5.0, 3.0), (9.0, 3.0), (12.0, 3.0), (15.0, 3.0), (20.0, 5.0), (28.0, 5.0)]);
    let jp = offers(&[(5.0, 3.0), (9.0, 3.0), (12.0, 1.5), (15.0, 3.0), (20.0, 5.0), (28.0, 5.0)]);
    assert!(offers_poorer(&jp, &com));
    assert!(!offers_poorer(&com, &jp));
  }

  #[test]
  fn fmt_num_trims() {
    assert_eq!(fmt_num(9.0), "9");
    assert_eq!(fmt_num(3.3), "3.3");
    assert_eq!(fmt_num(2.50), "2.5");
    assert_eq!(fmt_num(0.1 + 0.2), "0.3");
  }
}
