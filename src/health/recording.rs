//! Checks that recording still works after a client update.
//!
//! No check reads conversation content: one looks at how records from each client version
//! fared when transcripts were read, one compares file modification times of a client's
//! session folder with the newest event its hook recorded, and one asks Codex whether it runs
//! Kedvio's tool-call hook.

use crate::clients::ClientAdapter;
use crate::core::paths::KedvioPaths;
use crate::health::drift::{DriftIssue, DriftKind};
use crate::metrics::MetricsLedger;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// A client counts as in use when its session folder changed within this window.
const RECENT_USE: Duration = Duration::from_secs(3 * 24 * 60 * 60);
/// A hook counts as quiet when it recorded nothing within this window.
const QUIET: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Advisory issues about recording: transcript format changes, a quiet hook, and a Codex
/// tool-call hook that Codex won't run.
pub fn check(paths: &KedvioPaths, adapters: &[&dyn ClientAdapter]) -> Vec<DriftIssue> {
    let mut issues = transcript_formats(paths);
    issues.extend(quiet_rtk_hook(paths, adapters, SystemTime::now()));
    issues.extend(crate::health::codex_hooks::check(adapters));
    issues
}

#[cfg(unix)]
fn transcript_formats(paths: &KedvioPaths) -> Vec<DriftIssue> {
    use crate::metrics::transcripts::{self, Client, FormatChange};
    [
        ("claude", Client::Claude, "Claude Code"),
        ("codex", Client::Codex, "Codex"),
    ]
    .into_iter()
    .flat_map(|(id, client, name)| {
        let report = transcripts::status_read_only_for(paths, client)
            .ok()
            .filter(|report| report.enabled);
        let changes = report
            .map(|report| transcripts::format_changes(&report.versions))
            .unwrap_or_default();
        changes.into_iter().map(move |change| {
            let (version, description) = match change {
                FormatChange::Unreadable {
                    version,
                    rejected,
                    seen,
                } => {
                    let text = format!(
                        "{name} {version}: {rejected} of {seen} transcript records couldn't be read, so its transcript format may have changed. Usage in those records isn't counted"
                    );
                    (version, text)
                }
                FormatChange::NoCacheCounts { version, accepted } => {
                    let text = format!(
                        "{name} {version}: none of its {accepted} transcript records carry cache token counts, though another version's do. Its cache figures may be missing"
                    );
                    (version, text)
                }
            };
            DriftIssue::new(
                "transcripts",
                format!("{id}_transcripts_{version}"),
                DriftKind::Unverified,
                description,
                false,
            )
        })
    })
    .collect()
}

#[cfg(not(unix))]
fn transcript_formats(_paths: &KedvioPaths) -> Vec<DriftIssue> {
    Vec::new()
}

/// RTK's Claude Code hook records on most sessions that run shell commands, so long silence
/// while Claude Code is in use is worth a look. It is advisory: a quiet week can be genuine.
fn quiet_rtk_hook(
    paths: &KedvioPaths,
    adapters: &[&dyn ClientAdapter],
    now: SystemTime,
) -> Option<DriftIssue> {
    if !paths.metrics.with_extension("enabled").is_file() {
        return None;
    }
    let settings = claude_settings(adapters)?;
    let hook = crate::config::hooks::HookFile {
        client: "claude",
        path: settings.clone(),
        receipt: paths.receipts.join("claude_code_hook_rtk.json"),
        backup: PathBuf::new(),
        events: &[],
    };
    if !crate::config::hooks::registered(&hook) {
        return None;
    }
    let used = newest_modification(&settings.parent()?.join("projects"))?;
    if now.duration_since(used).unwrap_or_default() > RECENT_USE {
        return None;
    }
    let ledger = MetricsLedger::load_snapshot(&paths.metrics).ok()?;
    let last = ledger
        .events
        .iter()
        .filter(|e| e.source == "rtk" && e.client == "claude")
        .filter_map(|e| {
            time::OffsetDateTime::parse(
                &e.timestamp,
                &time::format_description::well_known::Rfc3339,
            )
            .ok()
        })
        .max();
    let quiet_since = time::OffsetDateTime::from(now) - QUIET;
    if last.is_some_and(|last| last >= quiet_since) {
        return None;
    }
    let since = last.map_or_else(|| "never".to_string(), |t| format!("since {}", t.date()));
    Some(DriftIssue::new(
        "rtk",
        "claude_hook_recording",
        DriftKind::Unverified,
        format!(
            "RTK's Claude Code hook has recorded nothing {since} although Claude Code was used in the last 3 days. Possible causes: no commands RTK rewrites ran, `jq` or `rtk` is not on the hook's PATH, or a Claude Code update changed what it sends to hooks"
        ),
        false,
    ))
}

fn claude_settings(adapters: &[&dyn ClientAdapter]) -> Option<PathBuf> {
    adapters
        .iter()
        .find(|adapter| adapter.id() == "claude")?
        .managed_files()
        .into_iter()
        .find(|path| path.file_name().is_some_and(|name| name == "settings.json"))
}

/// Newest modification time among the folder and its direct children, without reading files.
fn newest_modification(folder: &Path) -> Option<SystemTime> {
    let own = std::fs::metadata(folder).and_then(|m| m.modified()).ok();
    std::fs::read_dir(folder)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|entry| entry.metadata().and_then(|m| m.modified()).ok())
        .chain(own)
        .max()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::clients::{ClaudeCodeAdapter, HookSpec};
    use crate::metrics::MetricEvent;

    fn rtk_spec() -> HookSpec {
        HookSpec {
            id: "rtk".into(),
            name: "RTK".into(),
            version: "1".into(),
            client: "claude".into(),
            matcher: "Bash".into(),
            event: "PreToolUse".into(),
            command: "rtk-hook".into(),
            timeout: None,
        }
    }

    fn event(timestamp: &str) -> MetricEvent {
        MetricEvent {
            timestamp: timestamp.into(),
            client: "claude".into(),
            source: "rtk".into(),
            tool: Some("rtk".into()),
            command_category: Some("git".into()),
            input_bytes: 1,
            output_bytes: 1,
            measured_input_tokens: None,
            measured_output_tokens: None,
            failed_open: false,
            duration_ms: None,
            tool_failed: None,
        }
    }

    #[test]
    fn warns_only_when_the_hook_is_quiet_while_claude_is_used() {
        let temp = tempfile::tempdir().unwrap();
        let paths = KedvioPaths::from_root(temp.path().join("kedvio"));
        paths.ensure_dirs().unwrap();
        let home = temp.path().join("home");
        std::fs::create_dir_all(home.join(".claude/projects")).unwrap();
        let adapter = ClaudeCodeAdapter::new(home.clone(), paths.receipts.clone());
        let adapters: [&dyn ClientAdapter; 1] = [&adapter];
        let now = SystemTime::now();

        // No hook installed: nothing to say.
        MetricsLedger::set_recording_enabled(&paths.metrics, &paths.metrics_lock, true).unwrap();
        assert!(quiet_rtk_hook(&paths, &adapters, now).is_none());

        adapter.install_hook(&rtk_spec()).unwrap();
        let issue = quiet_rtk_hook(&paths, &adapters, now).expect("quiet hook");
        assert_eq!(issue.kind, DriftKind::Unverified);
        assert!(issue.description.contains("recorded nothing never"));

        // A recent event clears it.
        let recent = time::OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap();
        MetricsLedger::record(&paths.metrics, &paths.metrics_lock, event(&recent)).unwrap();
        assert!(quiet_rtk_hook(&paths, &adapters, now).is_none());

        // Claude Code unused for a long time: no warning even with old events.
        let later = now + Duration::from_secs(30 * 24 * 60 * 60);
        assert!(quiet_rtk_hook(&paths, &adapters, later).is_none());
    }
}
