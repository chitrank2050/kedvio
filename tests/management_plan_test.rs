//! Reviewed management applies only the exact current core-owned plan.

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use kedvio::core::paths::KedvioPaths;
use kedvio::management::{
    apply::apply,
    plan::{ManagedClient, ManagementRequest, plan},
};

#[test]
fn reviewed_optimizer_enable_is_shared_and_replay_is_idempotent() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    std::fs::create_dir(&home).unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let preview = plan(
        &paths,
        &home,
        ManagementRequest::EnableOptimizer {
            client: ManagedClient::Codex,
        },
    )
    .unwrap();
    assert!(!home.join(".codex/AGENTS.md").exists());
    assert_eq!(preview.schema, 1);
    assert!(!preview.effects.is_empty());
    let first = apply(&paths, &home, &preview.id).unwrap();
    assert_eq!(first.status, "completed");
    let before = std::fs::read(home.join(".codex/AGENTS.md")).unwrap();
    let again = apply(&paths, &home, &preview.id).unwrap();
    assert_eq!(again.id, first.id);
    assert_eq!(again.status, "completed");
    assert_eq!(
        std::fs::read(home.join(".codex/AGENTS.md")).unwrap(),
        before
    );
    assert!(!paths.metrics.with_extension("enabled").exists());
}

#[test]
fn changes_after_preview_are_preserved_and_require_a_new_plan() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".codex")).unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    std::fs::write(home.join(".codex/AGENTS.md"), "original user instructions").unwrap();
    let preview = plan(
        &paths,
        &home,
        ManagementRequest::EnableOptimizer {
            client: ManagedClient::Codex,
        },
    )
    .unwrap();
    let edited = "new user instructions with synthetic-private-value";
    std::fs::write(home.join(".codex/AGENTS.md"), edited).unwrap();
    let error = apply(&paths, &home, &preview.id).unwrap_err().to_string();
    assert!(error.contains("stale_plan"));
    assert!(!error.contains("synthetic-private-value"));
    assert!(
        !serde_json::to_string(&preview)
            .unwrap()
            .contains("synthetic-private-value")
    );
    assert_eq!(
        std::fs::read_to_string(home.join(".codex/AGENTS.md")).unwrap(),
        edited
    );
    assert!(!paths.optimizer_enabled.exists());
}

#[test]
fn tampered_private_plan_cannot_change_reviewed_client() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    std::fs::create_dir(&home).unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let preview = plan(
        &paths,
        &home,
        ManagementRequest::EnableOptimizer {
            client: ManagedClient::Codex,
        },
    )
    .unwrap();
    let path = paths
        .root
        .join("management/plans")
        .join(format!("{}.json", preview.id));
    let mut envelope: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let body = envelope["data"]
        .as_str()
        .unwrap()
        .replace("codex", "opencode");
    envelope["data"] = body.into();
    std::fs::write(&path, serde_json::to_vec(&envelope).unwrap()).unwrap();
    assert!(
        apply(&paths, &home, &preview.id)
            .unwrap_err()
            .to_string()
            .contains("invalid_plan")
    );
    assert!(!home.join(".codex").exists());
    assert!(!home.join(".config").exists());
    assert!(!paths.optimizer_enabled.exists());
}

#[test]
fn cancellation_before_apply_prevents_mutation_and_completed_replay_preserves_later_edits() {
    use kedvio::management::apply::{cancel, operation};
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    std::fs::create_dir(&home).unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let request = ManagementRequest::EnableOptimizer {
        client: ManagedClient::Codex,
    };
    let first = plan(&paths, &home, request.clone()).unwrap();
    assert_eq!(
        operation(&paths, &home, &first.id).unwrap().status,
        "pending"
    );
    assert_eq!(
        cancel(&paths, &home, &first.id).unwrap().status,
        "cancelled"
    );
    assert_eq!(apply(&paths, &home, &first.id).unwrap().status, "cancelled");
    assert!(!home.join(".codex/AGENTS.md").exists());
    let next = plan(&paths, &home, request).unwrap();
    assert_eq!(apply(&paths, &home, &next.id).unwrap().status, "completed");
    std::fs::write(home.join(".codex/AGENTS.md"), "later user edit").unwrap();
    assert_eq!(apply(&paths, &home, &next.id).unwrap().status, "completed");
    assert_eq!(
        std::fs::read_to_string(home.join(".codex/AGENTS.md")).unwrap(),
        "later user edit"
    );
    assert_eq!(cancel(&paths, &home, &next.id).unwrap().status, "completed");
}

#[test]
fn wrong_home_lock_contention_and_path_traversal_do_not_apply() {
    use kedvio::state::lock::StateLock;
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let other = temp.path().join("other");
    std::fs::create_dir(&home).unwrap();
    std::fs::create_dir(&other).unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let preview = plan(
        &paths,
        &home,
        ManagementRequest::EnableOptimizer {
            client: ManagedClient::Codex,
        },
    )
    .unwrap();
    assert!(
        apply(&paths, &other, &preview.id)
            .unwrap_err()
            .to_string()
            .contains("stale_plan")
    );
    assert!(apply(&paths, &home, "../../foreign").is_err());
    let _lock = StateLock::acquire(&paths.lock).unwrap();
    assert!(
        apply(&paths, &home, &preview.id)
            .unwrap_err()
            .to_string()
            .contains("busy")
    );
    assert!(!home.join(".codex").exists());
}

#[test]
fn terminal_plan_apply_and_inspection_use_the_same_core_state() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    std::fs::create_dir(&home).unwrap();
    let root = temp.path().join("state");
    let run = |args: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .args(args)
            .env("HOME", &home)
            .env("KEDVIO_ROOT", &root)
            .output()
            .unwrap()
    };
    let preview = run(&[
        "manage",
        "plan",
        "--action",
        "enable-optimizer",
        "--client",
        "codex",
        "--json",
    ]);
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    let preview: serde_json::Value = serde_json::from_slice(&preview.stdout).unwrap();
    assert!(!home.join(".codex/AGENTS.md").exists());
    let id = preview["id"].as_str().unwrap();
    let result = run(&["manage", "apply", "--id", id, "--json"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&result.stdout).unwrap()["status"],
        "completed"
    );
    let report = run(&["inspect", "--json"]);
    let report: serde_json::Value = serde_json::from_slice(&report.stdout).unwrap();
    assert_eq!(report["management_schema"], 1);
    assert_eq!(report["integrations"][1]["status"], "configured");
    assert!(!root.join("metrics.enabled").exists());
}

#[test]
fn preview_names_the_action_and_changes_to_other_mechanisms_invalidate_it() {
    use kedvio::clients::ClientAdapter;
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    std::fs::create_dir(&home).unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let request = ManagementRequest::EnableOptimizer {
        client: ManagedClient::Codex,
    };
    let preview = plan(&paths, &home, request).unwrap();
    let json = serde_json::to_value(&preview).unwrap();
    assert_eq!(json["request"]["action"], "enable-optimizer");
    assert_eq!(json["request"]["client"], "codex");
    let adapter = kedvio::clients::OpenCodeAdapter::new(home.clone(), paths.receipts.clone());
    adapter
        .install_plugin(&kedvio::commands::optimize::opencode_optimizer_plugin_addon())
        .unwrap();
    assert!(
        apply(&paths, &home, &preview.id)
            .unwrap_err()
            .to_string()
            .contains("stale_plan")
    );
    assert!(!home.join(".codex/AGENTS.md").exists());
}

#[test]
fn management_storage_links_do_not_redirect_writes_and_backups_are_private() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".codex")).unwrap();
    let root = temp.path().join("state");
    std::fs::create_dir(&root).unwrap();
    let foreign = temp.path().join("foreign");
    std::fs::create_dir(&foreign).unwrap();
    symlink(&foreign, root.join("management")).unwrap();
    let paths = KedvioPaths::from_root(root.clone());
    let request = ManagementRequest::EnableOptimizer {
        client: ManagedClient::Codex,
    };
    assert!(plan(&paths, &home, request.clone()).is_err());
    assert_eq!(std::fs::read_dir(&foreign).unwrap().count(), 0);
    std::fs::remove_file(root.join("management")).unwrap();
    std::fs::write(
        home.join(".codex/AGENTS.md"),
        "private existing user configuration",
    )
    .unwrap();
    let preview = plan(&paths, &home, request).unwrap();
    apply(&paths, &home, &preview.id).unwrap();
    let dir = root.join("management/backups");
    assert_eq!(
        std::fs::metadata(&dir).unwrap().permissions().mode() & 0o077,
        0
    );
    let backups: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert!(!backups.is_empty());
    assert!(
        backups
            .iter()
            .all(|p| std::fs::metadata(p).unwrap().permissions().mode() & 0o077 == 0)
    );
    assert!(
        backups
            .iter()
            .any(|p| std::fs::read_to_string(p).unwrap() == "private existing user configuration")
    );
}

#[test]
fn owned_legacy_plugin_can_be_reviewed_and_rebound_without_accepting_user_edits() {
    use kedvio::management::{inspect::inspect, models::ConfigurationStatus};
    use kedvio::{
        clients::OpenCodeAdapter,
        commands::optimize::{enable_opencode_with, opencode_optimizer_plugin_addon},
    };
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    std::fs::create_dir(&home).unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let adapter = OpenCodeAdapter::new(home.clone(), paths.receipts.clone());
    enable_opencode_with(&paths, &adapter, &opencode_optimizer_plugin_addon()).unwrap();
    assert_eq!(
        inspect(&paths, &home).unwrap().integrations[2].status,
        ConfigurationStatus::Drifted
    );
    let preview = plan(
        &paths,
        &home,
        ManagementRequest::EnableOptimizer {
            client: ManagedClient::Opencode,
        },
    )
    .unwrap();
    assert_eq!(
        apply(&paths, &home, &preview.id).unwrap().status,
        "completed"
    );
    assert_eq!(
        inspect(&paths, &home).unwrap().integrations[2].status,
        ConfigurationStatus::Configured
    );
    std::fs::write(
        adapter.plugin_path("kedvio-output-optimizer"),
        "// custom user edit",
    )
    .unwrap();
    assert!(
        plan(
            &paths,
            &home,
            ManagementRequest::EnableOptimizer {
                client: ManagedClient::Opencode
            }
        )
        .is_err()
    );
}

#[test]
fn machine_errors_are_typed_and_do_not_expose_config_contents() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    std::fs::create_dir(&home).unwrap();
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .args(["manage", "apply", "--id", "not-a-plan", "--json"])
        .env("HOME", &home)
        .env("KEDVIO_ROOT", temp.path().join("state"))
        .output()
        .unwrap();
    assert!(!result.status.success());
    let reply: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(reply["schema"], 1);
    assert_eq!(reply["error"]["code"], "invalid_plan");
    assert!(result.stderr.is_empty());
}

#[test]
fn authenticated_expired_plan_is_rejected_and_history_stays_passive() {
    use hmac::{KeyInit, Mac};
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    std::fs::create_dir(&home).unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let review = plan(
        &paths,
        &home,
        ManagementRequest::EnableOptimizer {
            client: ManagedClient::Codex,
        },
    )
    .unwrap();
    let path = paths
        .root
        .join("management/plans")
        .join(format!("{}.json", review.id));
    let mut envelope: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let mut data: serde_json::Value =
        serde_json::from_str(envelope["data"].as_str().unwrap()).unwrap();
    data["expires"] = serde_json::json!(1);
    let data = serde_json::to_string(&data).unwrap();
    let key = std::fs::read(paths.root.join("management/key")).unwrap();
    let mut mac = hmac::Hmac::<sha2::Sha256>::new_from_slice(&key).unwrap();
    mac.update(b"plans");
    mac.update(review.id.as_bytes());
    mac.update(data.as_bytes());
    envelope["data"] = serde_json::json!(data);
    envelope["mac"] = serde_json::json!(hex::encode(mac.finalize().into_bytes()));
    std::fs::write(path, serde_json::to_vec(&envelope).unwrap()).unwrap();
    assert!(
        apply(&paths, &home, &review.id)
            .unwrap_err()
            .to_string()
            .contains("expired_plan")
    );
    assert!(!home.join(".codex/AGENTS.md").exists());
    let review = plan(
        &paths,
        &home,
        ManagementRequest::EnableOptimizer {
            client: ManagedClient::Codex,
        },
    )
    .unwrap();
    apply(&paths, &home, &review.id).unwrap();
    let report = kedvio::management::inspect::inspect(&paths, &home).unwrap();
    let history = report.operations.unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].id, review.id);
    assert_eq!(history[0].status, "completed");
    let before = std::fs::read_dir(paths.root.join("management"))
        .unwrap()
        .count();
    kedvio::management::inspect::inspect(&paths, &home).unwrap();
    assert_eq!(
        std::fs::read_dir(paths.root.join("management"))
            .unwrap()
            .count(),
        before
    );
}
