//! Detection of installed AI coding clients.

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use super::{Capability, DetectedClient};
use crate::core::bounded_output::output_within;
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

/// Detect all installed CLI clients by scanning common locations. The Claude Desktop app is
/// left out: it is set up only when named in `kedvio mcp connect`.
pub fn detect_all_clients() -> Result<Vec<DetectedClient>, KedvioError> {
    let mut clients = Vec::new();

    if let Some(c) = detect_claude_code() {
        clients.push(c);
    }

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
    let version = cli_version("claude");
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
    let version = cli_version("codex");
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
    let version = cli_version("opencode");
    Some(DetectedClient {
        id: "opencode",
        name: "OpenCode CLI",
        version,
        capabilities: vec![Capability::Mcp, Capability::Instructions],
    })
}

/// Looks up `program` on PATH and extracts its version, or returns "unknown" when it is missing,
/// fails or doesn't answer in time.
fn cli_version(program: &str) -> String {
    /// A first start can be slow while macOS checks the program.
    const LIMIT: Duration = Duration::from_secs(5);
    output_within(Command::new(program).arg("--version"), LIMIT, 64 * 1024).map_or_else(
        || "unknown".to_string(),
        |output| parse_version(&String::from_utf8_lossy(&output)),
    )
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
