//! Output replacements must retain a usable route to their original content.
#![allow(clippy::unwrap_used)]
use kedvio::{core::paths::KedvioPaths, optimizer::run_claude_hook};
use std::{fs, io::Cursor, process::Command};

#[test]
fn claude_retains_original_when_artifact_storage_fails() {
    for block_metadata in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        let paths = KedvioPaths::from_root(temp.path().join("state"));
        paths.ensure_dirs().unwrap();
        fs::write(&paths.optimizer_enabled, "enabled").unwrap();
        let original = "src/main.rs:42 error: fixture diagnostic\n".repeat(120);
        if block_metadata {
            let id = kedvio::download::checksum::sha256_bytes(original.as_bytes());
            fs::create_dir_all(paths.artifacts.join(format!("{id}.meta.json"))).unwrap();
        } else {
            fs::remove_dir_all(&paths.artifacts).unwrap();
            fs::write(&paths.artifacts, "unavailable artifact directory").unwrap();
        }
        let payload = serde_json::to_vec(&serde_json::json!({
            "tool_name": "Bash", "tool_input": {"command": "synthetic"},
            "tool_response": {"stdout": original, "stderr": "KEEP STDERR", "exitCode": 7}
        }))
        .unwrap();
        let mut replacement = Vec::new();
        run_claude_hook(&paths, Cursor::new(payload), &mut replacement);
        assert!(
            replacement.is_empty(),
            "storage failure must leave client output unchanged"
        );
    }
}

#[test]
fn opencode_retains_original_when_artifact_storage_fails() {
    match Command::new("node").arg("--version").output() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("Skipping optional plugin recovery check: Node is not installed");
            return;
        }
        result => assert!(result.unwrap().status.success()),
    }
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("state");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("artifacts"), "unavailable artifact directory").unwrap();
    let original = "src/main.rs:42 error: fixture diagnostic\n".repeat(120);
    let source = kedvio::clients::opencode::OPENCODE_OPTIMIZER_PLUGIN_JS
        .replace("export const ", "const ")
        .replace("export default KedvioOutputOptimizer;", "");
    let script = temp.path().join("plugin.cjs");
    fs::write(&script, format!("{source}\nKedvioOutputOptimizer().then(async plugin => {{ const output = {{output: process.env.FIXTURE_INPUT}}; await plugin['tool.execute.after']({{tool:'bash'}}, output); process.stdout.write(output.output); }});")).unwrap();
    let result = Command::new("node")
        .arg(script)
        .env("HOME", temp.path())
        .env("KEDVIO_ROOT", root)
        .env("FIXTURE_INPUT", &original)
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(
        result.stdout == original.as_bytes(),
        "storage failure must retain all original output"
    );
}

#[test]
fn opencode_passes_large_output_on_without_storing_it() {
    match Command::new("node").arg("--version").output() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("Skipping optional plugin size check: Node is not installed");
            return;
        }
        result => assert!(result.unwrap().status.success()),
    }
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("state");
    let source = kedvio::clients::opencode::OPENCODE_OPTIMIZER_PLUGIN_JS
        .replace("export const ", "const ")
        .replace("export default KedvioOutputOptimizer;", "");
    let script = temp.path().join("plugin.cjs");
    fs::write(&script, format!("{source}\nKedvioOutputOptimizer().then(async plugin => {{ const output = {{output: 'same line\\n'.repeat(Number(process.argv[2]))}}; await plugin['tool.execute.after']({{tool:'bash'}}, output); process.stdout.write(String(output.output.length)); }});")).unwrap();
    // 10 bytes a line: one run just over 256 KiB, one well under it.
    for (lines, stored) in [(26_215, false), (1_000, true)] {
        let result = Command::new("node")
            .arg(&script)
            .arg(lines.to_string())
            .env("HOME", temp.path())
            .env("KEDVIO_ROOT", &root)
            .output()
            .unwrap();
        assert!(result.status.success());
        let length: usize = String::from_utf8(result.stdout).unwrap().parse().unwrap();
        assert_eq!(length < lines * 10, stored, "{lines} lines");
        assert_eq!(root.join("artifacts").exists(), stored, "{lines} lines");
    }
}

#[test]
fn opencode_starts_a_clean_up_at_most_hourly() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("Skipping optional plugin clean-up check: Node is not installed");
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("state");
    let source = kedvio::clients::opencode::OPENCODE_OPTIMIZER_PLUGIN_JS
        .replace("export const ", "const ")
        .replace("export default KedvioOutputOptimizer;", "");
    let binary = serde_json::to_string(env!("CARGO_BIN_EXE_kedvio")).unwrap();
    let script = temp.path().join("plugin.cjs");
    let spy = r#"
const cp = require("child_process");
const spawn = cp.spawn;
cp.spawn = (bin, args, options) => {
  if (args[0] === "artifacts" && args[1] === "prune") {
    require("fs").appendFileSync(process.env.KEDVIO_ROOT + "/launches", "1");
  }
  return spawn(bin, args, options);
};
"#;
    fs::write(&script, format!("{spy}\nconst KEDVIO_MANAGED_BIN = {binary};\n{source}\nKedvioOutputOptimizer().then(plugin => plugin['tool.execute.after']({{tool:'bash'}}, {{output: 'same line\\n'.repeat(1000)}}));")).unwrap();
    let run = || {
        let status = Command::new("node")
            .arg(&script)
            .env("HOME", temp.path())
            .env("KEDVIO_ROOT", &root)
            .status()
            .unwrap();
        assert!(status.success());
    };
    let stamp = root.join("artifacts.pruned");
    run();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !stamp.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(stamp.exists());
    run();
    assert_eq!(fs::read_to_string(root.join("launches")).unwrap(), "1");
}

/// Someone may delete Kedvio by hand and leave the plugin. Node ends a program over a failed start
/// that nothing listens for, and here that program is OpenCode.
#[test]
fn opencode_survives_a_missing_kedvio() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("Skipping optional plugin check: Node is not installed");
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("state");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("metrics.enabled"), "").unwrap();
    let source = kedvio::clients::opencode::OPENCODE_OPTIMIZER_PLUGIN_JS
        .replace("export const ", "const ")
        .replace("export default KedvioOutputOptimizer;", "");
    let script = temp.path().join("plugin.cjs");
    fs::write(&script, format!("{source}\nconst output = {{output: 'same line\\n'.repeat(1000)}};\nKedvioOutputOptimizer().then(plugin => plugin['tool.execute.after']({{tool:'bash'}}, output));\nsetTimeout(() => console.log(output.output), 200);")).unwrap();
    let output = Command::new("node")
        .arg(&script)
        .env("HOME", temp.path())
        .env("KEDVIO_ROOT", &root)
        .env("KEDVIO_METRICS_BIN", temp.path().join("deleted"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("repeated 1000 times"));
}
