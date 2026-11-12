//! Packing retains source bodies when later compaction frees sufficient budget.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use kedvio::commands::{
    outline::extract_outline,
    pack::{
        FileMode, PackFormat, PackOptions, PackedFile, build_bundle, estimate_tokens,
        serialize_bundle,
    },
};
use std::{fs, process::Command};
use tempfile::TempDir;

fn assert_body_recovered(format: &str) {
    let root = TempDir::new().unwrap();
    let secret = format!("sk-{}", "a".repeat(48));
    let dependency = format!(
        "pub fn dependency() {{\n    let retained_body_marker = 73;\n    let credential = \"{secret}\";\n{}\n}}\n",
        "    let value = 42;\n".repeat(40)
    );
    fs::write(root.path().join("dependency.rs"), &dependency).unwrap();
    fs::write(
        root.path().join("main.rs"),
        format!(
            "fn main() {{\n    let giant_entrypoint_body_marker = 91;\n{}\n}}\n",
            "    let value = 42;\n".repeat(1200)
        ),
    )
    .unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .arg("pack")
            .arg(root.path())
            .args(["--format", format, "--max-tokens", "1000"])
            .output()
            .unwrap()
    };
    let output = run();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = std::str::from_utf8(&output.stdout).unwrap();
    assert!(estimate_tokens(text) <= 1000, "{format} exceeds budget");
    assert!(
        text.contains("retained_body_marker"),
        "{format} discarded a dependency body that fits after entrypoint compaction"
    );
    assert!(!text.contains("giant_entrypoint_body_marker"));
    assert!(!text.contains(&secret));
    assert!(text.contains("[REDACTED_SECRET]"));
    assert_eq!(output.stdout, run().stdout, "{format} is nondeterministic");
    if format == "json" {
        let files: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(files[0]["path"], "dependency.rs");
        assert_eq!(files[0]["mode"], "full");
        assert_eq!(
            files[0]["content"],
            dependency.replace(&secret, "[REDACTED_SECRET]")
        );
        assert_eq!(files[1]["mode"], "outline");
    }
}

#[test]
fn json_preserves_dependency_body_when_entrypoint_compaction_suffices() {
    assert_body_recovered("json");
}

#[test]
fn xml_preserves_dependency_body_when_entrypoint_compaction_suffices() {
    assert_body_recovered("xml");
}

#[test]
fn markdown_preserves_dependency_body_when_entrypoint_compaction_suffices() {
    assert_body_recovered("markdown");
}

#[test]
fn late_reduction_restores_an_earlier_body_after_larger_restorations_fail() {
    let root = TempDir::new().unwrap();
    let declarations: String = (0..300)
        .map(|i| {
            format!(
                "pub fn declaration_with_a_deliberately_long_name_number_{i}() {{\n    let recovered_body_marker = 7;\n}}\n"
            )
        })
        .collect();
    let full: Vec<_> = [
        ("a-declarations.rs", declarations),
        (
            "b-helper.rs",
            format!(
                "pub fn helper() {{\n{}\n}}\n",
                "    let value = 42;\n".repeat(1000)
            ),
        ),
        (
            "main.rs",
            format!(
                "fn main() {{\n{}\n}}\n",
                "    let value = 42;\n".repeat(6000)
            ),
        ),
    ]
    .into_iter()
    .map(|(path, content)| {
        fs::write(root.path().join(path), &content).unwrap();
        PackedFile {
            rel_path: path.into(),
            content,
            mode: FileMode::Full,
        }
    })
    .collect();
    assert!(full[0].content.len() > full[1].content.len());
    let outlined: Vec<_> = full
        .iter()
        .map(|file| PackedFile {
            rel_path: file.rel_path.clone(),
            content: extract_outline(&file.rel_path, &file.content).render_text(),
            mode: FileMode::Outline,
        })
        .collect();
    for format in [PackFormat::Json, PackFormat::Xml, PackFormat::Markdown] {
        let expected_files = vec![full[0].clone(), outlined[1].clone(), outlined[2].clone()];
        let expected = serialize_bundle(&expected_files, format).unwrap();
        let limit = estimate_tokens(&expected);
        // No first reduction suffices; two fallback reductions must precede the last.
        for index in 0..full.len() {
            let mut single_reduction = full.clone();
            single_reduction[index] = outlined[index].clone();
            assert!(estimate_tokens(&serialize_bundle(&single_reduction, format).unwrap()) > limit);
        }
        let after_first_and_last = vec![outlined[0].clone(), full[1].clone(), outlined[2].clone()];
        assert!(estimate_tokens(&serialize_bundle(&after_first_and_last, format).unwrap()) > limit);
        let options = PackOptions {
            dir: root.path().into(),
            output: None,
            max_tokens: Some(limit),
            format,
            max_file_size: 1024 * 1024,
            no_redact: false,
        };
        let actual = build_bundle(&options).unwrap();
        assert_eq!(
            actual, expected,
            "earlier body must be recovered after larger bodies fail to fit"
        );
        assert_eq!(build_bundle(&options).unwrap(), actual);
        assert!(estimate_tokens(&actual) <= limit);
    }
}

#[test]
fn compaction_preserves_behavior_by_choosing_the_smallest_sufficient_reduction() {
    for format in ["json", "xml", "markdown"] {
        let root = TempDir::new().unwrap();
        for (path, marker, lines) in [
            ("a-large.rs", "large_body_marker", 1600),
            ("behavior.rs", "behavior_body_marker", 740),
            ("main.rs", "initializer_body_marker", 420),
        ] {
            fs::write(
                root.path().join(path),
                format!(
                    "pub fn work() {{\n    let {marker} = 7;\n{}\n}}\n",
                    "    let value = 42;\n".repeat(lines)
                ),
            )
            .unwrap();
        }
        let run = || {
            Command::new(env!("CARGO_BIN_EXE_kedvio"))
                .arg("pack")
                .arg(root.path())
                .args(["--format", format, "--max-tokens", "4500"])
                .output()
                .unwrap()
        };
        let output = run();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let text = std::str::from_utf8(&output.stdout).unwrap();
        assert!(estimate_tokens(text) <= 4500, "{format} exceeds budget");
        assert!(
            text.contains("behavior_body_marker"),
            "{format} unnecessarily removed the larger behavior body"
        );
        assert!(!text.contains("large_body_marker"));
        assert!(!text.contains("initializer_body_marker"));
        assert_eq!(output.stdout, run().stdout, "{format} is nondeterministic");
        if format == "json" {
            let files: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(files[0]["mode"], "outline");
            assert_eq!(files[1]["path"], "behavior.rs");
            assert_eq!(files[1]["mode"], "full");
            assert_eq!(files[2]["mode"], "outline");
        }
    }
}
