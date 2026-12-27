//! Integration tests for adaptive failure learning (`kedvio learn`).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{fs, path::Path, process::Command};
use tempfile::TempDir;

use kedvio::clients::instructions::{find_managed_block, insert_or_update_managed_instructions};
use kedvio::commands::learn::{
    LearnedRule, ProjectCommands, analyze_commit_messages, analyze_log_content, filter_new_rules,
    format_rules_block,
};
use kedvio::core::paths::KedvioPaths;

fn cargo_commands() -> ProjectCommands {
    let project = TempDir::new().unwrap();
    fs::write(project.path().join("Cargo.toml"), "").unwrap();
    ProjectCommands::detect(project.path())
}

#[test]
fn test_commit_pattern_matching_synthesizes_rules() {
    let commit_history = vec![
        "feat: add new user profile endpoint",
        "fix: address cargo clippy warnings in user service",
        "test: fix broken integration test",
        "fix: cargo fmt formatting diffs",
        "refactor: clean up module layout",
    ];

    let rules = analyze_commit_messages(&commit_history, &cargo_commands());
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
    let rules = analyze_log_content(rust_error, &cargo_commands());
    assert!(rules.iter().any(|r| r.id == "rust_type_safety"));

    let python_error = r#"
Traceback (most recent call last):
  File "script.py", line 2, in <module>
    import requests
ModuleNotFoundError: No module named 'requests'
"#;
    let rules = analyze_log_content(python_error, &cargo_commands());
    assert!(rules.iter().any(|r| r.id == "python_venv_deps"));

    let node_error = r#"
node:internal/modules/cjs/loader:1080
  throw err;
  ^
Error: Cannot find module 'express'
Require stack:
- /app/index.js
"#;
    let rules = analyze_log_content(node_error, &cargo_commands());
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
    let filtered = filter_new_rules(candidates, &content_after, &cargo_commands());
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

/// A repository whose history triggers every commit-derived rule.
fn repository(files: &[(&str, &str)]) -> TempDir {
    let temp = TempDir::new().unwrap();
    git(temp.path(), &["init", "-q"]);
    for subject in [
        "fix lint formatting",
        "fix broken test",
        "fix build error",
        "revert: unstable change",
    ] {
        git(
            temp.path(),
            &["commit", "-q", "--allow-empty", "-m", subject],
        );
    }
    for (path, content) in files {
        let path = temp.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    temp
}

fn git(root: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(root)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .status()
        .unwrap();
    assert!(status.success());
}

fn learn(directory: &Path, args: &[&str]) -> String {
    let state = TempDir::new().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("learn")
        .args(args)
        .current_dir(directory)
        .env("HOME", state.path())
        .env("KEDVIO_ROOT", state.path().join("kedvio"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

const COMMIT_RULES: [&str; 4] = [
    "[quality_gates]",
    "[pre_commit_tests]",
    "[fast_diagnostics]",
    "[incremental_changes]",
];

#[test]
fn rules_name_the_commands_of_the_project_manifest() {
    let cases: [(&str, &str, &[&str]); 5] = [
        (
            "Cargo.toml",
            "[package]\nname = \"a\"\n",
            &[
                "`cargo clippy --all-targets`",
                "`cargo fmt --check`",
                "`cargo test <target>`",
                "`cargo check`",
            ],
        ),
        (
            "Package.swift",
            "// swift-tools-version:6.0\n",
            &["`swift test --filter <target>`", "`swift build`"],
        ),
        (
            "package.json",
            r#"{"scripts":{"lint":"eslint .","test":"vitest","typecheck":"tsc"}}"#,
            &["`npm run lint`", "`npm test`", "`npm run typecheck`"],
        ),
        (
            "pyproject.toml",
            "[tool.ruff]\nline-length = 100\n",
            &["`ruff check`", "`pytest <target>`"],
        ),
        (
            "go.mod",
            "module example.invalid/a\n",
            &[
                "`go vet ./...`",
                "`gofmt -l .`",
                "`go test ./<package>`",
                "`go build ./...`",
            ],
        ),
    ];
    for (manifest, content, commands) in cases {
        let project = repository(&[(manifest, content)]);
        let output = learn(project.path(), &["--dry-run"]);
        for id in COMMIT_RULES {
            assert!(output.contains(id), "{manifest}: {id}\n{output}");
        }
        for command in commands {
            assert!(output.contains(command), "{manifest}: {command}\n{output}");
        }
        assert_eq!(
            output.matches('`').count(),
            commands.len() * 2,
            "{manifest} must not gain another command\n{output}"
        );
    }
}

#[test]
fn rules_name_no_command_the_project_does_not_declare() {
    for files in [
        &[][..],
        &[("package.json", "{}")][..],
        &[("package.json", "not json")][..],
        &[(
            "package.json",
            r#"{"scripts":{"test":"echo \"Error: no test specified\" && exit 1"}}"#,
        )][..],
        &[("Package.swift/nested", "a directory, not a manifest")][..],
    ] {
        let project = repository(files);
        let output = learn(project.path(), &["--dry-run"]);
        for id in COMMIT_RULES {
            assert!(output.contains(id), "{files:?}: {id}\n{output}");
        }
        assert!(!output.contains('`'), "{files:?}\n{output}");
    }
}

#[test]
fn rules_cover_every_manifest_up_to_the_repository_root() {
    let project = repository(&[
        ("Cargo.toml", "[workspace]\n"),
        ("go.mod", "module example.invalid/a\n"),
        ("docs/guide.md", ""),
    ]);
    let output = learn(&project.path().join("docs"), &["--dry-run"]);
    assert!(output.contains("`cargo check`"), "{output}");
    assert!(output.contains("`go build ./...`"), "{output}");
}

#[test]
fn applied_rules_are_not_suggested_again() {
    for files in [
        &[][..],
        &[("Cargo.toml", "")][..],
        &[("Package.swift", "")][..],
        &[("pyproject.toml", "")][..],
        &[("Package.swift", ""), ("go.mod", "")][..],
    ] {
        let project = repository(files);
        learn(project.path(), &["--yes"]);
        let output = learn(project.path(), &["--dry-run"]);
        assert!(
            output.contains("No recurring failure patterns"),
            "{files:?}\n{output}"
        );
    }
}

#[test]
fn existing_guidance_is_matched_on_the_project_commands() {
    let project = repository(&[
        ("Package.swift", ""),
        (
            "AGENTS.md",
            "Run `swift build` often. Other repositories use `cargo test` to verify.\n",
        ),
    ]);
    let output = learn(project.path(), &["--dry-run"]);
    assert!(!output.contains("[fast_diagnostics]"), "{output}");
    assert!(output.contains("[pre_commit_tests]"), "{output}");
}

#[test]
fn rust_errors_name_cargo_only_in_a_cargo_project() {
    let log = "error[E0308]: mismatched types";
    for (manifest, expected) in [("Cargo.toml", true), ("Package.swift", false)] {
        let project = repository(&[(manifest, "")]);
        let commands = ProjectCommands::detect(project.path());
        let rules = analyze_log_content(log, &commands);
        assert_eq!(rules[0].id, "rust_type_safety");
        assert_eq!(rules[0].rule_text.contains("cargo check"), expected);
        let existing = rules[0].rule_text.clone();
        assert!(filter_new_rules(rules, &existing, &commands).is_empty());
    }
}

const OLD_CARGO_RULES: &str = "<!-- BEGIN KEDVIO MANAGED -->
Keep this line.
- **Quality Gates**: Always run `cargo clippy --all-targets` and `cargo fmt --check` before committing to prevent lint fixup cycles.
- **Verification**: Execute targeted tests (`cargo test <target>`) to verify changes locally before committing.
- **Verification**: Ask Sam about `cargo test` first.
- **Fast Diagnostics**: Run fast compiler checks (`cargo check`) frequently during implementation to catch errors early.
<!-- END KEDVIO MANAGED -->
";

#[test]
fn corrected_rules_replace_earlier_generated_ones() {
    for (manifest, test, check) in [
        (
            "Package.swift",
            "`swift test --filter <target>`",
            "`swift build`",
        ),
        ("go.mod", "`go test ./<package>`", "`go build ./...`"),
    ] {
        let user_text = "- **Verification**: Execute targeted tests (`cargo test <target>`) to verify changes locally before committing.\n\n";
        let project = repository(&[
            (manifest, ""),
            ("AGENTS.md", &format!("{user_text}{OLD_CARGO_RULES}")),
        ]);
        learn(project.path(), &["--yes"]);
        let content = fs::read_to_string(project.path().join("AGENTS.md")).unwrap();
        assert!(content.starts_with(user_text), "{content}");
        let managed = &content[user_text.len()..];
        assert!(
            managed.contains(test) && managed.contains(check),
            "{managed}"
        );
        for stale in ["cargo clippy", "cargo check", "cargo test <target>"] {
            assert!(!managed.contains(stale), "{stale}\n{managed}");
        }
        assert!(managed.contains("Keep this line."));
        assert!(managed.contains("Ask Sam about `cargo test` first."));
    }
}

#[test]
fn unrelated_command_mentions_do_not_hide_a_rule() {
    // Tips that Learn added until 0.4.18; files it wrote then still hold them.
    let standard = "When running verbose CLI commands such as `cargo test`, `cargo clippy`,\n`git status`, or `pytest`, prefix them with `rtk` when the local installation\nsupports it (for example, `rtk cargo test`).\n";
    for (manifest, guidance) in [
        (
            "go.mod",
            "Run `cargo test` to verify and `cargo build` often.\n".to_string(),
        ),
        (
            "pyproject.toml",
            format!("{standard}\nPlease verify links.\n"),
        ),
        ("Cargo.toml", format!("{standard}\nPlease verify links.\n")),
    ] {
        let project = repository(&[(manifest, ""), ("AGENTS.md", &guidance)]);
        let output = learn(project.path(), &["--dry-run"]);
        for id in ["[pre_commit_tests]", "[fast_diagnostics]"] {
            assert!(output.contains(id), "{manifest}: {id}\n{output}");
        }
    }
}

#[test]
fn applied_rules_are_recognised_with_windows_line_endings() {
    let project = repository(&[("Cargo.toml", ""), ("Package.swift", "")]);
    learn(project.path(), &["--yes"]);
    let path = project.path().join("AGENTS.md");
    let content = fs::read_to_string(&path).unwrap().replace('\n', "\r\n");
    fs::write(&path, content).unwrap();
    let output = learn(project.path(), &["--dry-run"]);
    assert!(output.contains("No recurring failure patterns"), "{output}");

    let commands = ProjectCommands::detect(project.path());
    let rules = analyze_log_content("error[E0308]: mismatched types", &commands);
    let existing = rules[0].rule_text.clone();
    assert!(filter_new_rules(rules, &existing, &commands).is_empty());
}

/// A repository can arrive with its own `.git/config`, so nothing in it may name a program.
#[cfg(unix)]
#[test]
fn repository_config_cannot_run_a_program() {
    let project = repository(&[]);
    let root = project.path();
    let marker = root.join("ran");
    let program = script(
        root,
        "verify.sh",
        &format!("touch '{}'; exit 1", marker.display()),
    );
    let signed = root.join("commit");
    let tree = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
    git(root, &["hash-object", "-t", "tree", "-w", "/dev/null"]);
    fs::write(
        &signed,
        format!(
            "tree {tree}\nauthor T <t@example.invalid> 1700000000 +0000\ncommitter T <t@example.invalid> 1700000000 +0000\ngpgsig -----BEGIN PGP SIGNATURE-----\n \n AAAA\n -----END PGP SIGNATURE-----\n\nfix: clippy lint\n"
        ),
    )
    .unwrap();
    let id = Command::new("git")
        .args(["hash-object", "-t", "commit", "-w"])
        .arg(&signed)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(id.status.success());
    git(
        root,
        &[
            "update-ref",
            "HEAD",
            String::from_utf8(id.stdout).unwrap().trim(),
        ],
    );
    git(root, &["config", "log.showSignature", "true"]);
    git(root, &["config", "gpg.program", program.to_str().unwrap()]);

    let output = learn(root, &["--dry-run"]);

    assert!(output.contains("[quality_gates]"), "{output}");
    assert!(!marker.exists(), "learn ran the repository's program");
}

#[cfg(unix)]
fn script(root: &Path, name: &str, body: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = root.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[cfg(unix)]
#[test]
fn a_linked_instruction_file_is_written_only_inside_the_project() {
    use std::os::unix::fs::symlink;
    let outside = TempDir::new().unwrap();
    let secret = outside.path().join("CLAUDE.md");
    fs::write(&secret, "outside\n").unwrap();
    let project = repository(&[("CLAUDE.md", "# Notes\n")]);
    let link = project.path().join("AGENTS.md");
    symlink(&secret, &link).unwrap();

    for args in [
        &["--yes"][..],
        &["--dry-run"],
        &["--yes", "--target", link.to_str().unwrap()],
    ] {
        let state = TempDir::new().unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .arg("learn")
            .args(args)
            .current_dir(project.path())
            .env("HOME", state.path())
            .env("KEDVIO_ROOT", state.path().join("kedvio"))
            .output()
            .unwrap();
        assert!(!result.status.success(), "{args:?}");
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(error.contains("outside this project"), "{error}");
        assert_eq!(fs::read_to_string(&secret).unwrap(), "outside\n");
    }

    // A link that stays in the project is a common way to share one file between clients.
    fs::remove_file(&link).unwrap();
    symlink("CLAUDE.md", &link).unwrap();
    learn(project.path(), &["--yes"]);
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    let shared = fs::read_to_string(project.path().join("CLAUDE.md")).unwrap();
    assert!(shared.starts_with("# Notes") && shared.contains("Quality Gates"));
}

#[test]
fn learn_writes_only_the_rules_it_showed() {
    let project = repository(&[]);
    let shown = learn(project.path(), &["--yes"]);
    let written = fs::read_to_string(project.path().join("AGENTS.md")).unwrap();
    let lines: Vec<_> = written
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with("<!--"))
        .collect();
    assert!(!lines.is_empty());
    for line in lines {
        assert!(shown.contains(line), "not shown before writing: {line}");
    }
}

#[test]
fn an_instruction_file_that_is_a_pipe_or_huge_is_refused() {
    let project = repository(&[]);
    let target = project.path().join("AGENTS.md");
    for (problem, expected) in [
        ("pipe", "not a regular file"),
        ("huge", "larger than 1 MiB"),
    ] {
        let _ = fs::remove_file(&target);
        if problem == "pipe" {
            let made = Command::new("mkfifo").arg(&target).status().unwrap();
            assert!(made.success());
        } else {
            fs::write(&target, "x\n".repeat(1024 * 1024)).unwrap();
        }
        let mut child = Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .args(["learn", "--dry-run"])
            .current_dir(project.path())
            .env("KEDVIO_ROOT", project.path().join("state"))
            .env("HOME", project.path())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let started = std::time::Instant::now();
        while child.try_wait().unwrap().is_none() {
            if started.elapsed() > std::time::Duration::from_secs(10) {
                child.kill().unwrap();
                panic!("learn never came back from a {problem}");
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let output = child.wait_with_output().unwrap();
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(error.contains(expected), "{error}");
    }
}
