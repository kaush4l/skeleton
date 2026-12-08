//! The library: every part the bench knows, found by id.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::error::DataError;
use crate::part::Part;

// Debug, Clone and Serialize: the library is state a report can dump.
#[derive(Debug, Clone, Serialize)]
pub struct Library {
  pub parts: BTreeMap<String, Part>,
}

impl Library {
  /// Gathers parts by id; two parts with one id is an error.
  pub fn new(parts: Vec<Part>) -> Result<Library, DataError> {
    let mut by_id = BTreeMap::new();
    for part in parts {
      let id = part.id.clone();
      if by_id.insert(id.clone(), part).is_some() {
        return Err(DataError::new(format!("two parts have the id \"{id}\"")));
      }
    }
    Ok(Library { parts: by_id })
  }

  pub fn get(&self, id: &str) -> Option<&Part> {
    self.parts.get(id)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::part::parse_part;

  #[test]
  fn library_rejects_duplicate_id() {
    let text = "id = \"twin\"\nname = \"Twin\"\nkind = \"device\"\n";
    let first = parse_part(text).unwrap();
    let second = parse_part(text).unwrap();
    let err = Library::new(vec![first, second]).unwrap_err();
    assert!(err.what.contains("twin"), "{}", err.what);
  }
}
