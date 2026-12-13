//! Records: what a page shows that is not part of it. Each belongs to a
//! place (`projects`), and holds named words. Some ship with the app
//! (`ui/data/projects/`); the rest are kept, one document per place, one
//! section per record, named by its id:
//!
//! ```markdown
//! ## projects-1
//! - title: Cell explorer
//! ```

use serde_json::{Map, Value};

use crate::Document;

/// One record: its id, unique in its place, and its words, by name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Record {
    pub id: String,
    pub values: Vec<(String, String)>,
}

/// The records kept for one place, in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Records {
    pub records: Vec<Record>,
    /// What the source held that is not a record, one line each.
    pub notes: Vec<String>,
}

impl Document for Records {
    fn from_tree(tree: Value) -> Records {
        let mut read = Records::default();
        let Value::Object(sections) = tree else { return read };
        for (id, section) in sections {
            let Value::Object(pairs) = section else {
                read.notes.push(format!("{id}: not used; only records are kept here"));
                continue;
            };
            let mut record = Record { id, values: Vec::new() };
            for (key, value) in pairs {
                match value {
                    Value::String(words) => record.values.push((key, words)),
                    _ => read.notes.push(format!("[{}] {key}: not text, so not used", record.id)),
                }
            }
            read.records.push(record);
        }
        read
    }

    fn to_tree(&self) -> Value {
        let section = |record: &Record| {
            let pairs: Map<String, Value> = record.values.iter().map(|(key, words)| (key.clone(), Value::from(words.as_str()))).collect();
            (record.id.clone(), Value::Object(pairs))
        };
        Value::Object(self.records.iter().map(section).collect())
    }

    fn notes(&mut self) -> &mut Vec<String> {
        &mut self.notes
    }
}

impl Records {
    /// Keep `record`: in place of the one with its id, or last. True when
    /// it replaced one.
    pub fn keep(&mut self, record: Record) -> bool {
        match self.records.iter_mut().find(|old| old.id == record.id) {
            Some(old) => {
                *old = record;
                true
            }
            None => {
                self.records.push(record);
                false
            }
        }
    }

    /// Drop the record with this id. True when there was one.
    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.records.len();
        self.records.retain(|record| record.id != id);
        self.records.len() < before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_read_back_as_they_were_written() {
        let mut kept = Records::default();
        let record = |id: &str, title: &str| Record { id: id.to_string(), values: vec![("title".to_string(), title.to_string())] };
        assert!(!kept.keep(record("a", "One")));
        assert!(!kept.keep(record("b", "Two: more")));
        assert!(kept.keep(record("a", "Changed")));
        for file_name in crate::format::file_names("projects") {
            let text = kept.to_file(&file_name).unwrap();
            assert_eq!(Records::from_file(&file_name, &text).unwrap(), kept, "{file_name}");
        }
        assert!(kept.remove("a") && !kept.remove("a"));
        assert_eq!(kept.records, [record("b", "Two: more")]);
    }
}
