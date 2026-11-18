//! Detection of installed AI coding clients.

use std::path::PathBuf;

use super::{Capability, DetectedClient};
use crate::core::error::KedvioError;

/// Describes configurable CLI clients without executing their commands.
/// Version discovery is deferred until setup has explicit apply confirmation.
pub(crate) fn unprobed_cli_clients() -> Vec<DetectedClient> {
    [
        (
            "claude",
            "Claude Code CLI",
            vec![Capability::Mcp, Capability::Plugin, Capability::Hook],
        ),
        (
            "codex",
            "Codex CLI",
            vec![
                Capability::Mcp,
                Capability::Plugin,
                Capability::Instructions,
            ],
        ),
        (
            "opencode",
            "OpenCode CLI",
            vec![Capability::Mcp, Capability::Instructions],
        ),
    ]
    .into_iter()
    .map(|(id, name, capabilities)| DetectedClient {
        id,
        name,
        version: "not_probed".into(),
        capabilities,
    })
    .collect()
}

/// Detect all installed clients by scanning common locations.
pub fn detect_all_clients() -> Result<Vec<DetectedClient>, KedvioError> {
    let mut clients = Vec::new();

    if let Some(c) = detect_claude_code() {
        clients.push(c);
    }

    // @TODO: Claude Desktop app adapter is excluded to target CLI clients only.
    // if let Some(c) = detect_claude_desktop() {
    //     clients.push(c);
    // }

    if let Some(c) = detect_codex() {
        clients.push(c);
    }

    if let Some(c) = detect_opencode() {
        clients.push(c);
    }

    Ok(clients)
}

/// Detect Claude Code CLI (`claude` CLI + `~/.claude.json`).
pub fn detect_claude_code() -> Option<DetectedClient> {
    let version = which_claude_version();
    Some(DetectedClient {
        id: "claude",
        name: "Claude Code CLI",
        version,
        capabilities: vec![Capability::Mcp, Capability::Plugin, Capability::Hook],
    })
}

/// Detect Claude Desktop (`claude_desktop_config.json`).
pub fn detect_claude_desktop() -> Option<DetectedClient> {
    let config = home_dir().ok()?;
    let path = config.join("Library/Application Support/Claude/claude_desktop_config.json");
    if !path.exists() {
        return None;
    }
    Some(DetectedClient {
        id: "claude_desktop",
        name: "Claude Desktop",
        version: "unknown".to_string(),
        capabilities: vec![Capability::Mcp],
    })
}

/// Detect Codex CLI (`codex` + `~/.codex/config.toml`).
pub fn detect_codex() -> Option<DetectedClient> {
    let version = which_codex_version();
    Some(DetectedClient {
        id: "codex",
        name: "Codex CLI",
        version,
        capabilities: vec![
            Capability::Mcp,
            Capability::Plugin,
            Capability::Instructions,
        ],
    })
}

/// Detect OpenCode CLI (`opencode` CLI + `~/.config/opencode/opencode.json`).
pub fn detect_opencode() -> Option<DetectedClient> {
    let version = which_opencode_version();
    Some(DetectedClient {
        id: "opencode",
        name: "OpenCode CLI",
        version,
        capabilities: vec![Capability::Mcp, Capability::Instructions],
    })
}

/// Look up the `claude` CLI on PATH and extract its version.
fn which_claude_version() -> String {
    match std::process::Command::new("claude")
        .arg("--version")
        .output()
    {
        Ok(output) if output.status.success() => {
            parse_version(&String::from_utf8_lossy(&output.stdout))
        }
        _ => "unknown".to_string(),
    }
}

/// Look up the `codex` CLI on PATH and extract its version.
fn which_codex_version() -> String {
    match std::process::Command::new("codex")
        .arg("--version")
        .output()
    {
        Ok(output) if output.status.success() => {
            parse_version(&String::from_utf8_lossy(&output.stdout))
        }
        _ => "unknown".to_string(),
    }
}

/// Look up the `opencode` CLI on PATH and extract its version.
fn which_opencode_version() -> String {
    match std::process::Command::new("opencode")
        .arg("--version")
        .output()
    {
        Ok(output) if output.status.success() => {
            parse_version(&String::from_utf8_lossy(&output.stdout))
        }
        _ => "unknown".to_string(),
    }
}

/// Extract the first semver-like token from a version output string.
fn parse_version(output: &str) -> String {
    let trimmed = output.trim();
    for token in trimmed.split_whitespace() {
        let cleaned = token.trim_matches(|c: char| !c.is_ascii_digit() && c != '.');
        if !cleaned.is_empty()
            && cleaned.chars().next().is_some_and(|c| c.is_ascii_digit())
            && cleaned.contains('.')
        {
            return cleaned.to_string();
        }
    }
    trimmed
        .split_whitespace()
        .last()
        .unwrap_or("unknown")
        .to_string()
}

/// Resolve the user's home directory.
fn home_dir() -> Result<PathBuf, KedvioError> {
    std::env::var("HOME")
        .map(PathBuf::from)
        .map_err(|_| KedvioError::Other("HOME environment variable is not set".to_string()))
}
