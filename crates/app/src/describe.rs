//! Describing a struct the way the MCP standard describes a tool, and
//! reading JSON into one. Tools (their arguments) and components (their
//! data) are both a struct with `///` docs, so both are described and read
//! here, the same way: a name, a description and a JSON Schema.

use schemars::generate::SchemaSettings;
use schemars::{JsonSchema, Schema};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// A struct as MCP lists a tool (`tools/list`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Description {
    pub name: &'static str,
    pub description: String,
    pub input_schema: Value,
}

/// The JSON Schema of a struct, its `///` docs included. Sub-schemas
/// inline, so a nested field (one value in save_theme) is described where
/// it is used, not by a reference elsewhere.
pub fn schema<T: JsonSchema>() -> Schema {
    SchemaSettings::draft2020_12()
        .with(|settings| settings.inline_subschemas = true)
        .into_generator()
        .into_root_schema_for::<T>()
}

/// A struct described as MCP describes a tool, from its schema: the
/// struct's `///` doc is the description, each field's doc its own.
pub fn describe(name: &'static str, mut schema: Schema) -> Description {
    join_lines(schema.as_object_mut().expect("a struct's schema is an object"));
    let description = match schema.remove("description") {
        Some(Value::String(text)) => text,
        _ => String::new(),
    };
    // The struct's name and the schema's draft say nothing to a model.
    schema.remove("title");
    schema.remove("$schema");
    Description { name, description, input_schema: schema.to_value() }
}

/// A struct read from JSON, or why it cannot be: an unknown field, a
/// missing one, a value of the wrong kind.
pub fn read_json<T: DeserializeOwned>(json: Value) -> Result<T, String> {
    serde_json::from_value(json).map_err(|e| e.to_string())
}

/// Every description in a schema, its lines joined the way rustdoc joins a
/// `///` paragraph: one line break is a space, a blank line stays.
fn join_lines(schema: &mut serde_json::Map<String, Value>) {
    for (key, value) in schema.iter_mut() {
        match value {
            Value::String(text) if key == "description" => {
                let paragraphs: Vec<String> = text.split("\n\n").map(|paragraph| paragraph.replace('\n', " ")).collect();
                *text = paragraphs.join("\n\n");
            }
            Value::Object(inner) => join_lines(inner),
            _ => {}
        }
    }
}
