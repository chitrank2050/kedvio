//! Integration tests for adaptive failure learning (`kedvio learn`).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use tempfile::TempDir;

use kedvio::clients::instructions::{find_managed_block, insert_or_update_managed_instructions};
use kedvio::commands::learn::{
    LearnedRule, analyze_commit_messages, analyze_log_content, filter_new_rules, format_rules_block,
};
use kedvio::core::paths::KedvioPaths;

#[test]
fn test_commit_pattern_matching_synthesizes_rules() {
    let commit_history = vec![
        "feat: add new user profile endpoint",
        "fix: address cargo clippy warnings in user service",
        "test: fix broken integration test",
        "fix: cargo fmt formatting diffs",
        "refactor: clean up module layout",
    ];

    let rules = analyze_commit_messages(&commit_history);
    let ids: Vec<&str> = rules.iter().map(|r| r.id.as_str()).collect();

    assert!(
        ids.contains(&"quality_gates"),
        "Must detect clippy/fmt pattern"
    );
    assert!(
        ids.contains(&"pre_commit_tests"),
        "Must detect test fixup pattern"
    );
    assert!(
        !ids.contains(&"incremental_changes"),
        "Should not detect revert if none present"
    );

    let quality_rule = rules.iter().find(|r| r.id == "quality_gates").unwrap();
    assert!(quality_rule.rule_text.contains("cargo clippy"));
    assert!(quality_rule.rule_text.contains("cargo fmt"));
}

#[test]
fn test_log_error_pattern_matching_synthesizes_rules() {
    let rust_error = r#"
error[E0308]: mismatched types
  --> src/main.rs:42:15
   |
42 |     let x: u32 = "hello";
   |            ---   ^^^^^^^ expected `u32`, found `&str`
"#;
    let rules = analyze_log_content(rust_error);
    assert!(rules.iter().any(|r| r.id == "rust_type_safety"));

    let python_error = r#"
Traceback (most recent call last):
  File "script.py", line 2, in <module>
    import requests
ModuleNotFoundError: No module named 'requests'
"#;
    let rules = analyze_log_content(python_error);
    assert!(rules.iter().any(|r| r.id == "python_venv_deps"));

    let node_error = r#"
node:internal/modules/cjs/loader:1080
  throw err;
  ^
Error: Cannot find module 'express'
Require stack:
- /app/index.js
"#;
    let rules = analyze_log_content(node_error);
    assert!(rules.iter().any(|r| r.id == "node_deps"));
}

#[test]
fn test_learn_dry_run_leaves_disk_untouched() {
    let temp = TempDir::new().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("kedvio"));
    paths.ensure_dirs().unwrap();

    let target_file = temp.path().join("AGENTS.md");
    let initial_content = "# Project Guidelines\n\nExisting guidelines here.\n";
    fs::write(&target_file, initial_content).unwrap();

    let target_str = target_file.to_str().unwrap();
    let result = kedvio::commands::learn::run(
        &paths,
        Some(target_str),
        10,
        false,
        true, // dry_run = true
    );

    assert!(result.is_ok());
    let current_content = fs::read_to_string(&target_file).unwrap();
    assert_eq!(
        current_content, initial_content,
        "Dry run must not modify target file"
    );
}

#[test]
fn test_learn_applies_rules_into_canonical_managed_block() {
    let temp = TempDir::new().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("kedvio"));
    paths.ensure_dirs().unwrap();

    let target_file = temp.path().join("AGENTS.md");
    let initial_content = "# Project Guidelines\n\nSome introductory notes.\n";
    fs::write(&target_file, initial_content).unwrap();

    let rules = vec![
        LearnedRule {
            id: "quality_gates".to_string(),
            reason: "Detected clippy fixups".to_string(),
            rule_text: "- **Quality Gates**: Always run `cargo clippy` and `cargo fmt`."
                .to_string(),
        },
        LearnedRule {
            id: "surgical_reads".to_string(),
            reason: "Detected oversized reads".to_string(),
            rule_text: "- **Surgical File Reads**: Never read whole files over 150 lines."
                .to_string(),
        },
    ];

    let formatted_managed = format_rules_block(None, &rules);
    let updated = insert_or_update_managed_instructions(initial_content, &formatted_managed);
    fs::write(&target_file, &updated).unwrap();

    let content_after = fs::read_to_string(&target_file).unwrap();
    assert!(content_after.contains("<!-- BEGIN KEDVIO MANAGED -->"));
    assert!(content_after.contains("<!-- END KEDVIO MANAGED -->"));
    assert!(
        content_after.contains("- **Quality Gates**: Always run `cargo clippy` and `cargo fmt`.")
    );
    assert!(
        content_after.contains("- **Surgical File Reads**: Never read whole files over 150 lines.")
    );
    assert!(content_after.contains("Some introductory notes."));

    // Verify deduplication on re-learn
    let candidates = vec![LearnedRule {
        id: "quality_gates".to_string(),
        reason: "Detected clippy fixups".to_string(),
        rule_text: "- **Quality Gates**: Always run `cargo clippy` and `cargo fmt`.".to_string(),
    }];
    let filtered = filter_new_rules(candidates, &content_after);
    assert!(
        filtered.is_empty(),
        "Already applied rules must be filtered out"
    );
}

#[test]
fn test_managed_block_extraction_roundtrip() {
    let content = r#"# Title

<!-- BEGIN KEDVIO MANAGED -->
Initial rule text
<!-- END KEDVIO MANAGED -->

## User section
"#;

    let (_, _, body) = find_managed_block(content).expect("block should exist");
    assert_eq!(body, "Initial rule text");

    let rules = vec![LearnedRule {
        id: "fast_diagnostics".to_string(),
        reason: "build fixups".to_string(),
        rule_text: "- **Fast Diagnostics**: Run `cargo check` frequently.".to_string(),
    }];

    let updated_body = format_rules_block(Some(&body), &rules);
    let updated_content = insert_or_update_managed_instructions(content, &updated_body);

    assert!(updated_content.contains("Initial rule text"));
    assert!(updated_content.contains("- **Fast Diagnostics**: Run `cargo check` frequently."));
    assert!(updated_content.contains("## User section"));
}
