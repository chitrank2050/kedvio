//! Tools command: lists available tools in the embedded catalog.

use serde::{Deserialize, Serialize};

use crate::catalog::load_catalog;
use crate::clients::{display_names, short_name};
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;

/// Serializable tool summary for JSON output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolReport {
    /// Stable tool identifier.
    pub id: String,
    /// Tool display name.
    pub name: String,
    /// Short description from the embedded catalogue.
    pub description: String,
    /// Version selected by the managed current link, if present.
    pub active_version: Option<String>,
    /// Pinned version.
    pub version: String,
    /// Tool runtime kind (e.g. `python`, `node`, `native`, `plugin`).
    pub kind: String,
    /// Installation strategy.
    pub install_strategy: String,
    /// Supported client identifiers.
    pub supported_clients: Vec<String>,
}

/// Executes the `kedvio tools` command.
///
/// # Errors
///
/// Returns [`KedvioError`] if the catalogue, tool version links, or JSON output cannot be read or produced.
pub fn run(paths: &KedvioPaths, json: bool) -> Result<(), KedvioError> {
    let catalog = load_catalog().map_err(|e| KedvioError::Other(e.to_string()))?;

    let mut reports: Vec<ToolReport> = catalog
        .tools
        .values()
        .map(|entry| {
            Ok(ToolReport {
                id: entry.id.clone(),
                name: entry.name.clone(),
                description: entry.description.clone(),
                active_version: if json {
                    super::rollback::current_version(paths, &entry.id)?
                } else {
                    None
                },
                version: entry.version.clone(),
                kind: entry.r#type.to_string(),
                install_strategy: entry.install_strategy.clone(),
                supported_clients: entry.supported_clients.clone(),
            })
        })
        .collect::<Result<_, KedvioError>>()?;

    reports.sort_by(|a, b| a.id.cmp(&b.id));

    if json {
        let json_output = serde_json::to_string_pretty(&reports)
            .map_err(|e| KedvioError::Other(format!("Failed to serialize tools report: {e}")))?;
        println!("{json_output}");
        return Ok(());
    }

    print!("{}", render(&reports));
    Ok(())
}

fn render(tools: &[ToolReport]) -> String {
    let width = tools.iter().map(|t| short_name(&t.name).len()).max();
    let width = width.unwrap_or(0);
    let mut text = String::from("Tools Kedvio can install\n\n");
    for tool in tools {
        // Every tool works with all three agents unless it says otherwise.
        let only = if tool.supported_clients.len() < 3 {
            format!(" {} only.", display_names(&tool.supported_clients))
        } else {
            String::new()
        };
        text.push_str(&format!(
            "  {:<width$}  {:<8} {}{only}\n",
            short_name(&tool.name),
            tool.version,
            tool.description
        ));
    }
    text.push_str("\nRun `kedvio setup` to choose tools, or `kedvio status` to see what's on.\n");
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_says_what_each_tool_does_and_names_limited_agents() {
        let tool = |name: &str, clients: &[&str]| ToolReport {
            id: name.to_lowercase(),
            name: name.into(),
            description: "Does one thing.".into(),
            active_version: None,
            version: "1.4.0".into(),
            kind: "native".into(),
            install_strategy: "binary".into(),
            supported_clients: clients.iter().map(ToString::to_string).collect(),
        };
        let text = render(&[
            tool(
                "RTK (Rust Token Killer)",
                &["claude_code", "codex", "opencode"],
            ),
            tool("Ponytail", &["claude_code", "codex"]),
        ]);
        assert!(
            text.contains("  RTK       1.4.0    Does one thing.\n"),
            "{text}"
        );
        assert!(
            text.contains("  Ponytail  1.4.0    Does one thing. Claude Code, Codex only.\n"),
            "{text}"
        );
    }
}
