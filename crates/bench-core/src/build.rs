//! A build file: which parts are placed on the bench and which pins are joined by what.

use serde::{Deserialize, Serialize};

use crate::error::DataError;

// Java: Jackson's FAIL_ON_UNKNOWN_PROPERTIES; serde's `deny_unknown_fields` makes a typo'd key an error.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
  pub name: String,
  pub part: String,
  /// The source id this placement trusts when a claim has several.
  // `#[serde(default)]`: a missing key becomes the type's default (None, or an empty Vec), not an error.
  #[serde(default)]
  pub trust: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Connect {
  /// A pin address, `<placement>.<pin>`; the link's end 0 goes here.
  pub a: String,
  /// A pin address; the link's end 1 goes here.
  pub b: String,
  /// The id of a link part (a cable or wire).
  pub link: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Build {
  pub name: String,
  #[serde(default)]
  pub what: Option<String>,
  /// Where the parts live, relative to the build folder; carried only, the core does no I/O.
  pub library: String,
  #[serde(default)]
  pub place: Vec<Place>,
  #[serde(default)]
  pub connect: Vec<Connect>,
}

/// Reads a build file's text. Whether its parts and pins exist is `resolve`'s check.
pub fn parse_build(text: &str) -> Result<Build, DataError> {
  // `?` returns early on error, converting toml's error into ours through `From<toml::de::Error>`.
  Ok(toml::from_str(text)?)
}
