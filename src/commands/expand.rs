//! Expand command: retrieves and displays original tool outputs stored by optimization hooks.

use std::io::{self, Write};
use std::time::Duration;

use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::state::artifacts::ArtifactStore;

/// Executes the `kedvio expand <id>` command.
///
/// Retrieves and prints the original content of a stored artifact identified by ID or short prefix.
///
/// # Errors
///
/// Returns [`KedvioError`] if the artifact is not found, ambiguous, or if read operations fail.
pub fn run(
    paths: &KedvioPaths,
    id: &str,
    head: Option<usize>,
    tail: Option<usize>,
    meta: bool,
) -> Result<(), KedvioError> {
    let store = ArtifactStore::new(&paths.artifacts);

    if meta {
        let metadata = store.load_metadata(id)?;
        println!("Artifact Metadata");
        println!("  ID:          {}", metadata.id);
        println!("  Short ID:    {}", metadata.short_id());
        println!("  Bytes:       {}", metadata.byte_count);
        println!("  Lines:       {}", metadata.line_count);
        println!("  Created:     {}", metadata.created_at);
        if let Some(client) = &metadata.client {
            println!("  Client:      {client}");
        }
        if let Some(cmd) = &metadata.command {
            println!("  Command:     {cmd}");
        }
        println!("  Log Path:    {}", store.log_path(&metadata.id).display());
        return Ok(());
    }

    let content = store.load_content(id)?;

    if head.is_none() && tail.is_none() {
        print!("{content}");
        io::stdout().flush().map_err(KedvioError::Io)?;
        return Ok(());
    }

    let lines: Vec<&str> = content.lines().collect();
    let total_lines = lines.len();

    if let Some(n) = head {
        let count = n.min(total_lines);
        for line in lines.iter().take(count) {
            println!("{line}");
        }
        if count < total_lines && tail.is_none() {
            println!(
                "... [{} lines remaining]",
                total_lines.saturating_sub(count)
            );
        }
    }

    if let Some(n) = tail {
        let count = n.min(total_lines);
        let start = total_lines.saturating_sub(count);
        if head.is_some() {
            println!("---");
        }
        for line in lines.iter().skip(start) {
            println!("{line}");
        }
    }

    Ok(())
}

/// Lists stored artifacts in tabular or JSON format.
///
/// # Errors
///
/// Returns [`KedvioError`] if directory traversal or serialization fails.
pub fn list_artifacts(paths: &KedvioPaths, json: bool) -> Result<(), KedvioError> {
    let store = ArtifactStore::new(&paths.artifacts);
    let artifacts = store.list()?;

    if json {
        let encoded = serde_json::to_string_pretty(&artifacts)
            .map_err(|e| KedvioError::Other(format!("failed to serialize artifacts: {e}")))?;
        println!("{encoded}");
        return Ok(());
    }

    println!("Stored Artifacts ({})", artifacts.len());
    println!();
    if artifacts.is_empty() {
        println!(
            "  No stored artifacts found in {}",
            paths.artifacts.display()
        );
        return Ok(());
    }

    println!(
        "  {:<12}  {:<8}  {:<6}  {:<10}  {:<20}  COMMAND",
        "SHORT ID", "LINES", "BYTES", "CLIENT", "DATE"
    );
    println!("  {}", "-".repeat(70));

    for item in artifacts {
        let client = item.client.as_deref().unwrap_or("-");
        let command = item.command.as_deref().unwrap_or("-");
        let date = item
            .created_at
            .split('T')
            .next()
            .unwrap_or(&item.created_at);
        println!(
            "  {:<12}  {:<8}  {:<6}  {:<10}  {:<20}  {}",
            item.short_id(),
            item.line_count,
            item.byte_count,
            client,
            date,
            command
        );
    }

    Ok(())
}

/// Prunes stored artifacts based on maximum age and total directory size.
///
/// # Errors
///
/// Returns [`KedvioError`] if pruning operations fail.
pub fn prune_artifacts(paths: &KedvioPaths, days: u64, max_mb: u64) -> Result<(), KedvioError> {
    let store = ArtifactStore::new(&paths.artifacts);
    let max_age = Duration::from_secs(days.saturating_mul(86400));
    let max_bytes = max_mb.saturating_mul(1024 * 1024);

    let result = store.prune(Some(max_age), Some(max_bytes))?;
    let mb_reclaimed = (result.bytes_reclaimed as f64) / (1024.0 * 1024.0);

    println!("Artifact Pruning Complete");
    println!("  Removed:   {} artifacts", result.removed_count);
    println!("  Reclaimed: {:.2} MB", mb_reclaimed);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_expand_command_run_and_meta() -> Result<(), Box<dyn std::error::Error>> {
        let temp = TempDir::new()?;
        let paths = KedvioPaths::from_root(temp.path().join("kedvio"));
        let store = ArtifactStore::new(&paths.artifacts);

        let content = "line 1\nline 2\nline 3\nline 4\nline 5\n";
        let meta = store.store(content, Some("claude"), Some("test"))?;

        // Test full retrieval
        run(&paths, &meta.id, None, None, false)?;

        // Test metadata output
        run(&paths, meta.short_id(), None, None, true)?;

        // Test head/tail slicing
        run(&paths, meta.short_id(), Some(2), None, false)?;
        run(&paths, meta.short_id(), None, Some(2), false)?;

        // Test list command
        list_artifacts(&paths, false)?;
        list_artifacts(&paths, true)?;

        // Test prune command
        prune_artifacts(&paths, 7, 50)?;

        Ok(())
    }
}
