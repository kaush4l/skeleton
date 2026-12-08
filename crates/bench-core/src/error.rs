//! The one error the core gives back for bad data: a sentence naming what is wrong.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct DataError {
  pub what: String,
}

impl DataError {
  pub fn new(what: impl Into<String>) -> DataError {
    DataError { what: what.into() }
  }
}

impl fmt::Display for DataError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.what)
  }
}

// Java: a checked exception that implements `Exception`; this lets `?` use it as one.
impl std::error::Error for DataError {}

// `?` on a TOML read turns toml's error into ours, keeping its message (it names the key and line).
impl From<toml::de::Error> for DataError {
  fn from(error: toml::de::Error) -> DataError {
    DataError::new(error.to_string())
  }
}
