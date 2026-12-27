//! Format-preserving JSON read/write utilities.

/// Comment-preserving edits for editor configuration documents.
pub mod document;

use std::path::Path;

use crate::core::error::KedvioError;

/// Detect the indentation width used in a JSON document.
///
/// Inspects the first line that starts with whitespace and counts leading
/// spaces. Falls back to 2 when no indented line is found.
pub fn detect_indent(text: &str) -> usize {
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || !line.starts_with(' ') {
            continue;
        }
        let indent = line.len() - trimmed.len();
        if indent > 0 {
            return indent;
        }
    }
    2
}

/// Serialize a JSON value to a pretty-printed string with the given indent.
pub fn to_pretty(value: &serde_json::Value, indent: usize) -> String {
    let mut out = String::new();
    write_value(&mut out, value, indent, 0);
    out.push('\n');
    out
}

/// Write a JSON string body with escapes, without surrounding quotes.
fn write_escaped(out: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let code = c as u32;
                out.push_str(&format!("\\u{:04x}", code));
            }
            c => out.push(c),
        }
    }
}

/// Write a JSON value with the given indent width (spaces only).
fn write_value(out: &mut String, value: &serde_json::Value, indent: usize, depth: usize) {
    let pad = " ".repeat(indent * (depth + 1));
    let close_pad = " ".repeat(indent * depth);

    match value {
        serde_json::Value::Object(map) => {
            if map.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            let mut entries: Vec<(&String, &serde_json::Value)> = map.iter().collect();
            entries.sort_by_key(|(k, _)| *k);
            for (i, (k, v)) in entries.iter().enumerate() {
                out.push_str(&pad);
                out.push('"');
                write_escaped(out, k);
                out.push_str("\": ");
                write_value(out, v, indent, depth + 1);
                if i + 1 < entries.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&close_pad);
            out.push('}');
        }
        serde_json::Value::Array(arr) => {
            if arr.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            for (i, v) in arr.iter().enumerate() {
                out.push_str(&pad);
                write_value(out, v, indent, depth + 1);
                if i + 1 < arr.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&close_pad);
            out.push(']');
        }
        other => {
            out.push_str(&other.to_string());
        }
    }
}

/// Recursively sorts all JSON object keys in lexicographical (canonical alphabetical) order.
pub fn canonicalize_json_keys(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            let mut entries: Vec<(String, serde_json::Value)> =
                std::mem::take(map).into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            for (k, mut v) in entries {
                canonicalize_json_keys(&mut v);
                map.insert(k, v);
            }
        }
        serde_json::Value::Array(arr) => {
            for v in arr {
                canonicalize_json_keys(v);
            }
        }
        _ => {}
    }
}

/// Read a JSON file, returning the parsed value and detected indent width.
pub fn read_json(path: &Path) -> Result<Option<(serde_json::Value, usize)>, KedvioError> {
    if !path.exists() {
        return Ok(None);
    }
    let bytes = std::fs::read(path)?;
    let text = std::str::from_utf8(&bytes).map_err(|_| KedvioError::NonUtf8 {
        path: path.to_path_buf(),
    })?;
    let value = serde_json::from_str(text)
        .map_err(|e| KedvioError::InvalidConfig(format!("{}: {e}", path.display())))?;
    Ok(Some((value, detect_indent(text))))
}

/// Write a JSON value to `path` using the detected (or given) indent.
///
/// Ensures deterministic canonical key ordering and creates a backup at `backup_path`
/// before overwriting if the destination exists.
pub fn write_json(
    path: &Path,
    value: &serde_json::Value,
    indent: usize,
    backup_path: Option<&Path>,
) -> Result<(), KedvioError> {
    if let Some(backup) = backup_path {
        if path.exists() {
            if let Some(parent) = backup.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(path, backup)?;
        }
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut canonical_value = value.clone();
    canonicalize_json_keys(&mut canonical_value);
    let content = to_pretty(&canonical_value, indent);
    super::atomic_write(path, content.as_bytes())?;
    Ok(())
}

/// Checks if the keys of a given JSON section in raw text are ordered alphabetically.
pub fn is_json_section_cache_aligned(raw_text: &str, section_name: &str, keys: &[String]) -> bool {
    if keys.len() <= 1 {
        return true;
    }
    let Some(section_idx) = raw_text.find(&format!("\"{section_name}\"")) else {
        return true;
    };
    let text_after_section = &raw_text[section_idx..];

    let mut key_positions = Vec::new();
    for key in keys {
        let pattern = format!("\"{key}\"");
        if let Some(pos) = text_after_section.find(&pattern) {
            key_positions.push((key.as_str(), pos));
        }
    }

    if key_positions.len() <= 1 {
        return true;
    }

    key_positions.sort_by_key(|(_, pos)| *pos);
    for window in key_positions.windows(2) {
        if window[0].0 > window[1].0 {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]
    use super::*;
    use serde_json::json;

    #[test]
    fn test_is_json_section_cache_aligned() {
        let sorted = r#"{"mcpServers": {"alpha": {}, "zebra": {}}}"#;
        assert!(is_json_section_cache_aligned(
            sorted,
            "mcpServers",
            &["alpha".into(), "zebra".into()]
        ));

        let unsorted = r#"{"mcpServers": {"zebra": {}, "alpha": {}}}"#;
        assert!(!is_json_section_cache_aligned(
            unsorted,
            "mcpServers",
            &["alpha".into(), "zebra".into()]
        ));
    }

    #[test]
    fn test_detect_indent() {
        let text_2 = "{\n  \"a\": 1\n}";
        assert_eq!(detect_indent(text_2), 2);

        let text_4 = "{\n    \"a\": 1\n}";
        assert_eq!(detect_indent(text_4), 4);

        let text_flat = "{\"a\": 1}";
        assert_eq!(detect_indent(text_flat), 2);
    }

    #[test]
    fn test_canonicalize_and_pretty_sorting() {
        let val = json!({
            "zebra": 1,
            "alpha": {
                "omega": 2,
                "beta": 3
            },
            "middle": [
                {
                    "z": 10,
                    "a": 20
                }
            ]
        });

        let pretty = to_pretty(&val, 2);
        let alpha_pos = pretty.find("\"alpha\"").expect("alpha");
        let middle_pos = pretty.find("\"middle\"").expect("middle");
        let zebra_pos = pretty.find("\"zebra\"").expect("zebra");

        assert!(alpha_pos < middle_pos);
        assert!(middle_pos < zebra_pos);

        let beta_pos = pretty.find("\"beta\"").expect("beta");
        let omega_pos = pretty.find("\"omega\"").expect("omega");
        assert!(beta_pos < omega_pos);

        let a_pos = pretty.find("\"a\": 20").expect("a: 20");
        let z_pos = pretty.find("\"z\": 10").expect("z: 10");
        assert!(a_pos < z_pos);
    }
}
