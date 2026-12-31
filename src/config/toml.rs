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

/// The table of `server_id`, whichever way the document writes it.
fn server_table(doc: &DocumentMut, server_id: &str) -> Option<Table> {
    let server = doc.get("mcp_servers")?.get(server_id)?;
    server.clone().into_table().ok()
}

/// Puts `server` into the `mcp_servers` section, written the way that section is.
fn put_server(doc: &mut DocumentMut, server_id: &str, server: Table) {
    let servers = doc.entry("mcp_servers").or_insert_with(|| {
        let mut table = Table::new();
        table.set_implicit(true);
        Item::Table(table)
    });
    if let Some(servers) = servers.as_table_mut() {
        servers.insert(server_id, Item::Table(server));
    } else if let Some(servers) = servers.as_inline_table_mut() {
        servers.insert(server_id, Value::InlineTable(server.into_inline_table()));
    }
}

/// Insert or update an MCP entry under `[mcp_servers.<server_id>]` in a TOML document.
pub fn set_mcp_entry(doc: &mut DocumentMut, server_id: &str, entry: &McpEntry) {
    // Settings the user added, such as a timeout, stay.
    let mut server = server_table(doc, server_id).unwrap_or_default();
    for key in ["base_args", "env", "env_var"] {
        server.remove(key);
    }
    server.insert("command", toml_edit::value(&entry.command));
    let list = |items: &[String]| toml_edit::value(items.iter().collect::<Array>());
    server.insert("args", list(&entry.args));
    if !entry.base_args.is_empty() {
        server.insert("base_args", list(&entry.base_args));
    }
    if !entry.env.is_empty() {
        let mut env = Table::new();
        for (key, value) in &entry.env {
            env.insert(key, toml_edit::value(value));
        }
        server.insert("env", Item::Table(env));
    }
    if let Some(env_var) = &entry.env_var {
        server.insert("env_var", toml_edit::value(env_var));
    }
    put_server(doc, server_id, server);
}

/// Copies the table of `server_id` from one document to another.
pub fn copy_server(from: &DocumentMut, to: &mut DocumentMut, server_id: &str) {
    if let Some(mut server) = server_table(from, server_id) {
        server.set_position(None);
        put_server(to, server_id, server);
    }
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
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn settings_the_user_added_stay_however_the_server_is_written() {
        let entry = McpEntry {
            command: "new".into(),
            args: vec!["serve".into()],
            base_args: Vec::new(),
            env: [("KEY".to_string(), "value".to_string())].into(),
            env_var: None,
        };
        for text in [
            "[mcp_servers.x]\ncommand = \"old\"\ntool_timeout_sec = 90\n",
            "[mcp_servers]\nx = { command = \"old\", tool_timeout_sec = 90 }\n",
            "mcp_servers = { x = { command = \"old\", tool_timeout_sec = 90 } }\n",
        ] {
            let before: DocumentMut = text.parse().unwrap();
            let mut doc = before.clone();
            set_mcp_entry(&mut doc, "x", &entry);
            let saved: DocumentMut = doc.to_string().parse().unwrap();
            assert_eq!(get_mcp_entry(&saved, "x").unwrap().as_ref(), Some(&entry));
            assert_eq!(
                saved["mcp_servers"]["x"]["tool_timeout_sec"].as_integer(),
                Some(90),
                "{saved}"
            );

            let mut copied = DocumentMut::new();
            copy_server(&before, &mut copied, "x");
            let copied: DocumentMut = copied.to_string().parse().unwrap();
            assert_eq!(copied["mcp_servers"]["x"]["command"].as_str(), Some("old"));
        }
    }
}
