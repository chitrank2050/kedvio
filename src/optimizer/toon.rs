//! Token-Oriented Object Notation (TOON) encoder for transient tool output compacting.
//!
//! Converts uniform JSON arrays into compact, single-header tabular representations
//! (`[N]{col1,col2,...}:\nval1,val2\n...`) to reduce LLM context token consumption
//! only for validated flat scalar tables. An array that is the only field of an object has that
//! field's name before the count (`items[N]{...}:`); a root array has no name. Unsupported shapes
//! retain their original output.

use serde_json::Value;

/// Result of a successful TOON encoding transformation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToonResult {
    /// The formatted TOON text representation.
    pub formatted: String,
    /// Number of records encoded in the tabular stream.
    pub record_count: usize,
    /// Byte length of the original JSON text.
    pub original_bytes: usize,
    /// Byte length of the minified TOON text.
    pub toon_bytes: usize,
}

/// Emits a bounded validated scalar table for the managed OpenCode plugin.
/// Invalid, oversized or unsupported input emits nothing and retains original client output.
pub(crate) fn encode_stdin() {
    use std::io::{Read, Write};
    let mut input = Vec::new();
    if std::io::stdin()
        .take((super::MAX_HOOK_PAYLOAD_BYTES + 1) as u64)
        .read_to_end(&mut input)
        .is_err()
        || input.len() > super::MAX_HOOK_PAYLOAD_BYTES
    {
        return;
    }
    let Ok(input) = std::str::from_utf8(&input) else {
        return;
    };
    let Some(result) = try_encode_toon(input) else {
        return;
    };
    let encoded =
        serde_json::json!({"formatted": result.formatted, "record_count": result.record_count});
    if let Ok(bytes) = serde_json::to_vec(&encoded) {
        let _ = std::io::stdout().lock().write_all(&bytes);
    }
}

/// Attempts to parse and encode arbitrary text as TOON tabular format.
///
/// Returns `Some(ToonResult)` only if:
/// 1. The input contains valid JSON representing an array of uniform objects (or a container with an items array).
/// 2. The array has at least 2 records.
/// 3. The resulting TOON representation is strictly smaller in byte size than the original text.
///
/// Otherwise, returns `None` to fail open safely and preserve the original output.
pub fn try_encode_toon(input: &str) -> Option<ToonResult> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.len() < 20 {
        return None;
    }

    let parsed: Value = serde_json::from_str(trimmed).ok()?;
    validate_source_values(trimmed)?;
    let (label, array) = extract_target_array(&parsed)?;

    if array.len() < 2 {
        return None;
    }

    let first_obj = array.first()?.as_object()?;
    if first_obj.is_empty() {
        return None;
    }

    // Header fields must not introduce delimiters or ambiguous table structure.
    let columns: Vec<String> = first_obj.keys().cloned().collect();
    if columns.iter().any(|key| {
        key.is_empty()
            || !key.chars().enumerate().all(|(index, ch)| {
                ch == '_' || ch.is_ascii_alphabetic() || (index > 0 && ch.is_ascii_digit())
            })
    }) {
        return None;
    }

    if array.iter().any(|item| {
        item.as_object().is_none_or(|object| {
            object.len() != columns.len() || columns.iter().any(|key| !object.contains_key(key))
        })
    }) {
        return None;
    }

    let mut out = String::with_capacity(trimmed.len() / 2);
    // Header: label[N]{col1,col2,...}:, without a label for a root array
    out.push_str(&format!(
        "{}[{}]{{{}}}:\n",
        label,
        array.len(),
        columns.join(",")
    ));

    // Rows
    for item in array {
        let obj = item.as_object()?;
        let row_values: Vec<String> = columns
            .iter()
            .map(|col| format_toon_value(obj.get(col)?))
            .collect::<Option<_>>()?;
        out.push_str(&row_values.join(","));
        out.push('\n');
    }

    let toon_bytes = out.len();
    let original_bytes = trimmed.len();

    // Only accept transformation if strictly smaller
    if toon_bytes < original_bytes {
        Some(ToonResult {
            formatted: out,
            record_count: array.len(),
            original_bytes,
            toon_bytes,
        })
    } else {
        None
    }
}

// Value parsing can erase duplicate keys or round large numbers. Decline inputs
// whose facts cannot survive parsing, rather than inventing a broader codec.
fn validate_source_values(input: &str) -> Option<()> {
    let bytes = input.as_bytes();
    let mut objects: Vec<std::collections::HashSet<String>> = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'{' => {
                objects.push(std::collections::HashSet::new());
                index += 1;
            }
            b'}' => {
                objects.pop()?;
                index += 1;
            }
            b'"' => {
                let start = index;
                index += 1;
                while index < bytes.len() && bytes[index] != b'"' {
                    if bytes[index] == b'\\' {
                        index += 1;
                    }
                    index += 1;
                }
                index += 1;
                let text = input.get(start..index)?;
                let mut next = index;
                while next < bytes.len() && bytes[next].is_ascii_whitespace() {
                    next += 1;
                }
                if bytes.get(next) == Some(&b':') {
                    let key: String = serde_json::from_str(text).ok()?;
                    if !objects.last_mut()?.insert(key) {
                        return None;
                    }
                }
            }
            b'-' | b'0'..=b'9' => {
                let start = index;
                while index < bytes.len()
                    && matches!(bytes[index], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
                {
                    index += 1;
                }
                let original = input.get(start..index)?;
                let number: serde_json::Number = serde_json::from_str(original).ok()?;
                if number.to_string() != original {
                    return None;
                }
            }
            _ => index += 1,
        }
    }
    Some(())
}

/// Identifies an array suitable for tabular conversion, with the name of the field holding it.
/// The name is empty only for a root array, so that the two stay distinguishable.
fn extract_target_array(val: &Value) -> Option<(&str, &Vec<Value>)> {
    match val {
        Value::Array(arr) => Some(("", arr)),
        Value::Object(map) if map.len() == 1 => {
            let (label, value) = map.iter().next()?;
            if label.is_empty() || !label.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return None;
            }
            Some((label, value.as_array()?))
        }
        _ => None,
    }
}

/// Formats a single JSON value for compact TOON row placement.
fn format_toon_value(val: &Value) -> Option<String> {
    match val {
        Value::Null | Value::Bool(_) | Value::Number(_) => Some(val.to_string()),
        Value::String(s) => serde_json::to_string(s).ok(),
        Value::Array(_) | Value::Object(_) => None,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    #[test]
    fn test_encode_toon_uniform_array() {
        let json = r#"[
  { "id": 1, "name": "service-alpha", "status": "active" },
  { "id": 2, "name": "service-beta", "status": "pending" },
  { "id": 3, "name": "service-gamma", "status": "active" }
]"#;

        let result = try_encode_toon(json).expect("should encode uniform array to TOON");
        assert_eq!(result.record_count, 3);
        assert!(result.toon_bytes < result.original_bytes);
        assert!(result.formatted.starts_with("[3]{id,name,status}:\n"));
        assert!(
            result
                .formatted
                .contains("1,\"service-alpha\",\"active\"\n")
        );
        assert!(
            result
                .formatted
                .contains("2,\"service-beta\",\"pending\"\n")
        );
    }

    #[test]
    fn test_encode_toon_object_container() {
        let json = r#"{
  "tools": [
    { "name": "read_file", "category": "fs" },
    { "name": "write_file", "category": "fs" }
  ]
}"#;

        let result = try_encode_toon(json).expect("should encode object container");
        assert_eq!(result.record_count, 2);
        assert!(result.formatted.starts_with("tools[2]{category,name}:\n"));
    }

    #[test]
    fn test_encode_toon_skips_non_json_or_single_item() {
        assert!(try_encode_toon("not a json string").is_none());
        assert!(try_encode_toon(r#"[{"id": 1}]"#).is_none());
        assert!(try_encode_toon(r#"{"count": 42}"#).is_none());
    }

    #[test]
    fn test_encode_toon_escapes_commas_in_strings() {
        let json = r#"[
  { "name": "item, with, commas", "value": 100 },
  { "name": "clean item", "value": 200 }
]"#;

        let result = try_encode_toon(json).expect("should encode");
        assert!(result.formatted.contains("\"item, with, commas\",100"));
        assert!(result.formatted.contains("\"clean item\",200"));
    }
}
