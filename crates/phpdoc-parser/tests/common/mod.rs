//! Shared test code: the recorded data, and nodes to and from the JSON
//! form of `oracle/recorders/lib/bootstrap.php` (`export_value()`).
//!
//! Upstream: none

pub mod dump;
pub mod load;

use std::sync::LazyLock;

use serde_json::Value;

/// `tests/data/type_parser.json`.
pub static TYPE_PARSER: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/type_parser.json")).expect("recorded JSON")
});

/// `tests/data/php_doc_parser.json`.
pub static PHP_DOC_PARSER: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/php_doc_parser.json")).expect("recorded JSON")
});

/// `tests/data/printer.json`.
pub static PRINTER: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/printer.json")).expect("recorded JSON")
});

/// `tests/data/grammars.json`.
pub static GRAMMARS: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/grammars.json")).expect("recorded JSON")
});

/// The rows of one section of a recording.
pub fn rows<'a>(data: &'a Value, section: &str) -> &'a [Value] {
    data[section].as_array().map_or(&[], Vec::as_slice)
}

/// A recorded string: a JSON string, or `{"bytes": hex}` for one that is
/// not UTF-8.
pub fn bytes(value: &Value) -> Vec<u8> {
    match value {
        Value::String(s) => s.as_bytes().to_vec(),
        Value::Object(o) => {
            let hex = o["bytes"].as_str().expect("hex");
            (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex digit"))
                .collect()
        }
        _ => panic!("not a string: {value}"),
    }
}

/// Which attributes [`strip`] keeps.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// None (`unsetAllAttributes()`).
    Nothing,
    /// Only comments, and only a non-empty list
    /// (`unsetAllAttributesButComments()`).
    Comments,
}

/// A node's JSON form with its attributes reduced as `keep` says.
pub fn strip(value: &Value, keep: Keep) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(|v| strip(v, keep)).collect()),
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, v) in map {
                if k == "attributes" {
                    let mut attributes = serde_json::Map::new();
                    if keep == Keep::Comments
                        && let Some(comments) = v.get("comments")
                        && comments.as_array().is_some_and(|c| !c.is_empty())
                    {
                        attributes.insert("comments".into(), strip(comments, keep));
                    }
                    out.insert(k.clone(), Value::Object(attributes));
                } else {
                    out.insert(k.clone(), strip(v, keep));
                }
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

/// Every node object in `value` (an object with "attributes"), with its
/// JSON path.
pub fn nodes(value: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    collect_nodes(value, &mut out);
    out
}

fn collect_nodes<'a>(value: &'a Value, out: &mut Vec<&'a Value>) {
    match value {
        Value::Array(items) => items.iter().for_each(|v| collect_nodes(v, out)),
        Value::Object(map) => {
            if map.contains_key("attributes") {
                out.push(value);
            }
            for (k, v) in map {
                if k != "attributes" {
                    collect_nodes(v, out);
                }
            }
        }
        _ => {}
    }
}
