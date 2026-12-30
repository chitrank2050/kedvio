//! Explicit scoped-server onboarding; generic connectivity never implies editor approval.
pub(crate) mod probe;
use super::McpClientAdapters;
use crate::{
    catalog::schema::McpEntry,
    clients::{ClientAdapter, normalize_client_id},
    core::{error::KedvioError, paths::KedvioPaths},
};
use std::{collections::BTreeMap, path::PathBuf};
const ID: &str = "kedvio";
fn adapter<'a>(
    adapters: &'a McpClientAdapters,
    client: &str,
) -> Result<&'a crate::clients::editors::EditorAdapter, KedvioError> {
    Ok(match normalize_client_id(client).as_str() {
        "cursor" => &adapters.cursor,
        "windsurf" => &adapters.windsurf,
        "devin" => &adapters.devin,
        "antigravity" => &adapters.antigravity,
        "vscode" | "vs_code" => &adapters.vscode,
        "claude_desktop" => &adapters.desktop,
        "claude" => &adapters.scoped_claude,
        "codex" => &adapters.scoped_codex,
        "opencode" => &adapters.scoped_opencode,
        _ => return Err(failed("Unknown scoped MCP client")),
    })
}
fn failed(message: &str) -> KedvioError {
    KedvioError::Other(message.into())
}
fn verify(adapter: &crate::clients::editors::EditorAdapter) -> Result<McpEntry, KedvioError> {
    adapter.verified_entry(ID).map_err(|_| {
        failed("Kedvio entry is missing, external or customized; preserved without execution")
    })
}

pub(super) fn connect(
    paths: &KedvioPaths,
    adapters: &McpClientAdapters,
    client: &str,
    roots: &[PathBuf],
) -> Result<(), KedvioError> {
    let adapter = adapter(adapters, client)?;
    if roots.is_empty() || roots.len() > 8 {
        return Err(failed("Provide one to eight explicit workspace roots"));
    }
    if adapter.read_mcp_entry(ID)?.is_some() {
        verify(adapter)?;
    }
    let mut args = vec!["serve".into(), "--mcp".into()];
    for root in roots {
        let root = if root.is_absolute() {
            root.clone()
        } else {
            std::env::current_dir()?.join(root)
        };
        args.push("--root".into());
        args.push(
            root.to_str()
                .ok_or_else(|| failed("Workspace root must be UTF-8"))?
                .into(),
        );
    }
    let executable = std::env::current_exe()?;
    let state = std::fs::canonicalize(&paths.root)?;
    let entry = McpEntry {
        command: executable
            .to_str()
            .ok_or_else(|| failed("Executable path must be UTF-8"))?
            .into(),
        args,
        base_args: vec![],
        env: BTreeMap::from([(
            "KEDVIO_ROOT".into(),
            state
                .to_str()
                .ok_or_else(|| failed("State path must be UTF-8"))?
                .into(),
        )]),
        env_var: None,
    };
    probe::check(&entry)?; // Reject unavailable executables or unsafe roots before any client write.
    adapter.write_mcp_entry(ID, &entry)?;
    if verify(adapter)? != entry {
        return Err(failed(
            "Scoped server configuration was not applied; existing entry preserved",
        ));
    }
    println!(
        "{}: scoped Kedvio server configured and local handshake verified. Reload the client and review its permissions; client tool invocation is not yet verified.",
        adapter.name()
    );
    Ok(())
}
pub(super) fn disconnect(adapters: &McpClientAdapters, client: &str) -> Result<(), KedvioError> {
    let adapter = adapter(adapters, client)?;
    if adapter.read_mcp_entry(ID)?.is_some() {
        verify(adapter)?;
    }
    adapter.remove_mcp_entry(ID)?;
    if adapter.read_mcp_entry(ID)?.is_some() {
        return Err(failed("Customized Kedvio entry preserved"));
    }
    println!(
        "{}: managed Kedvio entry removed; reload the client to stop its attached session.",
        adapter.name()
    );
    Ok(())
}

/// Removes every scoped entry this Kedvio wrote, before its records are deleted. Entries the user
/// changed stay and are named. Returns the clients that could not be cleaned, with the reason.
pub(crate) fn disconnect_owned(paths: &KedvioPaths) -> Vec<(&'static str, KedvioError)> {
    let adapters = match McpClientAdapters::new(paths) {
        Ok(adapters) => adapters,
        Err(error) => return vec![("Kedvio", error)],
    };
    let mut errors = Vec::new();
    for client in CLIENTS {
        let Ok(adapter) = adapter(&adapters, client) else {
            continue;
        };
        if !adapter.owns(ID) {
            continue;
        }
        let result = if let Some(reason) = adapter.unreadable() {
            Err(failed(&format!("its MCP configuration {reason}")))
        } else if matches!(adapter.read_mcp_entry(ID), Ok(None)) {
            // Already gone from the client; only the record is left.
            Ok(())
        } else if adapter.verify_mcp_entry(ID).is_ok() {
            adapter.remove_mcp_entry(ID)
        } else {
            let why = match adapter.damaged_record(ID) {
                Some(record) => {
                    format!("can't be checked, because {} is damaged", record.display())
                }
                None => "was changed after Kedvio added it".into(),
            };
            for path in adapter.managed_files() {
                println!(
                    "{}: the \"{ID}\" MCP server {why}, so it was kept in {}. Remove it there if you don't need it.",
                    adapter.name(),
                    path.display()
                );
            }
            Ok(())
        };
        if let Err(error) = result {
            errors.push((client, error));
        }
    }
    errors
}

pub(super) fn check(adapters: &McpClientAdapters, client: &str) -> Result<(), KedvioError> {
    let adapter = adapter(adapters, client)?;
    probe::check(&verify(adapter)?)?;
    println!(
        "{}: configured Kedvio command passed local initialize/tools-list/EOF checks (2025-11-25). This does not verify editor reload, trust or tool invocation.",
        adapter.name()
    );
    Ok(())
}

/// Scoped Kedvio entries this Kedvio wrote whose client configuration can no longer be read,
/// or whose entry was removed or changed. Never repairable: the user's file is preserved.
pub(crate) fn drift(adapters: &McpClientAdapters) -> Vec<crate::health::drift::DriftIssue> {
    use crate::health::drift::{DriftIssue, DriftKind};
    let mut issues = Vec::new();
    for client in CLIENTS {
        let Ok(adapter) = adapter(adapters, client) else {
            continue;
        };
        if !adapter.owns(ID) {
            continue;
        }
        let description = if let Some(reason) = adapter.unreadable() {
            format!(
                "{} MCP configuration {reason}; the scoped Kedvio server can't be checked",
                adapter.name()
            )
        } else {
            match adapter.read_mcp_entry(ID) {
                Ok(Some(_)) if adapter.verify_mcp_entry(ID).is_ok() => continue,
                Ok(None) => format!(
                    "{} scoped Kedvio entry is missing; reconnect with `kedvio mcp connect --client {}`",
                    adapter.name(),
                    adapter.id()
                ),
                // Readable file, but the entry or Kedvio's record of it no longer matches.
                _ => match adapter.damaged_record(ID) {
                    Some(record) => format!(
                        "{} scoped Kedvio entry can't be checked, because {} is damaged",
                        adapter.name(),
                        record.display()
                    ),
                    None => format!(
                        "{} scoped Kedvio entry was changed outside Kedvio; check it with `kedvio mcp check --client {}`",
                        adapter.name(),
                        adapter.id()
                    ),
                },
            }
        };
        issues.push(DriftIssue::new(
            ID,
            format!("{}_mcp", adapter.id()),
            DriftKind::ConfigDrift,
            description,
            false,
        ));
    }
    issues
}
const CLIENTS: [&str; 9] = [
    "cursor",
    "windsurf",
    "devin",
    "antigravity",
    "vscode",
    "claude_desktop",
    "claude",
    "codex",
    "opencode",
];
pub(super) fn status(adapters: &McpClientAdapters) -> Vec<super::McpStatusItem> {
    let mut items = Vec::new();
    for client in CLIENTS {
        let Ok(adapter) = adapter(adapters, client) else {
            continue;
        };
        let status = match adapter.read_mcp_entry(ID) {
            Ok(None) => continue,
            Ok(Some(_)) if adapter.verify_mcp_entry(ID).is_ok() => "configured",
            Ok(Some(_)) => "external_or_customized",
            Err(_) => "invalid_config",
        };
        items.push(super::McpStatusItem {
            client: adapter.id().into(),
            client_name: adapter.name().into(),
            tool: ID.into(),
            tool_name: "Scoped Kedvio (client acceptance separate)".into(),
            status: status.into(),
        });
    }
    items
}

#[cfg(test)]
mod drift_tests {
    use super::{McpClientAdapters, drift};
    use crate::core::paths::KedvioPaths;

    #[test]
    fn only_owned_scoped_entries_are_reported() -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempfile::tempdir()?;
        let paths = KedvioPaths::from_root(temp.path().join("state"));
        paths.ensure_dirs()?;
        let home = temp.path().join("home");
        let config = home.join(if cfg!(target_os = "macos") {
            "Library/Application Support/Code/User/mcp.json"
        } else {
            ".config/Code/User/mcp.json"
        });
        std::fs::create_dir_all(config.parent().ok_or("parent")?)?;
        let adapters = McpClientAdapters::with_home(home, &paths);

        // A broken file Kedvio never wrote to is not Kedvio's to report.
        std::fs::write(&config, "{")?;
        assert!(drift(&adapters).is_empty());

        // Once Kedvio owns an entry there, an unreadable file is reported, never repaired.
        std::fs::write(
            paths.receipts.join("vscode_editor_kedvio.json"),
            r#"{"entry":{"value":{"command":"/bin/kedvio","args":["serve","--mcp"]}}}"#,
        )?;
        let issues = drift(&adapters);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].component, "vscode_mcp");
        assert!(!issues[0].repairable);
        assert!(issues[0].description.contains("cannot be read"));

        // A readable file whose entry was customized is a change, not an unreadable file.
        std::fs::write(
            &config,
            r#"{"servers":{"kedvio":{"type":"http","url":"http://x"}}}"#,
        )?;
        let issues = drift(&adapters);
        assert_eq!(issues.len(), 1);
        assert!(issues[0].description.contains("changed outside Kedvio"));

        // An empty file has no entry: the owned entry is reported missing.
        std::fs::write(&config, "")?;
        let issues = drift(&adapters);
        assert_eq!(issues.len(), 1);
        assert!(issues[0].description.contains("missing"));
        Ok(())
    }
}
