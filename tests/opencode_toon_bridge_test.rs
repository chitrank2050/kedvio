//! The plugin encoder boundary shares the Rust data-preservation contract.
#![allow(clippy::unwrap_used)]
use std::{
    io::Write,
    process::{Command, Stdio},
};
fn encode(input: &[u8]) -> Vec<u8> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("encode-toon")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    output.stdout
}
#[test]
fn unsupported_data_stays_original_instead_of_losing_fields() {
    for input in [
        r#"[{"a":1},{"a":2,"extra":"must stay"}]"#,
        r#"[{"a":{"nested":1}},{"a":{"nested":2}}]"#,
        r#"{"items":[{"a":1},{"a":2}],"metadata":"must stay"}"#,
        r#"[{"a":1,"a":2},{"a":3}]"#,
    ] {
        assert!(encode(input.as_bytes()).is_empty(), "{input}");
    }
    assert!(encode(&vec![b' '; 256 * 1024 + 1]).is_empty());
}
#[test]
fn supported_scalar_table_matches_the_shared_encoder() {
    let input = r#"[{"name":"alpha","enabled":true},{"name":"beta","enabled":false}]"#;
    let expected = kedvio::optimizer::toon::try_encode_toon(input).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&encode(input.as_bytes())).unwrap();
    assert_eq!(value["formatted"], expected.formatted);
    assert_eq!(value["record_count"], 2);
}

#[test]
fn generated_plugin_uses_pinned_core_and_retains_unsupported_json() {
    // Node is an optional managed runtime, not a prerequisite for the portable Rust core.
    match Command::new("node").arg("--version").output() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("Skipping optional generated-plugin integration: Node is not installed");
            return;
        }
        result => {
            assert!(
                result.unwrap().status.success(),
                "Node runtime probe failed"
            );
        }
    }
    let temp = tempfile::Builder::new()
        .prefix("kedvio plugin ")
        .tempdir()
        .unwrap();
    // Debug executables can start slowly under macOS code-signature checks. This
    // integration assertion tests the wire contract; production keeps its short deadline.
    let source = kedvio::clients::opencode::OPENCODE_OPTIMIZER_PLUGIN_JS
        .replace("export const ", "const ")
        .replace("export default KedvioOutputOptimizer;", "")
        .replace("timeout: 250", "timeout: 5000");
    let script = temp.path().join("plugin.cjs");
    std::fs::write(&script, format!("const KEDVIO_MANAGED_BIN = {};\n{}\nKedvioOutputOptimizer().then(async plugin => {{ const output = {{output: process.env.FIXTURE_INPUT}}; await plugin['tool.execute.after']({{tool:'bash'}}, output); process.stdout.write(output.output); }});",
        serde_json::to_string(env!("CARGO_BIN_EXE_kedvio")).unwrap(), source)).unwrap();
    for input in [
        r#"[{"name":"alpha","enabled":true},{"name":"beta","enabled":false}]"#,
        r#"{"items":[{"name":"alpha","enabled":true},{"name":"beta","enabled":false}]}"#,
        r#"[{"a":1},{"a":2,"extra":"must stay"}]"#,
    ] {
        let output = Command::new("node")
            .arg(&script)
            .env("HOME", temp.path())
            .env("KEDVIO_ROOT", temp.path().join("state"))
            .env("FIXTURE_INPUT", input)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let text = String::from_utf8(output.stdout).unwrap();
        if let Some(expected) = kedvio::optimizer::toon::try_encode_toon(input) {
            assert!(
                text.starts_with(&expected.formatted),
                "plugin output: {text:?}; stderr: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        } else {
            assert_eq!(text, input);
        }
    }
    // The saving in the note leaves out the note itself.
    let input = "hit\n".repeat(1000);
    let output = Command::new("node")
        .arg(&script)
        .env("HOME", temp.path())
        .env("KEDVIO_ROOT", temp.path().join("state"))
        .env("FIXTURE_INPUT", &input)
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let saved = (input.len() - text.len()) as f64 / 1024.0;
    assert!(text.contains(&format!("(saved {saved:.1} KB)")), "{text}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let failing = temp.path().join("unavailable core");
        std::fs::write(&failing, "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::set_permissions(&failing, std::fs::Permissions::from_mode(0o700)).unwrap();
        let content = std::fs::read_to_string(&script).unwrap().replace(
            &serde_json::to_string(env!("CARGO_BIN_EXE_kedvio")).unwrap(),
            &serde_json::to_string(&failing).unwrap(),
        );
        std::fs::write(&script, content).unwrap();
        let input = r#"[{"name":"alpha","enabled":true},{"name":"beta","enabled":false}]"#;
        let output = Command::new("node")
            .arg(&script)
            .env("HOME", temp.path())
            .env("KEDVIO_ROOT", temp.path().join("state"))
            .env("FIXTURE_INPUT", input)
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout, input.as_bytes());
    }
}
