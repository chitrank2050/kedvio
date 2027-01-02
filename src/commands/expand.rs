//! Expand command: retrieves and displays original tool outputs stored by optimization hooks.

use std::io::{self, Write};
use std::time::Duration;

use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::state::artifacts::{ArtifactStore, Limits};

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
    let mut shown = Vec::new();
    run_with_writer(paths, id, head, tail, meta, &mut shown)?;
    print(&shown)
}

/// Print matching lines and nearby context from a saved output.
pub(crate) fn find(paths: &KedvioPaths, id: &str, text: &str) -> Result<(), KedvioError> {
    const LIMIT: usize = 50;
    let pattern = regex::RegexBuilder::new(&regex::escape(text))
        .case_insensitive(true)
        .build()
        .map_err(|e| KedvioError::Other(format!("Could not search for text: {e}")))?;
    let content = ArtifactStore::new(&paths.artifacts).load_content(id)?;
    let matches = content
        .lines()
        .enumerate()
        .filter_map(|(i, line)| pattern.find(line).map(|m| (i, m.range())));
    let mut matches = matches.peekable();
    if matches.peek().is_none() {
        return print(format!("No lines contain \"{text}\".\n").as_bytes());
    }
    let mut shown = Vec::new();
    let mut count = 0;
    let mut end = 0;
    for (i, line) in content.lines().enumerate() {
        let next = matches.peek().map(|(n, _)| *n);
        if i >= end {
            let Some(n) = next else { break };
            if count == LIMIT {
                break;
            }
            if n > i + 2 {
                continue;
            }
            if end != 0 && i > end {
                writeln!(shown, "--")?;
            }
            end = n + 3;
        }
        if next == Some(i) {
            if count == LIMIT {
                break;
            }
            count += 1;
            end = i + 3;
            let range = matches.next().map(|(_, range)| range);
            writeln!(shown, "{}:{}", i + 1, clip(line, range))?;
        } else {
            writeln!(shown, "{}-{}", i + 1, clip(line, None))?;
        }
    }
    let more = matches.count();
    if more > 0 {
        writeln!(shown, "{more} more lines matched. Try narrower text.")?;
    }
    print(&shown)
}

fn clip(line: &str, hit: Option<std::ops::Range<usize>>) -> String {
    const WIDTH: usize = 500;
    let len = line.chars().count();
    if len <= WIDTH {
        return line.to_owned();
    }
    let start = hit.map_or(0, |range| {
        let before = line[..range.start].chars().count();
        let padding = WIDTH.saturating_sub(line[range].chars().count()) / 2;
        before.saturating_sub(padding).min(len - WIDTH)
    });
    let mut out = String::new();
    if start > 0 {
        out.push('…');
    }
    out.extend(line.chars().skip(start).take(WIDTH));
    if start + WIDTH < len {
        out.push('…');
    }
    out
}

fn print(shown: &[u8]) -> Result<(), KedvioError> {
    let text = String::from_utf8_lossy(shown);
    let mut stdout = io::stdout().lock();
    stdout.write_all(crate::core::terminal::for_stdout(&text).as_bytes())?;
    stdout.flush()?;
    Ok(())
}

/// Executes the `kedvio expand <id>` command, writing output to the specified writer.
///
/// # Errors
///
/// Returns [`KedvioError`] if the artifact is not found, ambiguous, or if writing fails.
pub fn run_with_writer<W: Write>(
    paths: &KedvioPaths,
    id: &str,
    head: Option<usize>,
    tail: Option<usize>,
    meta: bool,
    writer: &mut W,
) -> Result<(), KedvioError> {
    let store = ArtifactStore::new(&paths.artifacts);

    if meta {
        let metadata = store.load_metadata(id)?;
        writeln!(writer, "Saved output details")?;
        writeln!(writer, "  ID:          {}", metadata.id)?;
        writeln!(writer, "  Short ID:    {}", metadata.short_id())?;
        writeln!(writer, "  Bytes:       {}", metadata.byte_count)?;
        writeln!(writer, "  Lines:       {}", metadata.line_count)?;
        writeln!(writer, "  Created:     {}", metadata.created_at)?;
        if let Some(client) = &metadata.client {
            writeln!(writer, "  Client:      {client}")?;
        }
        if let Some(cmd) = &metadata.command {
            writeln!(writer, "  Command:     {cmd}")?;
        }
        writeln!(
            writer,
            "  Log Path:    {}",
            store.log_path(&metadata.id).display()
        )?;
        return Ok(());
    }

    let content = store.load_content(id)?;

    if head.is_none() && tail.is_none() {
        write!(writer, "{content}")?;
        writer.flush().map_err(KedvioError::Io)?;
        return Ok(());
    }

    let lines: Vec<&str> = content.lines().collect();
    let total_lines = lines.len();

    if let Some(n) = head {
        let count = n.min(total_lines);
        for line in lines.iter().take(count) {
            writeln!(writer, "{line}")?;
        }
        if count < total_lines && tail.is_none() {
            writeln!(
                writer,
                "... [{} lines remaining]",
                total_lines.saturating_sub(count)
            )?;
        }
    }

    if let Some(n) = tail {
        let count = n.min(total_lines);
        let start = total_lines.saturating_sub(count);
        if head.is_some() {
            writeln!(writer, "---")?;
        }
        for line in lines.iter().skip(start) {
            writeln!(writer, "{line}")?;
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
    let mut shown = Vec::new();
    list_artifacts_with_writer(paths, json, &mut shown)?;
    print(&shown)
}

/// Lists stored artifacts, writing output to the specified writer.
///
/// # Errors
///
/// Returns [`KedvioError`] if directory traversal, serialization, or writing fails.
pub fn list_artifacts_with_writer<W: Write>(
    paths: &KedvioPaths,
    json: bool,
    writer: &mut W,
) -> Result<(), KedvioError> {
    let store = ArtifactStore::new(&paths.artifacts);
    let artifacts = store.list()?;

    if json {
        let encoded = serde_json::to_string_pretty(&artifacts)
            .map_err(|e| KedvioError::Other(format!("failed to serialize artifacts: {e}")))?;
        writeln!(writer, "{encoded}")?;
        return Ok(());
    }

    writeln!(writer, "Saved outputs ({})", artifacts.len())?;
    writeln!(writer)?;
    if artifacts.is_empty() {
        writeln!(
            writer,
            "  No saved outputs found in {}",
            paths.artifacts.display()
        )?;
        return Ok(());
    }

    writeln!(
        writer,
        "  {:<12}  {:<8}  {:<6}  {:<10}  {:<20}  COMMAND",
        "SHORT ID", "LINES", "BYTES", "CLIENT", "DATE"
    )?;
    writeln!(writer, "  {}", "-".repeat(70))?;

    for item in artifacts {
        let client = item.client.as_deref().unwrap_or("-");
        let command = item.command.as_deref().unwrap_or("-");
        let date = item
            .created_at
            .split('T')
            .next()
            .unwrap_or(&item.created_at);
        writeln!(
            writer,
            "  {:<12}  {:<8}  {:<6}  {:<10}  {:<20}  {}",
            item.short_id(),
            item.line_count,
            item.byte_count,
            client,
            date,
            command
        )?;
    }

    Ok(())
}

/// Prunes stored artifacts based on maximum age and total directory size.
///
/// # Errors
///
/// Returns [`KedvioError`] if pruning operations fail.
pub fn prune_artifacts(
    paths: &KedvioPaths,
    days: Option<u64>,
    max_mb: Option<u64>,
) -> Result<(), KedvioError> {
    let limits = match (days, max_mb) {
        (Some(days), Some(max_mb)) => Limits { days, max_mb },
        _ => {
            let saved = ArtifactStore::new(&paths.artifacts).limits()?;
            Limits {
                days: days.unwrap_or(saved.days),
                max_mb: max_mb.unwrap_or(saved.max_mb),
            }
        }
    };
    prune_artifacts_with_writer(paths, limits.days, limits.max_mb, &mut io::stdout())
}

/// Shows the limits for saved outputs, or saves the ones given and shows the result.
///
/// # Errors
///
/// Returns [`KedvioError`] if a value is out of range, or the limits can't be read or written.
pub fn artifact_limits(
    paths: &KedvioPaths,
    days: Option<u64>,
    max_mb: Option<u64>,
) -> Result<(), KedvioError> {
    let store = ArtifactStore::new(&paths.artifacts);
    let limits = match (days, max_mb) {
        (None, None) => store.limits()?,
        (Some(days), Some(max_mb)) => Limits { days, max_mb },
        _ => {
            let saved = store.limits()?;
            Limits {
                days: days.unwrap_or(saved.days),
                max_mb: max_mb.unwrap_or(saved.max_mb),
            }
        }
    };
    let changed = days.is_some() || max_mb.is_some();
    if changed {
        paths.ensure_dirs()?;
        store.set_limits(limits)?;
    }
    println!(
        "Saved outputs are deleted after {}, or oldest first once they pass {} MB.",
        limits.days_label(),
        limits.max_mb
    );
    if changed {
        println!("This applies the next time an output is saved.");
    } else {
        println!("Change it with `kedvio artifacts limits --days <1-90> --max-mb <10-500>`.");
    }
    Ok(())
}

/// Prunes stored artifacts, writing completion summary to the specified writer.
///
/// # Errors
///
/// Returns [`KedvioError`] if pruning operations fail.
pub fn prune_artifacts_with_writer<W: Write>(
    paths: &KedvioPaths,
    days: u64,
    max_mb: u64,
    writer: &mut W,
) -> Result<(), KedvioError> {
    let store = ArtifactStore::new(&paths.artifacts);
    let max_age = Duration::from_secs(days.saturating_mul(86400));
    let max_bytes = max_mb.saturating_mul(1024 * 1024);

    let result = store.prune(Some(max_age), Some(max_bytes))?;
    let mb_reclaimed = (result.bytes_reclaimed as f64) / (1024.0 * 1024.0);

    writeln!(writer, "Saved output cleanup complete")?;
    writeln!(
        writer,
        "  Removed:   {} saved outputs",
        result.removed_count
    )?;
    writeln!(writer, "  Reclaimed: {:.2} MB", mb_reclaimed)?;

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
        prune_artifacts(&paths, Some(7), Some(50))?;

        Ok(())
    }
}
