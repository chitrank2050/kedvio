//! `kedvio map` memory stays close to the size of the source it reads.
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use std::process::Command;

#[test]
fn mapping_does_not_keep_the_tokens_of_every_file() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    std::fs::create_dir(&workspace).unwrap();
    let source = "fn f(a: u8) { a; b; c; d; e; f; g; h; }\n".repeat(12_000);
    let files = 24;
    for i in 0..files {
        std::fs::write(workspace.join(format!("m{i}.rs")), &source).unwrap();
    }
    let output = Command::new("/usr/bin/time")
        .arg("-l")
        .arg(env!("CARGO_BIN_EXE_kedvio"))
        .arg("map")
        .arg(&workspace)
        .env("KEDVIO_ROOT", root.path().join("state"))
        .env("HOME", root.path())
        .output()
        .unwrap();
    assert!(output.status.success());
    let report = String::from_utf8(output.stderr).unwrap();
    let peak: usize = report
        .lines()
        .find(|line| line.contains("maximum resident set size"))
        .and_then(|line| line.split_whitespace().next()?.parse().ok())
        .unwrap();
    // One file's tokens take far more room than the whole source text, so allow for one.
    let total = source.len() * files;
    assert!(
        peak < total * 10,
        "{peak} bytes for {total} bytes of source"
    );
}
