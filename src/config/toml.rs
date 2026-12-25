//! Format-preserving TOML read/write utilities.

use std::collections::BTreeMap;
use std::path::Path;

use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, Value};

use crate::catalog::schema::McpEntry;
use crate::core::error::KedvioError;

/// Read a TOML file, returning the parsed mutable document preserving formatting.
///
/// # Errors
///
/// Returns [`KedvioError::NonUtf8`] if the file contains non-UTF-8 bytes,
/// or [`KedvioError::InvalidConfig`] if the TOML syntax is invalid.
pub fn read_toml(path: &Path) -> Result<Option<DocumentMut>, KedvioError> {
    if !path.exists() {
        return Ok(None);
    }
    let bytes = std::fs::read(path)?;
    let text = std::str::from_utf8(&bytes).map_err(|_| KedvioError::NonUtf8 {
        path: path.to_path_buf(),
    })?;
    let doc = text
        .parse::<DocumentMut>()
        .map_err(|e| KedvioError::InvalidConfig(format!("{}: {e}", path.display())))?;
    Ok(Some(doc))
}

/// Write a TOML document to `path`, preserving formatting and comments.
///
/// Creates a backup at `backup_path` before overwriting if provided and the destination exists.
///
/// # Errors
///
/// Returns [`KedvioError::Io`] if creating parent directories, backing up, or writing fails.
pub fn write_toml(
    path: &Path,
    doc: &DocumentMut,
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
    let content = doc.to_string();
    super::atomic_write(path, content.as_bytes())?;
    Ok(())
}

/// Retrieve an MCP entry from the `mcp_servers` section of a TOML document.
///
/// Supports both standard tables `[mcp_servers.<id>]` and inline tables `mcp_servers = { ... }`.
///
/// # Errors
///
/// Returns [`KedvioError::InvalidConfig`] if the entry exists but has an invalid structure.
pub fn get_mcp_entry(doc: &DocumentMut, server_id: &str) -> Result<Option<McpEntry>, KedvioError> {
    let servers_item = match doc.get("mcp_servers") {
        Some(item) => item,
        None => return Ok(None),
    };

    if let Some(table) = servers_item.as_table() {
        if let Some(item) = table.get(server_id) {
            return parse_server_item(item, server_id);
        }
    } else if let Some(inline) = servers_item.as_inline_table() {
        if let Some(val) = inline.get(server_id) {
            if let Some(it) = val.as_inline_table() {
                return parse_inline_server_table(it, server_id);
            }
        }
    }

    Ok(None)
}

fn parse_server_item(item: &Item, server_id: &str) -> Result<Option<McpEntry>, KedvioError> {
    if let Some(table) = item.as_table() {
        parse_table_server(table, server_id)
    } else if let Some(val) = item.as_value() {
        if let Some(it) = val.as_inline_table() {
            parse_inline_server_table(it, server_id)
        } else {
            Err(KedvioError::InvalidConfig(format!(
                "mcp_servers.{server_id} is not a table"
            )))
        }
    } else {
        Err(KedvioError::InvalidConfig(format!(
            "mcp_servers.{server_id} is not a table"
        )))
    }
}

fn parse_table_server(table: &Table, server_id: &str) -> Result<Option<McpEntry>, KedvioError> {
    let command = table
        .get("command")
        .and_then(|i| i.as_str())
        .ok_or_else(|| {
            KedvioError::InvalidConfig(format!("mcp_servers.{server_id} missing command"))
        })?
        .to_string();

    let args = parse_args_from_item(table.get("args"));
    let base_args = parse_args_from_item(table.get("base_args"));
    let env = parse_env_from_item(table.get("env"));
    let env_var = table
        .get("env_var")
        .and_then(|i| i.as_str())
        .map(String::from);

    Ok(Some(McpEntry {
        command,
        args,
        base_args,
        env,
        env_var,
    }))
}

fn parse_inline_server_table(
    table: &InlineTable,
    server_id: &str,
) -> Result<Option<McpEntry>, KedvioError> {
    let command = table
        .get("command")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            KedvioError::InvalidConfig(format!("mcp_servers.{server_id} missing command"))
        })?
        .to_string();

    let args = if let Some(val) = table.get("args") {
        if let Some(arr) = val.as_array() {
            arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    let base_args = if let Some(val) = table.get("base_args") {
        if let Some(arr) = val.as_array() {
            arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    let env = if let Some(val) = table.get("env") {
        if let Some(it) = val.as_inline_table() {
            let mut map = BTreeMap::new();
            for (k, v) in it.iter() {
                if let Some(s) = v.as_str() {
                    map.insert(k.to_string(), s.to_string());
                }
            }
            map
        } else {
            BTreeMap::new()
        }
    } else {
        BTreeMap::new()
    };

    let env_var = table
        .get("env_var")
        .and_then(|v| v.as_str())
        .map(String::from);

    Ok(Some(McpEntry {
        command,
        args,
        base_args,
        env,
        env_var,
    }))
}

fn parse_args_from_item(item: Option<&Item>) -> Vec<String> {
    let Some(item) = item else {
        return Vec::new();
    };
    if let Some(arr) = item.as_array() {
        arr.iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect()
    } else if let Some(val) = item.as_value() {
        if let Some(arr) = val.as_array() {
            arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    }
}

fn parse_env_from_item(item: Option<&Item>) -> BTreeMap<String, String> {
    let Some(item) = item else {
        return BTreeMap::new();
    };
    let mut env = BTreeMap::new();
    if let Some(table) = item.as_table() {
        for (k, v) in table.iter() {
            if let Some(s) = v.as_str() {
                env.insert(k.to_string(), s.to_string());
            }
        }
    } else if let Some(val) = item.as_value() {
        if let Some(it) = val.as_inline_table() {
            for (k, v) in it.iter() {
                if let Some(s) = v.as_str() {
                    env.insert(k.to_string(), s.to_string());
                }
            }
        }
    }
    env
}

/// Insert or update an MCP entry under `[mcp_servers.<server_id>]` in a TOML document.
pub fn set_mcp_entry(doc: &mut DocumentMut, server_id: &str, entry: &McpEntry) {
    let mut server_table = Table::new();
    server_table.insert("command", toml_edit::value(&entry.command));

    let mut args_arr = Array::new();
    for a in &entry.args {
        args_arr.push(a.as_str());
    }
    server_table.insert("args", Item::Value(Value::Array(args_arr)));

    if !entry.base_args.is_empty() {
        let mut base_arr = Array::new();
        for a in &entry.base_args {
            base_arr.push(a.as_str());
        }
        server_table.insert("base_args", Item::Value(Value::Array(base_arr)));
    }

    if !entry.env.is_empty() {
        let mut env_table = Table::new();
        for (k, v) in &entry.env {
            env_table.insert(k, toml_edit::value(v));
        }
        server_table.insert("env", Item::Table(env_table));
    }

    if let Some(ref env_var) = entry.env_var {
        server_table.insert("env_var", toml_edit::value(env_var));
    }

    if !doc.contains_key("mcp_servers") {
        let mut servers_table = Table::new();
        servers_table.set_implicit(true);
        doc.insert("mcp_servers", Item::Table(servers_table));
    }

    if let Some(servers) = doc.get_mut("mcp_servers").and_then(|i| i.as_table_mut()) {
        servers.insert(server_id, Item::Table(server_table));
    } else if let Some(servers) = doc
        .get_mut("mcp_servers")
        .and_then(|i| i.as_value_mut())
        .and_then(|v| v.as_inline_table_mut())
    {
        let mut it = InlineTable::new();
        it.insert("command", Value::from(entry.command.clone()));
        let mut args_arr = Array::new();
        for a in &entry.args {
            args_arr.push(a.as_str());
        }
        it.insert("args", Value::Array(args_arr));
        if !entry.base_args.is_empty() {
            let mut base_arr = Array::new();
            for a in &entry.base_args {
                base_arr.push(a.as_str());
            }
            it.insert("base_args", Value::Array(base_arr));
        }
        if !entry.env.is_empty() {
            let mut env_it = InlineTable::new();
            for (k, v) in &entry.env {
                env_it.insert(k, Value::from(v.clone()));
            }
            it.insert("env", Value::InlineTable(env_it));
        }
        if let Some(ref env_var) = entry.env_var {
            it.insert("env_var", Value::from(env_var.clone()));
        }
        servers.insert(server_id, Value::InlineTable(it));
    }
    canonicalize_toml_mcp_servers(doc);
}

/// Canonicalizes the ordering of MCP tool registrations in a TOML document.
pub fn canonicalize_toml_mcp_servers(doc: &mut DocumentMut) {
    if let Some(servers) = doc.get("mcp_servers").and_then(|i| i.as_table()) {
        let mut keys: Vec<String> = servers.iter().map(|(k, _)| k.to_string()).collect();
        keys.sort();
        let mut new_table = toml_edit::Table::new();
        new_table.set_implicit(servers.is_implicit());
        let min_pos = servers
            .iter()
            .filter_map(|(_, item)| item.as_table().and_then(|t| t.position()))
            .min()
            .unwrap_or(0);
        for (i, key) in keys.into_iter().enumerate() {
            if let Some(item) = servers.get(&key) {
                let mut cloned = item.clone();
                if let Some(t) = cloned.as_table_mut() {
                    t.set_position(Some(min_pos + i as isize));
                    if i > 0 {
                        t.decor_mut().set_prefix("\n");
                    }
                }
                new_table.insert(&key, cloned);
            }
        }
        new_table.sort_values();
        doc.insert("mcp_servers", toml_edit::Item::Table(new_table));
    } else if let Some(servers) = doc
        .get_mut("mcp_servers")
        .and_then(|i| i.as_value_mut())
        .and_then(|v| v.as_inline_table_mut())
    {
        servers.sort_values();
    }
}

/// Checks if the mcp_servers table keys in a TOML document are sorted alphabetically.
pub fn is_toml_mcp_servers_cache_aligned(doc: &DocumentMut) -> bool {
    if let Some(servers) = doc.get("mcp_servers").and_then(|i| i.as_table()) {
        let keys: Vec<&str> = servers.iter().map(|(k, _)| k).collect();
        for window in keys.windows(2) {
            if window[0] > window[1] {
                return false;
            }
        }
    } else if let Some(servers) = doc
        .get("mcp_servers")
        .and_then(|i| i.as_value())
        .and_then(|v| v.as_inline_table())
    {
        let keys: Vec<&str> = servers.iter().map(|(k, _)| k).collect();
        for window in keys.windows(2) {
            if window[0] > window[1] {
                return false;
            }
        }
    }
    true
}

/// Remove an MCP entry for `server_id` from the `mcp_servers` section of a TOML document.
///
/// If `mcp_servers` becomes empty after removal, the section is removed entirely.
pub fn remove_mcp_entry(doc: &mut DocumentMut, server_id: &str) {
    let mut remove_parent = false;
    if let Some(servers) = doc.get_mut("mcp_servers").and_then(|i| i.as_table_mut()) {
        servers.remove(server_id);
        if servers.is_empty() {
            remove_parent = true;
        }
    } else if let Some(servers) = doc
        .get_mut("mcp_servers")
        .and_then(|i| i.as_value_mut())
        .and_then(|v| v.as_inline_table_mut())
    {
        servers.remove(server_id);
        if servers.is_empty() {
            remove_parent = true;
        }
    }

    if remove_parent {
        doc.remove("mcp_servers");
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]
    use super::*;

    #[test]
    fn test_set_mcp_entry_canonical_sorting() {
        let mut doc = DocumentMut::new();

        let zebra_entry = McpEntry {
            command: "zebra-cmd".into(),
            args: vec![],
            base_args: vec![],
            env: BTreeMap::new(),
            env_var: None,
        };
        let alpha_entry = McpEntry {
            command: "alpha-cmd".into(),
            args: vec![],
            base_args: vec![],
            env: BTreeMap::new(),
            env_var: None,
        };

        // Insert zebra first, then alpha
        set_mcp_entry(&mut doc, "zebra", &zebra_entry);
        set_mcp_entry(&mut doc, "alpha", &alpha_entry);

        let toml_str = doc.to_string();
        let alpha_pos = toml_str.find("alpha").expect("alpha found");
        let zebra_pos = toml_str.find("zebra").expect("zebra found");

        assert!(
            alpha_pos < zebra_pos,
            "mcp_servers keys must be canonically sorted alphabetically"
        );
    }

    #[test]
    fn test_is_toml_mcp_servers_cache_aligned() {
        let sorted: DocumentMut = r#"
[mcp_servers.alpha]
command = "alpha"
args = []

[mcp_servers.zebra]
command = "zebra"
args = []
"#
        .parse()
        .expect("parse sorted");
        assert!(is_toml_mcp_servers_cache_aligned(&sorted));

        let unsorted: DocumentMut = r#"
[mcp_servers.zebra]
command = "zebra"
args = []

[mcp_servers.alpha]
command = "alpha"
args = []
"#
        .parse()
        .expect("parse unsorted");
        assert!(!is_toml_mcp_servers_cache_aligned(&unsorted));
    }

    #[test]
    fn test_canonicalize_toml_mcp_servers_subtables() {
        let mut unsorted: DocumentMut = r#"
[mcp_servers.zebra]
command = "zebra"
args = []

[mcp_servers.alpha]
command = "alpha"
args = []
"#
        .parse()
        .expect("parse unsorted");
        canonicalize_toml_mcp_servers(&mut unsorted);
        let re_parsed: DocumentMut = unsorted.to_string().parse().expect("re-parse");
        assert!(is_toml_mcp_servers_cache_aligned(&re_parsed));
    }
}
