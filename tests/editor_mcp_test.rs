//! Editor configuration preserves user syntax and receipt ownership.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use kedvio::{
    catalog::schema::McpEntry,
    clients::{
        ClientAdapter,
        editors::{EditorAdapter, EditorKind},
    },
};
use std::collections::BTreeMap;

fn entry() -> McpEntry {
    McpEntry {
        command: "/absolute/kedvio".into(),
        args: vec![
            "serve".into(),
            "--mcp".into(),
            "--root".into(),
            "/workspace".into(),
        ],
        base_args: vec![],
        env: BTreeMap::new(),
        env_var: None,
    }
}

#[test]
fn editors_preserve_comments_and_unrelated_settings_and_remove_only_owned_entry() {
    for kind in [
        EditorKind::Cursor,
        EditorKind::Windsurf,
        EditorKind::Devin,
        EditorKind::VsCode,
        EditorKind::Antigravity,
    ] {
        let temp = tempfile::tempdir().unwrap();
        let adapter =
            EditorAdapter::new(temp.path().join("home"), temp.path().join("receipts"), kind);
        let path = adapter.managed_files().remove(0);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let section = if kind == EditorKind::VsCode {
            "servers"
        } else {
            "mcpServers"
        };
        let original = format!(
            "{{\n\t// retain exactly\n\t\"inputs\": [],\n\t\"{section}\": {{ \"external\": {{\"command\": \"do-not-touch\"}}, }},\n}}\n"
        );
        std::fs::write(&path, &original).unwrap();
        adapter.write_mcp_entry("kedvio", &entry()).unwrap();
        adapter.verify_mcp_entry("kedvio").unwrap();
        let configured = std::fs::read_to_string(&path).unwrap();
        assert!(configured.contains("\t// retain exactly\n\t\"inputs\": [],"));
        assert!(configured.contains("\"external\": {\"command\": \"do-not-touch\"}"));
        assert_eq!(adapter.read_mcp_entry("kedvio").unwrap(), Some(entry()));
        adapter.write_mcp_entry("kedvio", &entry()).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), configured);
        adapter.remove_mcp_entry("kedvio").unwrap();
        assert!(adapter.read_mcp_entry("kedvio").unwrap().is_none());
        let restored = std::fs::read_to_string(&path).unwrap();
        assert!(restored.contains("// retain exactly") && restored.contains("do-not-touch"));
    }
}

#[test]
fn extra_fields_and_external_entries_are_never_overwritten_or_removed() {
    let temp = tempfile::tempdir().unwrap();
    let adapter = EditorAdapter::new(
        temp.path().join("home"),
        temp.path().join("receipts"),
        EditorKind::VsCode,
    );
    adapter.write_mcp_entry("kedvio", &entry()).unwrap();
    let path = adapter.managed_files().remove(0);
    let raw = std::fs::read_to_string(&path).unwrap().replace(
        "\"type\": \"stdio\"",
        "\"type\": \"stdio\", \"sandboxEnabled\": true",
    );
    std::fs::write(&path, &raw).unwrap();
    assert!(adapter.verify_mcp_entry("kedvio").is_err());
    assert!(adapter.write_mcp_entry("kedvio", &entry()).is_err());
    assert!(adapter.remove_mcp_entry("kedvio").is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), raw);
}

#[test]
fn ambiguous_or_invalid_documents_fail_without_changes() {
    for raw in [
        "[]",
        "{\"servers\":false}",
        "{\"servers\":{},\"servers\":{}}",
        "{\"servers\":{\"x\":{},\"x\":{}}}",
        "{bad}",
    ] {
        let temp = tempfile::tempdir().unwrap();
        let adapter = EditorAdapter::new(
            temp.path().join("home"),
            temp.path().join("receipts"),
            EditorKind::VsCode,
        );
        let path = adapter.managed_files().remove(0);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, raw).unwrap();
        assert!(adapter.write_mcp_entry("kedvio", &entry()).is_err());
        assert_eq!(std::fs::read_to_string(path).unwrap(), raw);
    }
}

#[test]
fn receipts_are_required_and_backups_precede_changes() {
    let temp = tempfile::tempdir().unwrap();
    let receipts = temp.path().join("receipts");
    let adapter = EditorAdapter::new(
        temp.path().join("home"),
        receipts.clone(),
        EditorKind::Cursor,
    );
    let path = adapter.managed_files().remove(0);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let original = "{\"mcpServers\":{},\"other\":123}\n";
    std::fs::write(&path, original).unwrap();
    adapter.write_mcp_entry("kedvio", &entry()).unwrap();
    assert_eq!(
        std::fs::read_to_string(receipts.join("cursor_editor_kedvio.config.bak")).unwrap(),
        original
    );
    let configured = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(receipts.join("cursor_editor_kedvio.json")).unwrap();
    assert!(adapter.remove_mcp_entry("kedvio").is_err());
    assert!(adapter.write_mcp_entry("kedvio", &entry()).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), configured);
}

#[test]
fn unreadable_receipt_fails_before_config_mutation() {
    let temp = tempfile::tempdir().unwrap();
    let receipts = temp.path().join("receipts");
    let adapter = EditorAdapter::new(
        temp.path().join("home"),
        receipts.clone(),
        EditorKind::VsCode,
    );
    let path = adapter.managed_files().remove(0);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let original = "{\"servers\":{},\"inputs\":[]}\n";
    std::fs::write(&path, original).unwrap();
    std::fs::create_dir_all(receipts.join("vscode_editor_kedvio.json")).unwrap();
    assert!(adapter.write_mcp_entry("kedvio", &entry()).is_err());
    assert_eq!(std::fs::read_to_string(path).unwrap(), original);
}

#[test]
fn verified_execution_uses_the_receipt_matched_snapshot() {
    let temp = tempfile::tempdir().unwrap();
    let adapter = EditorAdapter::new(
        temp.path().join("home"),
        temp.path().join("receipts"),
        EditorKind::Cursor,
    );
    adapter.write_mcp_entry("kedvio", &entry()).unwrap();
    let approved = adapter.verified_entry("kedvio").unwrap();
    let path = adapter.managed_files().remove(0);
    let altered = std::fs::read_to_string(&path)
        .unwrap()
        .replace("/absolute/kedvio", "/never-execute");
    std::fs::write(path, altered).unwrap();
    assert_eq!(approved, entry());
    assert!(adapter.verified_entry("kedvio").is_err());
}

#[test]
fn antigravity_uses_current_global_config_without_adopting_legacy_entries() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let legacy = home.join(".gemini/antigravity/mcp_config.json");
    std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    let original = r#"{"mcpServers":{"kedvio":{"command":"custom-command"}}}"#;
    std::fs::write(&legacy, original).unwrap();
    let adapter = EditorAdapter::new(
        home.clone(),
        temp.path().join("receipts"),
        EditorKind::Antigravity,
    );
    assert_eq!(
        adapter.managed_files(),
        vec![home.join(".gemini/config/mcp_config.json")]
    );
    adapter.write_mcp_entry("kedvio", &entry()).unwrap();
    adapter.verify_mcp_entry("kedvio").unwrap();
    adapter.remove_mcp_entry("kedvio").unwrap();
    assert_eq!(std::fs::read_to_string(legacy).unwrap(), original);
}
