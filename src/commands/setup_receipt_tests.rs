//! Shared installer receipt transactions preserve ownership across selected clients.
#![allow(clippy::unwrap_used)]
use super::*;
use crate::state::receipt::{ClientChange, RECEIPT_SCHEMA_VERSION};
use std::path::PathBuf;
use std::{collections::BTreeMap, fs};

fn receipt(client: &str, command: &str) -> Receipt {
    Receipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        tool: "context7".into(),
        version: "4.9.15".into(),
        checksum: "npm:@upstash/context7-mcp@4.9.15".into(),
        installed_at: "2026-11-13T00:00:00Z".into(),
        paths: vec![PathBuf::from("owned-tool")],
        clients: BTreeMap::from([(
            client.into(),
            ClientChange {
                entry_type: "mcp".into(),
                entry_name: "context7".into(),
                entry_content: serde_json::json!({"command":command}),
            },
        )]),
        extra: BTreeMap::new(),
    }
}

fn fixture() -> (tempfile::TempDir, KedvioPaths) {
    let temp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    paths.ensure_dirs().unwrap();
    (temp, paths)
}

#[tokio::test]
async fn sequential_selected_clients_retain_registration_guidance_and_recovery_ownership() {
    let (_temp, paths) = fixture();
    let mut first = receipt("claude", "original-claude");
    first.extra.insert(
        "guidance_backup".into(),
        serde_json::json!("private-claude-skill.backup"),
    );
    install_preserving_receipt(&paths, "context7", "4.9.15", async {
        first.save(&paths.receipts)?;
        Ok(())
    })
    .await
    .unwrap();
    let mut second = receipt("codex", "new-codex");
    second.paths.push(PathBuf::from("codex-owned-hook"));
    install_preserving_receipt(&paths, "context7", "4.9.15", async {
        second.save(&paths.receipts)?;
        Ok(())
    })
    .await
    .unwrap();
    let retained = Receipt::load(&paths.receipts, "context7", "4.9.15").unwrap();
    assert_eq!(retained.clients["claude"], first.clients["claude"]);
    assert_eq!(retained.clients["codex"], second.clients["codex"]);
    assert_eq!(
        retained.extra["guidance_backup"],
        first.extra["guidance_backup"]
    );
    assert!(retained.paths.contains(&PathBuf::from("codex-owned-hook")));
    assert!(
        fs::read_dir(paths.backups.join("setup-receipts"))
            .unwrap()
            .next()
            .is_some()
    );
}

#[tokio::test]
async fn successful_selected_client_replaces_prior_alias_and_preserves_other_clients() {
    let (_temp, paths) = fixture();
    let mut old = receipt("claude_code", "old-command");
    old.clients.extend(receipt("codex", "keep-codex").clients);
    old.save(&paths.receipts).unwrap();
    let current = receipt("claude", "selected-command");
    install_preserving_receipt(&paths, "context7", "4.9.15", async {
        current.save(&paths.receipts)?;
        Ok(())
    })
    .await
    .unwrap();
    let result = Receipt::load(&paths.receipts, "context7", "4.9.15").unwrap();
    assert_eq!(result.clients["claude"], current.clients["claude"]);
    assert!(!result.clients.contains_key("claude_code"));
    assert_eq!(result.clients["codex"], old.clients["codex"]);
}

#[tokio::test]
async fn failed_installer_restores_prior_receipt_and_keeps_partial_evidence() {
    let (_temp, paths) = fixture();
    let path = receipt("claude", "keep").save(&paths.receipts).unwrap();
    let before = fs::read(&path).unwrap();
    let error = install_preserving_receipt(&paths, "context7", "4.9.15", async {
        receipt("codex", "unverified").save(&paths.receipts)?;
        Err(KedvioError::Other("fixture failure".into()))
    })
    .await
    .unwrap_err();
    assert!(error.to_string().contains("fixture failure"));
    assert_eq!(fs::read(&path).unwrap(), before);
    let evidence: Vec<_> = fs::read_dir(paths.backups.join("setup-receipts"))
        .unwrap()
        .map(|entry| fs::read(entry.unwrap().path()).unwrap())
        .collect();
    assert!(evidence.iter().any(|bytes| {
        bytes
            .windows(b"unverified".len())
            .any(|part| part == b"unverified")
    }));
}

#[tokio::test]
async fn changed_checksum_does_not_adopt_prior_clients_or_replace_old_evidence() {
    let (_temp, paths) = fixture();
    let path = receipt("claude", "keep").save(&paths.receipts).unwrap();
    let before = fs::read(&path).unwrap();
    let mut different = receipt("codex", "different-source");
    different.checksum = "npm:different-source@4.9.15".into();
    assert!(
        install_preserving_receipt(&paths, "context7", "4.9.15", async {
            different.save(&paths.receipts)?;
            Ok(())
        })
        .await
        .is_err()
    );
    assert_eq!(fs::read(path).unwrap(), before);
}

#[tokio::test]
async fn invalid_existing_receipt_rejects_before_any_installer_mutation() {
    let (_temp, paths) = fixture();
    for field in ["schema", "tool", "version", "corrupt"] {
        let mut old = receipt("claude", "keep");
        match field {
            "schema" => old.schema_version += 1,
            "tool" => old.tool = "other".into(),
            "version" => old.version = "9.9.9".into(),
            _ => {}
        }
        let path = paths.receipts.join("context7-4_9_15.json");
        fs::write(
            &path,
            if field == "corrupt" {
                b"invalid-json".to_vec()
            } else {
                serde_json::to_vec(&old).unwrap()
            },
        )
        .unwrap();
        let before = fs::read(&path).unwrap();
        let mut ran = false;
        assert!(
            install_preserving_receipt(&paths, "context7", "4.9.15", async {
                ran = true;
                Ok(())
            })
            .await
            .is_err()
        );
        assert!(!ran);
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}

#[tokio::test]
async fn explicit_removal_never_resurrects_a_retained_client() {
    let (_temp, paths) = fixture();
    receipt("claude", "remove-this")
        .save(&paths.receipts)
        .unwrap();
    install_preserving_receipt(&paths, "context7", "4.9.15", async {
        receipt("codex", "keep-this").save(&paths.receipts)?;
        Ok(())
    })
    .await
    .unwrap();
    let mut reduced = Receipt::load(&paths.receipts, "context7", "4.9.15").unwrap();
    reduced.clients.remove("claude");
    reduced.save(&paths.receipts).unwrap();
    assert!(
        !Receipt::load(&paths.receipts, "context7", "4.9.15")
            .unwrap()
            .clients
            .contains_key("claude")
    );
    Receipt::remove(&paths.receipts, "context7", "4.9.15").unwrap();
    assert!(
        install_preserving_receipt(&paths, "context7", "4.9.15", async {
            Err(KedvioError::Other("failed fresh install".into()))
        })
        .await
        .is_err()
    );
    assert!(Receipt::load(&paths.receipts, "context7", "4.9.15").is_err());
}

#[tokio::test]
async fn failed_fresh_installer_keeps_evidence_without_adopting_unverified_clients() {
    let (_temp, paths) = fixture();
    assert!(
        install_preserving_receipt(&paths, "context7", "4.9.15", async {
            receipt("codex", "partial-unverified").save(&paths.receipts)?;
            Err(KedvioError::Other("fixture partial failure".into()))
        })
        .await
        .is_err()
    );
    assert!(Receipt::load(&paths.receipts, "context7", "4.9.15").is_err());
    let evidence = fs::read_dir(paths.backups.join("setup-receipts"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let preserved: Receipt = serde_json::from_slice(&fs::read(evidence).unwrap()).unwrap();
    assert_eq!(
        preserved.clients["codex"].entry_content["command"],
        "partial-unverified"
    );
}

#[test]
fn verification_uses_only_the_installed_version() {
    let (_temp, paths) = fixture();
    let mut old = receipt("claude", "old");
    old.version = "4.9.14".into();
    old.save(&paths.receipts).unwrap();
    let verify = || verify_receipt(&paths, "context7", "Context7", "4.9.15");
    assert!(!verify().verified);
    assert!(verify().integration_summary.contains("Missing receipt"));
    let path = receipt("codex", "new").save(&paths.receipts).unwrap();
    assert!(verify().verified);
    assert_eq!(verify().integration_summary, "mcp(codex)");
    fs::write(path, "{").unwrap();
    assert!(!verify().verified);
    assert!(verify().integration_summary.contains("Could not verify"));
}
