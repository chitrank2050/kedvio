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
pub(super) fn check(adapters: &McpClientAdapters, client: &str) -> Result<(), KedvioError> {
    let adapter = adapter(adapters, client)?;
    probe::check(&verify(adapter)?)?;
    println!(
        "{}: configured Kedvio command passed local initialize/tools-list/EOF checks (2025-11-25). This does not verify editor reload, trust or tool invocation.",
        adapter.name()
    );
    Ok(())
}

pub(super) fn status(adapters: &McpClientAdapters) -> Vec<super::McpStatusItem> {
    let mut items = Vec::new();
    for client in [
        "cursor",
        "windsurf",
        "devin",
        "antigravity",
        "vscode",
        "claude_desktop",
        "claude",
        "codex",
        "opencode",
    ] {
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
