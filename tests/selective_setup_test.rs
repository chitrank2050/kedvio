//! Explicit managed-tool selection and confirmation protect setup mutations.
#![allow(clippy::unwrap_used)]
use serde_json::Value;
use std::{fs, path::Path, process::Output};

fn command(home: &Path, root: &Path, args: &[&str]) -> Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .env("HOME", home)
        .env("KEDVIO_ROOT", root)
        .args(args)
        .output()
        .unwrap()
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn selected_dry_run_only_plans_required_tools_and_runtimes() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let root = temp.path().join("state");
    fs::create_dir_all(&home).unwrap();
    let output = command(
        &home,
        &root,
        &[
            "setup",
            "--tools",
            "context7,context7",
            "--tools",
            "rtk",
            "--client",
            "codex",
            "--dry-run",
            "--json",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: Value = serde_json::from_slice(&output.stdout).unwrap();
    let names: Vec<_> = plan["tool_steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| step["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Context7", "RTK"]);
    assert_eq!(plan["runtime_steps"].as_array().unwrap().len(), 1);
    assert!(
        plan["runtime_steps"][0]["name"]
            .as_str()
            .unwrap()
            .contains("Node")
    );
    assert!(!root.exists());
}

#[test]
fn setup_requires_explicit_selection_and_json_confirmation() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let root = temp.path().join("state");
    fs::create_dir_all(&home).unwrap();
    for args in [
        vec!["setup", "--yes", "--json"],
        vec!["setup", "--tools", "context7", "--json"],
        vec!["setup", "--tools", "context7", "--compact", "--json"],
    ] {
        let output = command(&home, &root, &args);
        assert!(!output.status.success());
        assert!(!root.exists());
    }
}

#[test]
fn setup_rejects_unknown_conflicting_and_incompatible_selections() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let root = temp.path().join("state");
    fs::create_dir_all(&home).unwrap();
    for args in [
        vec!["setup", "--tools", "unknown", "--dry-run"],
        vec![
            "setup",
            "--tools",
            "rtk",
            "--preset",
            "recommended",
            "--dry-run",
        ],
        vec![
            "setup",
            "--tools",
            "ponytail",
            "--client",
            "opencode",
            "--dry-run",
        ],
    ] {
        assert!(!command(&home, &root, &args).status.success());
        assert!(!root.exists());
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn recommended_is_an_explicit_compatible_bundle() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let root = temp.path().join("state");
    fs::create_dir_all(&home).unwrap();
    let output = command(
        &home,
        &root,
        &[
            "setup",
            "--preset",
            "recommended",
            "--client",
            "opencode",
            "--dry-run",
            "--json",
        ],
    );
    assert!(output.status.success());
    let plan: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(plan["tool_steps"].as_array().unwrap().len(), 4);
    assert!(!root.exists());
}

#[cfg(unix)]
#[test]
fn reviewed_setup_requires_selection_before_creating_state() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let root = temp.path().join("state");
    fs::create_dir_all(&home).unwrap();
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "plan",
            "--action",
            "setup-client",
            "--client",
            "codex",
            "--json",
        ],
    );
    assert!(!output.status.success());
    let error: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(error["error"]["code"], "tool_selection_required");
    assert!(!root.exists());
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn empty_plan_dry_run_and_missing_confirmation_preserve_configuration() {
    use kedvio::{
        core::paths::KedvioPaths,
        state::receipt::{RECEIPT_SCHEMA_VERSION, Receipt},
    };
    use std::collections::BTreeMap;
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let root = temp.path().join("state");
    fs::create_dir_all(home.join(".codex")).unwrap();
    let config = home.join(".codex/config.toml");
    let original = "# user configuration\n[mcp_servers.context7]\ncommand = 'user-command'\n";
    fs::write(&config, original).unwrap();
    let paths = KedvioPaths::from_root(root.clone());
    fs::create_dir_all(&paths.receipts).unwrap();
    Receipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        tool: "context7".into(),
        version: "4.9.15".into(),
        checksum: "sha256:fixture".into(),
        installed_at: "2026-11-12T00:00:00Z".into(),
        paths: vec![],
        clients: BTreeMap::new(),
        extra: BTreeMap::new(),
    }
    .save(&paths.receipts)
    .unwrap();
    let dry = command(
        &home,
        &root,
        &[
            "setup",
            "--tools",
            "context7",
            "--compact",
            "--dry-run",
            "--json",
        ],
    );
    assert!(dry.status.success());
    let plan: Value = serde_json::from_slice(&dry.stdout).unwrap();
    assert!(plan["tool_steps"].as_array().unwrap().is_empty());
    let apply = command(
        &home,
        &root,
        &["setup", "--tools", "context7", "--compact", "--json"],
    );
    assert!(!apply.status.success());
    assert_eq!(fs::read_to_string(&config).unwrap(), original);
    assert!(!home.join(".agents/skills/context7-mcp/SKILL.md").exists());
    assert!(!paths.lock.exists());
    assert!(!paths.backups.exists());
    assert!(!paths.tools.exists());
}

#[cfg(unix)]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn reviewed_subset_avoids_unselected_native_plugin_prerequisite() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let root = temp.path().join("state");
    fs::create_dir_all(home.join(".codex")).unwrap();
    fs::write(home.join(".codex/config.toml"), "# preserved\n").unwrap();
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "plan",
            "--action",
            "setup-client",
            "--client",
            "codex",
            "--tools",
            "context7",
            "--json",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let plan: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(!plan.to_string().contains("plugin-store"));
    assert!(!root.join("runtimes").exists());
    assert_eq!(
        fs::read_to_string(home.join(".codex/config.toml")).unwrap(),
        "# preserved\n"
    );
}

#[cfg(unix)]
#[test]
fn previews_and_rejected_setup_do_not_launch_client_version_commands() {
    use std::os::unix::fs::PermissionsExt;
    for args in [
        vec!["setup", "--tools", "rtk", "--client", "codex", "--json"],
        vec![
            "setup",
            "--tools",
            "rtk",
            "--client",
            "codex",
            "--dry-run",
            "--json",
        ],
        vec!["plan", "--client", "codex", "--json"],
        vec!["plan", "--json"],
    ] {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        let bin = temp.path().join("bin");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&bin).unwrap();
        for client in ["claude", "codex", "opencode"] {
            let path = bin.join(client);
            fs::write(
                &path,
                format!("#!/bin/sh\n/bin/mkdir -p \"$HOME/.probe/{client}\"\nprintf '1.2.3\\n'\n"),
            )
            .unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .env("HOME", &home)
            .env("KEDVIO_ROOT", home.join("state"))
            .env("PATH", &bin)
            .args(&args)
            .output()
            .unwrap();
        assert_eq!(
            output.status.success(),
            args[0] == "plan"
                || (cfg!(all(target_os = "macos", target_arch = "aarch64"))
                    && args.contains(&"--dry-run"))
        );
        assert_eq!(
            fs::read_dir(&home).unwrap().count(),
            0,
            "{args:?} changed HOME"
        );
    }
}

#[cfg(unix)]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn confirmed_setup_probes_only_selected_client_and_reports_actual_version() {
    use kedvio::{
        core::paths::KedvioPaths,
        state::receipt::{ClientChange, RECEIPT_SCHEMA_VERSION, Receipt},
    };
    use std::{collections::BTreeMap, os::unix::fs::PermissionsExt};
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let bin = temp.path().join("bin");
    let paths = KedvioPaths::from_root(home.join("state"));
    fs::create_dir_all(&paths.receipts).unwrap();
    fs::create_dir_all(&bin).unwrap();
    for client in ["claude", "codex", "opencode"] {
        let path = bin.join(client);
        fs::write(
            &path,
            format!(
                "#!/bin/sh\n/bin/mkdir -p \"$HOME/.probe/{client}\"\nprintf '{client} 1.2.3\\n'\n"
            ),
        )
        .unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    Receipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        tool: "rtk".into(),
        version: "1.4.0".into(),
        checksum: "sha256:fixture".into(),
        installed_at: "2026-11-12T00:00:00Z".into(),
        paths: vec![],
        clients: BTreeMap::from([(
            "codex".into(),
            ClientChange {
                entry_type: "hook".into(),
                entry_name: "fixture".into(),
                entry_content: Value::Null,
            },
        )]),
        extra: BTreeMap::new(),
    }
    .save(&paths.receipts)
    .unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .env("HOME", &home)
        .env("KEDVIO_ROOT", &paths.root)
        .env("PATH", &bin)
        .args([
            "setup", "--tools", "rtk", "--client", "codex", "--yes", "--json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["plan"]["clients"][0]["version"], "1.2.3");
    assert!(home.join(".probe/codex").is_dir());
    assert!(!home.join(".probe/claude").exists());
    assert!(!home.join(".probe/opencode").exists());
}
