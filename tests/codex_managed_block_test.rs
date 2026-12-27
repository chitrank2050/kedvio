//! Regression tests for Kedvio's managed block in Codex `AGENTS.md`: nested or doubled
//! optimizer guidance must collapse on enable and disappear on disable and uninstall, while
//! the user's own content around it survives byte for byte.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};

use kedvio::clients::instructions::update_tool_instructions;
use kedvio::clients::shell::ShellManager;
use kedvio::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use kedvio::commands::optimize::{CODEX_OPTIMIZER_INSTRUCTIONS, enable_codex_with};
use kedvio::commands::uninstall;
use kedvio::core::paths::KedvioPaths;
use tempfile::TempDir;

/// A real `AGENTS.md` that 0.4.13 left behind: the optimizer guidance appears loose inside the
/// managed block and again inside a nested named section, followed by user content.
const NESTED: &str = include_str!("fixtures/codex/agents_nested_optimizer.md");

/// The user's content after the managed block, which must survive untouched.
fn user_content() -> &'static str {
    let marker = "<!-- END KEDVIO MANAGED -->\n\n";
    &NESTED[NESTED.find(marker).unwrap() + marker.len()..]
}

fn section() -> String {
    format!(
        "<!-- BEGIN KEDVIO TOOL optimizer -->\n{CODEX_OPTIMIZER_INSTRUCTIONS}\n<!-- END KEDVIO TOOL optimizer -->"
    )
}

/// Two whole managed blocks, each carrying the optimizer section, with user text between.
fn doubled() -> String {
    let block = format!(
        "<!-- BEGIN KEDVIO MANAGED -->\n{}\n<!-- END KEDVIO MANAGED -->",
        section()
    );
    format!("# My rules\n\nKeep answers short.\n\n{block}\n\n## Notes\n\nUser note.\n\n{block}\n")
}

struct Harness {
    _temp: TempDir,
    home: PathBuf,
    paths: KedvioPaths,
    codex: CodexAdapter,
}

impl Harness {
    fn new(agents: &str) -> Self {
        let temp = TempDir::new().unwrap();
        let home = temp.path().join("home");
        let paths = KedvioPaths::from_root(temp.path().join("kedvio"));
        paths.ensure_dirs().unwrap();
        let codex = CodexAdapter::new(home.clone(), paths.receipts.clone());
        let harness = Self {
            _temp: temp,
            home,
            paths,
            codex,
        };
        fs::create_dir_all(harness.agents().parent().unwrap()).unwrap();
        fs::write(harness.agents(), agents).unwrap();
        harness
    }

    fn agents(&self) -> PathBuf {
        self.home.join(".codex/AGENTS.md")
    }

    fn read(&self) -> String {
        fs::read_to_string(self.agents()).unwrap()
    }
}

fn assert_no_kedvio_markers(text: &str) {
    assert!(
        !text.contains("KEDVIO"),
        "Kedvio markers left behind:\n{text}"
    );
    assert!(
        !text.contains(CODEX_OPTIMIZER_INSTRUCTIONS.lines().next().unwrap()),
        "optimizer guidance left behind:\n{text}"
    );
}

fn count(text: &str, needle: &str) -> usize {
    text.matches(needle).count()
}

#[test]
fn removing_nested_guidance_leaves_only_user_content() {
    let harness = Harness::new(NESTED);
    harness
        .codex
        .remove_tool_instructions("optimizer", CODEX_OPTIMIZER_INSTRUCTIONS)
        .unwrap();
    let after = harness.read();
    assert_no_kedvio_markers(&after);
    assert_eq!(after, user_content());
}

#[test]
fn removing_doubled_blocks_keeps_surrounding_content_tidy() {
    let harness = Harness::new(&doubled());
    harness
        .codex
        .remove_tool_instructions("optimizer", CODEX_OPTIMIZER_INSTRUCTIONS)
        .unwrap();
    assert_eq!(
        harness.read(),
        "# My rules\n\nKeep answers short.\n\n## Notes\n\nUser note.\n"
    );
}

#[test]
fn enabling_over_nested_guidance_collapses_to_one_section_and_stays_put() {
    let harness = Harness::new(NESTED);
    enable_codex_with(&harness.paths, &harness.codex).unwrap();
    let once = harness.read();
    assert_eq!(count(&once, "<!-- BEGIN KEDVIO MANAGED -->"), 1);
    assert_eq!(count(&once, "<!-- BEGIN KEDVIO TOOL optimizer -->"), 1);
    assert_eq!(count(&once, CODEX_OPTIMIZER_INSTRUCTIONS), 1);
    assert!(once.ends_with(user_content()));
    assert!(!once.contains("\n\n\n"), "stray blank lines:\n{once}");

    enable_codex_with(&harness.paths, &harness.codex).unwrap();
    assert_eq!(harness.read(), once, "enable must be idempotent");
}

#[test]
fn enabling_over_doubled_blocks_merges_them() {
    let harness = Harness::new(&doubled());
    enable_codex_with(&harness.paths, &harness.codex).unwrap();
    let once = harness.read();
    assert_eq!(count(&once, "<!-- BEGIN KEDVIO MANAGED -->"), 1);
    assert_eq!(count(&once, CODEX_OPTIMIZER_INSTRUCTIONS), 1);
    assert!(once.contains("Keep answers short.") && once.contains("User note."));

    enable_codex_with(&harness.paths, &harness.codex).unwrap();
    assert_eq!(harness.read(), once);
}

#[test]
fn enabling_beside_legacy_guidance_and_another_tool_does_not_double() {
    let body = format!(
        "{CODEX_OPTIMIZER_INSTRUCTIONS}\n\n<!-- BEGIN KEDVIO TOOL rtk -->\nRTK fixture\n<!-- END KEDVIO TOOL rtk -->"
    );
    let updated =
        update_tool_instructions(&body, "optimizer", CODEX_OPTIMIZER_INSTRUCTIONS, false).unwrap();
    assert_eq!(count(&updated, CODEX_OPTIMIZER_INSTRUCTIONS), 1);
    assert!(updated.contains("RTK fixture"));
    assert_eq!(
        update_tool_instructions(&updated, "optimizer", CODEX_OPTIMIZER_INSTRUCTIONS, false)
            .unwrap(),
        updated
    );
    let removed =
        update_tool_instructions(&updated, "optimizer", CODEX_OPTIMIZER_INSTRUCTIONS, true)
            .unwrap();
    assert_eq!(
        removed,
        "<!-- BEGIN KEDVIO TOOL rtk -->\nRTK fixture\n<!-- END KEDVIO TOOL rtk -->"
    );
}

#[test]
fn customized_guidance_is_preserved() {
    let customized = NESTED.replacen(
        &section(),
        "<!-- BEGIN KEDVIO TOOL optimizer -->\nMy own guidance\n<!-- END KEDVIO TOOL optimizer -->",
        1,
    );
    assert_ne!(customized, NESTED);
    let harness = Harness::new(&customized);
    assert!(
        harness
            .codex
            .remove_tool_instructions("optimizer", CODEX_OPTIMIZER_INSTRUCTIONS)
            .is_err()
    );
    assert_eq!(harness.read(), customized);
}

fn run_cli(home: &Path, root: &Path, args: &[&str]) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .args(args)
        .env("HOME", home)
        .env("KEDVIO_ROOT", root)
        .output()
        .unwrap()
}

#[test]
fn optimize_disable_for_codex_removes_nested_guidance() {
    let harness = Harness::new(NESTED);
    let output = run_cli(
        &harness.home,
        &harness.paths.root,
        &["optimize", "disable", "--client", "codex"],
    );
    assert!(output.status.success(), "{output:?}");
    assert_eq!(harness.read(), user_content());
}

/// Runs `optimize disable` for every agent.
fn disable_all(harness: &Harness) -> std::process::Output {
    run_cli(&harness.home, &harness.paths.root, &["optimize", "disable"])
}

fn install_opencode_plugin(harness: &Harness) -> PathBuf {
    OpenCodeAdapter::new(harness.home.clone(), harness.paths.receipts.clone())
        .install_plugin(&kedvio::commands::optimize::opencode_optimizer_plugin_addon())
        .unwrap();
    harness
        .home
        .join(".config/opencode/plugins/kedvio-output-optimizer.js")
}

#[cfg(unix)]
#[test]
fn optimize_disable_for_every_agent_reports_what_it_could_not_remove() {
    use std::os::unix::fs::PermissionsExt;
    let harness = Harness::new(NESTED);
    let plugin = install_opencode_plugin(&harness);
    fs::write(&harness.paths.optimizer_enabled, "enabled\n").unwrap();
    let folder = |mode| {
        let permissions = fs::Permissions::from_mode(mode);
        fs::set_permissions(plugin.parent().unwrap(), permissions).unwrap();
    };

    folder(0o500);
    let output = disable_all(&harness);
    folder(0o700);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{output:?}");
    assert!(stderr.contains("OpenCode"), "{stderr}");
    assert!(!stderr.contains("Codex"), "{stderr}");
    assert!(plugin.exists());
    // One agent's failure does not stop the others.
    assert_eq!(harness.read(), user_content());
    assert!(!harness.paths.optimizer_enabled.exists());

    let output = disable_all(&harness);
    assert!(output.status.success(), "{output:?}");
    assert!(!plugin.exists());
}

#[cfg(unix)]
#[test]
fn optimize_disable_for_every_agent_accepts_linked_files_and_a_missing_plugin() {
    let harness = Harness::new("# My rules\n");
    let linked = harness.home.join("dotfiles.md");
    fs::rename(harness.agents(), &linked).unwrap();
    std::os::unix::fs::symlink(&linked, harness.agents()).unwrap();
    let settings = harness.home.join(".claude/settings.json");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(harness.home.join("settings.json"), "{}").unwrap();
    std::os::unix::fs::symlink(harness.home.join("settings.json"), &settings).unwrap();
    // Someone deleted the plugin by hand; its receipt must not block turning it on again.
    fs::remove_file(install_opencode_plugin(&harness)).unwrap();

    let output = disable_all(&harness);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(fs::read_to_string(&linked).unwrap(), "# My rules\n");
    assert_eq!(fs::read_dir(&harness.paths.receipts).unwrap().count(), 0);

    // Guidance behind the link is removed from the linked file, and the link stays.
    fs::write(&linked, NESTED).unwrap();
    let output = disable_all(&harness);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(fs::read_to_string(&linked).unwrap(), user_content());
    assert!(harness.agents().is_symlink());
}

#[test]
fn purge_uninstall_removes_nested_guidance() {
    let harness = Harness::new(NESTED);
    let claude = ClaudeCodeAdapter::new(harness.home.clone(), harness.paths.receipts.clone());
    let opencode = OpenCodeAdapter::new(harness.home.clone(), harness.paths.receipts.clone());
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &harness.codex, &opencode];
    let profile = harness.home.join(".zshrc");
    fs::write(&profile, "# user zshrc\n").unwrap();
    let shell = ShellManager::with_targets(vec![profile]);
    let binary = harness.home.join("bin/kedvio");
    fs::create_dir_all(binary.parent().unwrap()).unwrap();
    fs::write(&binary, "stand-in binary").unwrap();

    uninstall::run_with_adapters_and_target(
        &harness.paths,
        &adapters,
        &shell,
        false,
        false,
        true,
        true,
        Some(&binary),
    )
    .unwrap();

    assert_eq!(harness.read(), user_content());
}
