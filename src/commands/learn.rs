//! Adaptive failure learning command (`kedvio learn`).
//!
//! Analyzes recent git commit history, compiler outputs, and transient tool artifacts
//! to detect recurring failure signatures and synthesize actionable, high-impact rules
//! into `AGENTS.md` and `CLAUDE.md`.

mod project;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::clients::instructions::{
    insert_or_update_managed_instructions, read_all_managed_instructions,
};
use crate::config::atomic_write;
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use project::ProjectCommand;
pub use project::ProjectCommands;

/// Synthesized guideline generated from failure pattern analysis.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LearnedRule {
    /// Unique identifier for deduplication.
    pub id: String,
    /// Reason explaining which failure pattern was detected.
    pub reason: String,
    /// Actionable markdown guideline text to insert into instructions.
    pub rule_text: String,
}

/// Text around the commands in each generated rule that names them.
const COMMAND_RULES: [(&str, &str, &str); 4] = [
    (
        "quality_gates",
        "- **Quality Gates**: Always run ",
        " before committing to prevent lint fixup cycles.",
    ),
    (
        "pre_commit_tests",
        "- **Verification**: Execute targeted tests",
        " to verify changes locally before committing.",
    ),
    (
        "fast_diagnostics",
        "- **Fast Diagnostics**: Run fast compiler checks",
        " frequently during implementation to catch errors early.",
    ),
    (
        "rust_type_safety",
        "- **Compiler Feedback**: Check types and borrowing",
        " before running full builds or test suites.",
    ),
];

/// Builds the text of a rule in [`COMMAND_RULES`] around its commands.
fn command_rule(id: &str, commands: &str) -> LearnedRule {
    let (start, end) = COMMAND_RULES
        .iter()
        .find(|rule| rule.0 == id)
        .map_or(("", ""), |rule| (rule.1, rule.2));
    LearnedRule {
        id: id.to_string(),
        reason: String::new(),
        rule_text: format!("{start}{commands}{end}"),
    }
}

/// Whether `line` is an earlier version of `rule` that Kedvio wrote with other commands.
fn is_earlier_version(line: &str, rule: &LearnedRule) -> bool {
    COMMAND_RULES.iter().any(|(id, start, end)| {
        *id == rule.id && line.trim().starts_with(start) && line.trim().ends_with(end)
    })
}

/// Joins commands as inline code, such as "`a`, `b` and `c`".
fn code_list(commands: &[ProjectCommand]) -> String {
    let mut text = String::new();
    for (index, command) in commands.iter().enumerate() {
        if index > 0 {
            text.push_str(if index + 1 == commands.len() {
                " and "
            } else {
                ", "
            });
        }
        text.push_str(&format!("`{}`", command.text));
    }
    text
}

/// Formats commands as a parenthesised aside, or nothing when none is known.
fn aside(commands: &[ProjectCommand]) -> String {
    if commands.is_empty() {
        String::new()
    } else {
        format!(" ({})", code_list(commands))
    }
}

/// Analyzes git commit messages to identify recurring failure and fixup patterns.
///
/// Rules name the quality commands in `commands`, or no command where none is known.
#[must_use]
pub fn analyze_commit_messages(messages: &[&str], commands: &ProjectCommands) -> Vec<LearnedRule> {
    let mut rules = Vec::new();

    let mut lint_fixups = 0;
    let mut test_fixups = 0;
    let mut revert_count = 0;
    let mut build_fixups = 0;

    for msg in messages {
        let lower = msg.to_lowercase();
        if lower.contains("clippy")
            || lower.contains("rustfmt")
            || (lower.contains("fix")
                && (lower.contains("lint")
                    || lower.contains("fmt")
                    || lower.contains("formatting")))
        {
            lint_fixups += 1;
        }
        if (lower.contains("test") && lower.contains("fix"))
            || lower.contains("broken test")
            || lower.contains("failing test")
        {
            test_fixups += 1;
        }
        if lower.starts_with("revert ") || lower.contains("rollback") || lower.contains("revert:") {
            revert_count += 1;
        }
        if (lower.contains("build") && lower.contains("fix"))
            || (lower.contains("compile") && lower.contains("fix"))
            || (lower.contains("syntax") && lower.contains("fix"))
        {
            build_fixups += 1;
        }
    }

    if lint_fixups > 0 {
        let linters = if commands.lint.is_empty() {
            "the project's linter and formatter".to_string()
        } else {
            code_list(&commands.lint)
        };
        rules.push(LearnedRule {
            reason: format!(
                "Detected {lint_fixups} commit(s) fixing formatting or lint issues in recent history."
            ),
            ..command_rule("quality_gates", &linters)
        });
    }

    if test_fixups > 0 {
        rules.push(LearnedRule {
            reason: format!(
                "Detected {test_fixups} commit(s) addressing test regressions in recent history."
            ),
            ..command_rule("pre_commit_tests", &aside(&commands.test))
        });
    }

    if build_fixups > 0 {
        rules.push(LearnedRule {
            reason: format!(
                "Detected {build_fixups} commit(s) resolving build or compiler errors."
            ),
            ..command_rule("fast_diagnostics", &aside(&commands.check))
        });
    }

    if revert_count > 0 {
        rules.push(LearnedRule {
            id: "incremental_changes".to_string(),
            reason: format!("Detected {revert_count} revert/rollback commit(s)."),
            rule_text: "- **Small Steps**: Make small, incremental changes and check each one before starting the next."
                .to_string(),
        });
    }

    rules
}

/// Analyzes tool and error log text to identify recurring runtime and tool failure patterns.
///
/// Logs can come from another project, so Rust errors name `cargo` only in a Cargo project.
#[must_use]
pub fn analyze_log_content(content: &str, commands: &ProjectCommands) -> Vec<LearnedRule> {
    let mut rules = Vec::new();

    // Check for Rust compiler errors
    if content.contains("E0308")
        || content.contains("mismatched types")
        || content.contains("E0382")
        || content.contains("borrow of moved value")
    {
        rules.push(LearnedRule {
            reason: "Detected recurring Rust type or borrow checker errors in recent logs."
                .to_string(),
            ..command_rule(
                "rust_type_safety",
                if commands.cargo {
                    " with `cargo check`"
                } else {
                    ""
                },
            )
        });
    }

    // Check for Python missing modules
    if content.contains("ModuleNotFoundError:") || content.contains("ImportError:") {
        rules.push(LearnedRule {
            id: "python_venv_deps".to_string(),
            reason: "Detected missing Python module imports in recent logs.".to_string(),
            rule_text: "- **Python Environment**: Verify the active virtualenv and ensure required dependencies are installed before executing scripts."
                .to_string(),
        });
    }

    // Check for Node missing modules
    if content.contains("Cannot find module") || content.contains("MODULE_NOT_FOUND") {
        rules.push(LearnedRule {
            id: "node_deps".to_string(),
            reason: "Detected missing Node/JavaScript module imports in recent logs.".to_string(),
            rule_text: "- **Node Dependencies**: Ensure `npm install` or `pnpm install` has run when dependencies or manifests change."
                .to_string(),
        });
    }

    // Check for oversized output or excessive lines
    if content.contains("exceeded size limit")
        || content.contains("Output too large")
        || content.lines().count() > 300
    {
        rules.push(LearnedRule {
            id: "surgical_reads".to_string(),
            reason: "Detected oversized command or file outputs in recent logs.".to_string(),
            rule_text: "- **Large Files**: In files over 150 lines, read only the part you need, with an offset and a limit."
                .to_string(),
        });
    }

    rules
}

/// Fetches recent git commit subjects, failing open if git is unavailable.
///
/// The repository may be someone else's, `.git/config` included. Signature checks and lazy
/// fetches run programs that file can name, so both stay off.
fn fetch_git_commits(limit: usize) -> Vec<String> {
    let mut command = Command::new("git");
    command
        .args([
            "-c",
            "log.showSignature=false",
            "-c",
            "core.fsmonitor=false",
        ])
        .args(["log", "-n", &limit.to_string(), "--format=%s"])
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_TERMINAL_PROMPT", "0");
    let Some(output) = crate::core::bounded_output::output_within(
        &mut command,
        std::time::Duration::from_secs(5),
        1024 * 1024,
    ) else {
        return Vec::new();
    };

    let text = String::from_utf8_lossy(&output);
    text.lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect()
}

/// Scans recent artifact logs in the Kedvio state directory.
fn scan_recent_artifacts(paths: &KedvioPaths, max_artifacts: usize) -> Vec<String> {
    let store = crate::state::artifacts::ArtifactStore::new(&paths.artifacts);
    let Ok(list) = store.list() else {
        return Vec::new();
    };

    let mut contents = Vec::new();
    for meta in list.into_iter().take(max_artifacts) {
        if let Ok(content) = store.load_content(&meta.id) {
            contents.push(content);
        }
    }
    contents
}

/// Determines the canonical target instruction file in the workspace.
fn resolve_target_file(specified: Option<&str>) -> PathBuf {
    if let Some(path) = specified {
        return PathBuf::from(path);
    }
    if Path::new("AGENTS.md").exists() {
        PathBuf::from("AGENTS.md")
    } else if Path::new("CLAUDE.md").exists() {
        PathBuf::from("CLAUDE.md")
    } else {
        PathBuf::from("AGENTS.md")
    }
}

/// Reads the instruction file, or nothing when there is none yet. The project may be someone
/// else's, so anything but a regular file of a sensible size is refused.
fn read_instructions(target: &Path) -> Result<String, KedvioError> {
    const LIMIT: u64 = 1024 * 1024;
    if !target.exists() {
        return Ok(String::new());
    }
    let metadata = std::fs::metadata(target)?;
    if !metadata.is_file() {
        return Err(KedvioError::Other(format!(
            "'{}' is not a regular file",
            target.display()
        )));
    }
    if metadata.len() > LIMIT {
        return Err(KedvioError::Other(format!(
            "'{}' is larger than 1 MiB",
            target.display()
        )));
    }
    let mut content = String::new();
    std::fs::File::open(target)?
        .take(LIMIT)
        .read_to_string(&mut content)?;
    Ok(content)
}

/// Refuses an instruction file that is a link to somewhere outside its project.
///
/// The link comes from the repository, and a write follows it.
fn refuse_outside_link(target: &Path) -> Result<(), KedvioError> {
    if !std::fs::symlink_metadata(target).is_ok_and(|metadata| metadata.is_symlink()) {
        return Ok(());
    }
    let parent = target
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .canonicalize()?;
    let current = std::env::current_dir()?.canonicalize()?;
    let project = if parent.starts_with(&current) {
        &current
    } else {
        &parent
    };
    let real = target.canonicalize()?;
    if real.starts_with(project) {
        return Ok(());
    }
    Err(KedvioError::Other(format!(
        "'{}' is a link to '{}', outside this project. To write there, pass that path with --target.",
        target.display(),
        real.display()
    )))
}

/// Whether `text` names the command `stem`, and not only a longer one such as `cargo test`
/// for `go test`. `pnpm test` runs the same script as `npm test`, so it counts.
fn names_command(text: &str, stem: &str) -> bool {
    text.match_indices(stem).any(|(index, _)| {
        stem.starts_with("npm")
            || !text[..index].ends_with(|ch: char| ch.is_alphanumeric() || matches!(ch, '_' | '-'))
    })
}

/// Filters out candidate rules that are already present in existing instruction content.
///
/// Rules about quality commands match on the commands of this project. Without a known
/// command only the rule's own text counts as already present.
#[must_use]
pub fn filter_new_rules(
    candidates: Vec<LearnedRule>,
    existing_content: &str,
    commands: &ProjectCommands,
) -> Vec<LearnedRule> {
    // Kedvio's own paragraph on wrapping verbose output names commands only as examples.
    let unix_content = existing_content.replace("\r\n", "\n");
    let guidance: Vec<&str> = unix_content
        .split("\n\n")
        .filter(|paragraph| !paragraph.contains("verbose CLI commands"))
        .collect();
    let mentions_stem = |stem: &str| {
        guidance
            .iter()
            .any(|paragraph| names_command(paragraph, stem))
    };
    let mentions =
        |commands: &[ProjectCommand]| commands.iter().all(|command| mentions_stem(command.stem));
    let mut filtered = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();

    for rule in candidates {
        if !seen_ids.insert(rule.id.clone()) {
            continue;
        }

        // Check if existing content already contains key distinctive phrases
        let already_present = match rule.id.as_str() {
            "quality_gates" if !commands.lint.is_empty() => mentions(&commands.lint),
            "pre_commit_tests" if !commands.test.is_empty() => {
                mentions(&commands.test) && existing_content.contains("verify")
            }
            "fast_diagnostics" if !commands.check.is_empty() => mentions(&commands.check),
            "incremental_changes" => {
                existing_content.contains("incremental") || existing_content.contains("surgical")
            }
            "rust_type_safety" if commands.cargo => {
                mentions_stem("cargo check") && existing_content.contains("type")
            }
            "python_venv_deps" => {
                existing_content.contains("virtualenv") || existing_content.contains("venv")
            }
            "node_deps" => {
                existing_content.contains("npm install")
                    || existing_content.contains("pnpm install")
            }
            "surgical_reads" => {
                existing_content.contains("150 lines") || existing_content.contains("offset")
            }
            _ => existing_content.contains(&rule.rule_text),
        };

        if !already_present {
            filtered.push(rule);
        }
    }

    filtered
}

/// Formats a list of learned rules into markdown lines for managed instructions.
///
/// The result holds only the existing instructions and `new_rules`, which the user has seen.
///
/// A new rule replaces the line Kedvio generated earlier for it, so corrected commands do not
/// stand beside the old ones. Edited lines no longer match and stay.
#[must_use]
pub fn format_rules_block(existing_managed: Option<&str>, new_rules: &[LearnedRule]) -> String {
    let mut body = existing_managed
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|body| {
            let kept = body
                .lines()
                .filter(|line| !new_rules.iter().any(|rule| is_earlier_version(line, rule)));
            kept.collect::<Vec<_>>().join("\n").trim_end().to_string()
        })
        .unwrap_or_default();

    if !body.is_empty() {
        body.push_str("\n\n");
    }
    let rules: Vec<_> = new_rules
        .iter()
        .map(|rule| rule.rule_text.as_str())
        .collect();
    body.push_str(&rules.join("\n"));
    body.push('\n');

    body
}

/// Executes the `kedvio learn` command.
///
/// # Errors
///
/// Returns [`KedvioError`] if file reading, writing, or confirmation fails.
pub fn run(
    paths: &KedvioPaths,
    target: Option<&str>,
    commit_count: usize,
    yes: bool,
    dry_run: bool,
) -> Result<(), KedvioError> {
    println!("Looking for repeated problems in recent commits and saved outputs...");

    // 1. Scan git history
    let commands = ProjectCommands::detect(Path::new("."));
    let commit_messages = fetch_git_commits(commit_count);
    let commit_refs: Vec<&str> = commit_messages.iter().map(String::as_str).collect();
    let mut candidate_rules = analyze_commit_messages(&commit_refs, &commands);

    // 2. Scan recent artifacts
    let artifact_contents = scan_recent_artifacts(paths, 10);
    for content in &artifact_contents {
        candidate_rules.extend(analyze_log_content(content, &commands));
    }

    // 3. Resolve target file and existing content
    let target_path = resolve_target_file(target);
    refuse_outside_link(&target_path)?;
    let existing_content = read_instructions(&target_path)?;

    // 4. Filter out rules already present
    let new_rules = filter_new_rules(candidate_rules, &existing_content, &commands);

    if new_rules.is_empty() {
        println!("\nNothing new to suggest.");
        println!("'{}' was not changed.", target_path.display());
        return Ok(());
    }

    // 5. Display synthesized rules
    println!("\nSuggested rules: {}\n", new_rules.len());
    for (idx, rule) in new_rules.iter().enumerate() {
        println!("  {}. [{}] {}", idx + 1, rule.id, rule.reason);
        println!("     {}", rule.rule_text);
        println!();
    }

    if dry_run {
        println!(
            "Dry run: would add {} rule(s) to '{}'. Nothing was written.",
            new_rules.len(),
            target_path.display()
        );
        return Ok(());
    }

    // 6. Interactive confirmation if not -y
    if !yes {
        let confirmed = crate::commands::prompt::confirm(
            &format!("Add these guidelines to '{}'?", target_path.display()),
            true,
        )?;

        if !confirmed {
            println!("Aborted; no changes made.");
            return Ok(());
        }
    }

    // 7. Update instructions file
    // The question can wait for hours, and the user may edit the file meanwhile.
    if read_instructions(&target_path)? != existing_content {
        return Err(KedvioError::Other(format!(
            "'{}' changed while the question was open, so nothing was written. Run this again",
            target_path.display()
        )));
    }
    let existing_managed = read_all_managed_instructions(&existing_content);
    let updated_managed_body = format_rules_block(existing_managed.as_deref(), &new_rules);
    let final_content =
        insert_or_update_managed_instructions(&existing_content, &updated_managed_body);

    if let Some(parent) = target_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    atomic_write(&target_path, final_content.as_bytes())?;

    println!(
        "✓ Successfully updated '{}' with {} synthesized guideline(s).",
        target_path.display(),
        new_rules.len()
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cargo_commands() -> ProjectCommands {
        ProjectCommands::detect(Path::new(env!("CARGO_MANIFEST_DIR")))
    }

    #[test]
    fn test_analyze_commit_messages_detects_patterns() {
        let messages = vec![
            "fix clippy warnings in parser",
            "add feature xyz",
            "fix failing test for timeout",
            "revert faulty optimization",
            "fix build syntax error",
        ];

        let rules = analyze_commit_messages(&messages, &cargo_commands());
        let ids: Vec<&str> = rules.iter().map(|r| r.id.as_str()).collect();

        assert!(ids.contains(&"quality_gates"));
        assert!(ids.contains(&"pre_commit_tests"));
        assert!(ids.contains(&"fast_diagnostics"));
        assert!(ids.contains(&"incremental_changes"));
    }

    #[test]
    fn test_analyze_log_content_detects_signatures() {
        let rust_log = "error[E0308]: mismatched types\nexpected u64, found usize";
        let rules = analyze_log_content(rust_log, &cargo_commands());
        assert!(rules.iter().any(|r| r.id == "rust_type_safety"));

        let py_log = "Traceback:\nModuleNotFoundError: No module named 'requests'";
        let rules = analyze_log_content(py_log, &cargo_commands());
        assert!(rules.iter().any(|r| r.id == "python_venv_deps"));

        let node_log = "Error: Cannot find module 'express'";
        let rules = analyze_log_content(node_log, &cargo_commands());
        assert!(rules.iter().any(|r| r.id == "node_deps"));

        let large_log = "output\n".repeat(400);
        let rules = analyze_log_content(&large_log, &cargo_commands());
        assert!(rules.iter().any(|r| r.id == "surgical_reads"));
    }

    #[test]
    fn test_filter_new_rules_deduplicates_and_ignores_existing() {
        let existing = "# Workspace Guidelines\n\nAlways run cargo clippy --all-targets and cargo fmt --check before committing.";
        let candidates = vec![
            LearnedRule {
                id: "quality_gates".to_string(),
                reason: "test".to_string(),
                rule_text: "run cargo clippy".to_string(),
            },
            LearnedRule {
                id: "fast_diagnostics".to_string(),
                reason: "test".to_string(),
                rule_text: "run cargo check".to_string(),
            },
        ];

        let filtered = filter_new_rules(candidates, existing, &cargo_commands());
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id, "fast_diagnostics");
    }

    #[test]
    fn test_format_rules_block_preserves_existing() {
        let existing = "Existing instruction block";
        let rules = vec![LearnedRule {
            id: "fast_diagnostics".to_string(),
            reason: "reason".to_string(),
            rule_text: "- Rule: run cargo check".to_string(),
        }];

        let result = format_rules_block(Some(existing), &rules);
        assert!(result.contains("Existing instruction block"));
        assert!(result.contains("- Rule: run cargo check"));
    }
}
