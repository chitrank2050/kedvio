//! Unsupported managed downloads stop before installation.
#![cfg(all(unix, not(all(target_os = "macos", target_arch = "aarch64"))))]
#![allow(clippy::unwrap_used)]

#[test]
fn refuses_apple_downloads() {
    for tool in ["rtk", "codebase-memory", "markitdown", "serena", "context7"] {
        let plan = |action| {
            vec![
                "manage",
                "plan",
                "--action",
                action,
                "--tool-id",
                tool,
                "--managed-client",
                "codex",
            ]
        };
        for args in [
            plan("install-tool"),
            plan("repair-tool"),
            plan("update-tool"),
            vec!["setup", "--tools", tool, "--client", "codex", "--dry-run"],
            vec!["repair", "--tool", tool, "--dry-run"],
            vec!["update", tool],
        ] {
            let home = tempfile::tempdir().unwrap();
            let root = home.path().join("state");
            let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
                .env_clear()
                .env("HOME", home.path())
                .env("KEDVIO_ROOT", &root)
                .args(&args)
                .output()
                .unwrap();
            assert!(!output.status.success(), "{args:?}");
            assert!(
                String::from_utf8_lossy(&output.stderr).contains("Macs with Apple silicon"),
                "{args:?} {output:?}"
            );
            assert!(!root.join("tools").exists());
        }
    }
}
