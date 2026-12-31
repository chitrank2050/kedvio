//! End-to-end tests for deterministic workspace bundles.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use std::{fs, process::Command};
use tempfile::TempDir;

fn pack(root: &TempDir, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("pack")
        .arg(root.path())
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn json_preserves_data_and_orders_paths() {
    let root = TempDir::new().unwrap();
    let data = "[{\"value\":null},{\"value\":\"true\\nfalse\"}]\r\n";
    fs::write(root.path().join("z.json"), data).unwrap();
    fs::write(root.path().join("a.txt"), "hello\r\n").unwrap();
    let output = pack(&root, &["--format", "json"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let files: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(files[0]["path"], "a.txt");
    assert_eq!(files[0]["content"], "hello\r\n");
    assert_eq!(files[1]["content"], data);
    assert_eq!(output.stdout, pack(&root, &["--format", "json"]).stdout);
}

#[test]
fn overflow_preserves_destination_and_stdout() {
    let root = TempDir::new().unwrap();
    fs::write(root.path().join("data.json"), "x".repeat(2000)).unwrap();
    let dest = root.path().join("context.json");
    fs::write(&dest, "previous bundle").unwrap();
    let output = pack(&root, &["--max-tokens", "1", "-o", dest.to_str().unwrap()]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(fs::read_to_string(dest).unwrap(), "previous bundle");
    assert!(String::from_utf8_lossy(&output.stderr).contains("Token budget exceeded"));
}

#[test]
fn nested_ignores_and_explicit_overrides() {
    let root = TempDir::new().unwrap();
    fs::create_dir_all(root.path().join("sub")).unwrap();
    fs::create_dir_all(root.path().join("target")).unwrap();
    fs::write(root.path().join(".gitignore"), "*.log\n").unwrap();
    fs::write(root.path().join("sub/.gitignore"), "secret.txt\n").unwrap();
    fs::write(
        root.path().join(".kedvioignore"),
        "!target/\n!target/keep.txt\n!keep.log\n",
    )
    .unwrap();
    for path in [
        "sub/secret.txt",
        "target/keep.txt",
        "keep.log",
        "drop.log",
        "visible.txt",
    ] {
        fs::write(root.path().join(path), "data").unwrap();
    }
    let output = pack(&root, &["--format", "json"]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(!text.contains("sub/secret.txt"));
    assert!(!text.contains("drop.log"));
    assert!(text.contains("target/keep.txt"));
    assert!(text.contains("keep.log"));
}

#[test]
fn output_is_excluded_and_replaced_atomically() {
    let root = TempDir::new().unwrap();
    fs::write(root.path().join("a.txt"), "hello").unwrap();
    let dest = root.path().join("context.json");
    fs::write(&dest, "old").unwrap();
    let output = pack(&root, &["--format", "json", "-o", dest.to_str().unwrap()]);
    assert!(output.status.success());
    let files: serde_json::Value = serde_json::from_slice(&fs::read(dest).unwrap()).unwrap();
    assert_eq!(files.as_array().unwrap().len(), 1);
    assert!(output.stdout.is_empty());
}

#[test]
fn budget_compacts_source_but_never_data() {
    let root = TempDir::new().unwrap();
    fs::write(
        root.path().join("helper.rs"),
        format!("pub fn helper() {{\n{}\n}}\n", "let x = 42;\n".repeat(1000)),
    )
    .unwrap();
    fs::write(root.path().join("data.json"), "[1,2,3]").unwrap();
    let output = pack(&root, &["--format", "json", "--max-tokens", "300"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        kedvio::commands::pack::estimate_tokens(std::str::from_utf8(&output.stdout).unwrap())
            <= 300
    );
    let files: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(files[0]["content"], "[1,2,3]");
    assert_eq!(files[1]["mode"], "outline");
}

#[test]
fn xml_escapes_content_and_markdown_contains_colliding_fences() {
    let root = TempDir::new().unwrap();
    fs::write(root.path().join("a.txt"), "<tag>&\"'\r\n```\n````\n").unwrap();
    let xml = pack(&root, &[]);
    assert!(xml.status.success());
    let xml = String::from_utf8(xml.stdout).unwrap();
    assert!(xml.contains("&lt;tag&gt;&amp;&quot;&apos;&#13;"));
    let md = pack(&root, &["--format", "markdown"]);
    let md = String::from_utf8(md.stdout).unwrap();
    assert!(md.contains("`````txt\n"));
    assert!(md.ends_with("`````\n\n"));
}

#[test]
fn skip_markers_and_binary_detection_are_bounded() {
    let root = TempDir::new().unwrap();
    fs::write(root.path().join("huge.txt"), "x".repeat(100)).unwrap();
    fs::write(root.path().join("binary.bin"), [1, 2, 0, 3]).unwrap();
    let output = pack(&root, &["--format", "json", "--max-file-size", "50"]);
    assert!(output.status.success());
    let files: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(files.as_array().unwrap().len(), 1);
    assert_eq!(files[0]["mode"], "skipped");
    assert!(files[0]["content"].as_str().unwrap().contains("50 bytes"));
}

#[cfg(unix)]
#[test]
fn symlinks_git_database_and_output_symlink_are_excluded() {
    let root = TempDir::new().unwrap();
    let outside = TempDir::new().unwrap();
    fs::write(outside.path().join("secret.txt"), "outside").unwrap();
    fs::create_dir(root.path().join(".git")).unwrap();
    fs::write(root.path().join(".git/internal.txt"), "git database").unwrap();
    std::os::unix::fs::symlink(outside.path(), root.path().join("external")).unwrap();
    std::os::unix::fs::symlink(root.path(), root.path().join("cycle")).unwrap();
    fs::write(root.path().join("visible.txt"), "visible").unwrap();
    let output = pack(&root, &["--format", "json"]);
    assert!(output.status.success());
    let files: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(files.as_array().unwrap().len(), 1);
    std::os::unix::fs::symlink(
        outside.path().join("secret.txt"),
        root.path().join("output"),
    )
    .unwrap();
    let output = pack(&root, &["-o", root.path().join("output").to_str().unwrap()]);
    assert!(!output.status.success());
    assert_eq!(
        fs::read_to_string(outside.path().join("secret.txt")).unwrap(),
        "outside"
    );
}

#[test]
fn no_redact_is_explicit_and_invalid_cli_values_fail() {
    let root = TempDir::new().unwrap();
    fs::write(
        root.path().join("config.json"),
        r#"{"password":"supersecret"}"#,
    )
    .unwrap();
    let redacted = pack(&root, &["--format", "json"]);
    assert!(
        !String::from_utf8(redacted.stdout)
            .unwrap()
            .contains("supersecret")
    );
    let raw = pack(&root, &["--format", "json", "--no-redact"]);
    assert!(
        String::from_utf8(raw.stdout)
            .unwrap()
            .contains("supersecret")
    );
    for args in [
        &["--format", "wrong"][..],
        &["--max-tokens", "0"],
        &["--max-file-size", "0"],
    ] {
        let output = pack(&root, args);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }
}

#[cfg(unix)]
#[test]
fn xml_path_attributes_encode_normalized_whitespace() {
    let root = TempDir::new().unwrap();
    fs::write(root.path().join("line\nbreak\tfile.txt"), "content").unwrap();
    let output = pack(&root, &[]);
    assert!(output.status.success());
    let xml = String::from_utf8(output.stdout).unwrap();
    assert!(xml.contains("path=\"line&#10;break&#9;file.txt\""));
}

#[test]
fn parent_global_and_git_exclude_rules_do_not_change_bundle() {
    let parent = TempDir::new().unwrap();
    let root = parent.path().join("workspace");
    fs::create_dir_all(root.join(".git/info")).unwrap();
    fs::write(parent.path().join(".ignore"), "*.txt\n").unwrap();
    fs::write(root.join(".git/info/exclude"), "*.txt\n").unwrap();
    fs::write(root.join("visible.txt"), "visible").unwrap();
    fs::write(parent.path().join("global-ignore"), "*.txt\n").unwrap();
    fs::write(
        parent.path().join("gitconfig"),
        format!(
            "[core]\nexcludesFile = {}\n",
            parent.path().join("global-ignore").display()
        ),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("pack")
        .arg(&root)
        .args(["--format", "json"])
        .env("GIT_CONFIG_GLOBAL", parent.path().join("gitconfig"))
        .output()
        .unwrap();
    assert!(output.status.success());
    let files: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(files.as_array().unwrap().len(), 1);
    assert_eq!(files[0]["path"], "visible.txt");
}

#[test]
fn bare_output_and_invalid_ignore_rules_fail_without_partial_writes() {
    let root = TempDir::new().unwrap();
    fs::write(root.path().join("visible.txt"), "visible").unwrap();
    fs::write(root.path().join("context.json"), "previous").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .current_dir(root.path())
        .args(["pack", ".", "--format", "json", "-o", "context.json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let files: serde_json::Value =
        serde_json::from_slice(&fs::read(root.path().join("context.json")).unwrap()).unwrap();
    assert_eq!(files.as_array().unwrap().len(), 1);
    fs::write(root.path().join(".kedvioignore"), "[z-a]\n").unwrap();
    let output = pack(
        &root,
        &["-o", root.path().join("context.json").to_str().unwrap()],
    );
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(
            &fs::read(root.path().join("context.json")).unwrap()
        )
        .unwrap(),
        files
    );
}

#[test]
fn a_git_folder_is_never_packed() {
    let root = TempDir::new().unwrap();
    fs::create_dir_all(root.path().join(".git/refs")).unwrap();
    fs::write(root.path().join(".git/config"), "sentinel").unwrap();
    for folder in [".git", ".git/refs"] {
        let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .arg("pack")
            .arg(root.path().join(folder))
            .output()
            .unwrap();
        assert!(!output.status.success() && output.stdout.is_empty());
    }
}

#[test]
fn a_budget_keeps_as_many_whole_files_as_fit() {
    let root = TempDir::new().unwrap();
    for index in 0..40 {
        fs::write(
            root.path().join(format!("f{index:02}.rs")),
            format!(
                "pub fn f{index}() {{\n{}}}\n",
                "    let `x` = \"<&>\";\n".repeat(index + 1)
            ),
        )
        .unwrap();
    }
    for format in ["json", "xml", "markdown"] {
        for limit in ["2500", "5000"] {
            let output = pack(&root, &["--format", format, "--max-tokens", limit]);
            assert!(output.status.success(), "{format} {limit}");
            let bundle = String::from_utf8(output.stdout).unwrap();
            let size = kedvio::commands::pack::estimate_tokens(&bundle);
            let limit: usize = limit.parse().unwrap();
            assert!(
                size <= limit && size > limit * 9 / 10,
                "{format} {limit}: {size}"
            );
        }
    }
}
