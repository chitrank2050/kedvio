//! Format-preserving JSON read/write utilities.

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
            let entries: Vec<(&String, &serde_json::Value)> = map.iter().collect();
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

/// Read a JSON file, returning the parsed value and detected indent width.
pub fn read_json(path: &Path) -> Result<Option<(serde_json::Value, usize)>, KedvioError> {
    if !path.exists() {
        return Ok(None);
    }
    let bytes = std::fs::read(path)?;
    if !std::str::from_utf8(&bytes).is_ok() {
        return Err(KedvioError::NonUtf8 {
            path: path.to_path_buf(),
        });
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| KedvioError::NonUtf8 {
        path: path.to_path_buf(),
    })?;
    let value =
        serde_json::from_str(text).map_err(|e| KedvioError::InvalidConfig(e.to_string()))?;
    Ok(Some((value, detect_indent(text))))
}

/// Write a JSON value to `path` using the detected (or given) indent.
///
/// Creates a backup at `backup_path` before overwriting.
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
    let content = to_pretty(value, indent);
    super::atomic_write(path, content.as_bytes())?;
    Ok(())
}
