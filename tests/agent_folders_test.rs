//! Agents whose settings live in a folder of the user's choice, or are links into one.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

struct Machine {
    _temp: tempfile::TempDir,
    base: PathBuf,
}

impl Machine {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().canonicalize().unwrap();
        for folder in ["home", "bin"] {
            fs::create_dir(base.join(folder)).unwrap();
        }
        for client in ["claude", "codex"] {
            let program = base.join("bin").join(client);
            fs::write(&program, "#!/bin/sh\necho 2.1.0\n").unwrap();
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        }
        Self { _temp: temp, base }
    }

    fn at(&self, path: &str) -> PathBuf {
        self.base.join(path)
    }

    fn write(&self, path: &str, text: &str) {
        fs::create_dir_all(self.at(path).parent().unwrap()).unwrap();
        fs::write(self.at(path), text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.at(path)).unwrap_or_default()
    }

    /// Everything in `folder`, at any depth.
    fn left(&self, folder: &str) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut folders = vec![self.at(folder)];
        while let Some(next) = folders.pop() {
            for entry in fs::read_dir(next).into_iter().flatten().flatten() {
                found.push(entry.path());
                if entry.file_type().unwrap().is_dir() {
                    folders.push(entry.path());
                }
            }
        }
        found
    }

    /// Runs kedvio with both variables set to `claude` and `codex`, or unset.
    fn run(&self, folders: Option<(&Path, &Path)>, args: &[&str]) -> (bool, String) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kedvio"));
        command
            .env("HOME", self.at("home"))
            .env("KEDVIO_ROOT", self.at("state"))
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.at("bin").display()),
            )
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("CODEX_HOME")
            .args(args);
        if let Some((claude, codex)) = folders {
            command
                .env("CLAUDE_CONFIG_DIR", claude)
                .env("CODEX_HOME", codex);
        }
        let output = command.output().unwrap();
        let text = [output.stdout, output.stderr].concat();
        (
            output.status.success(),
            format!("{}{}", String::from_utf8_lossy(&text), output.status),
        )
    }

    fn ok(&self, folders: Option<(&Path, &Path)>, args: &[&str]) -> String {
        let (success, text) = self.run(folders, args);
        assert!(success, "{args:?} {folders:?}\n{text}");
        text
    }
}

const ENABLE: [&str; 3] = ["optimize", "enable", "--client"];
const DISABLE: [&str; 3] = ["optimize", "disable", "--client"];

fn with<'a>(command: [&'a str; 3], client: &'a str) -> [&'a str; 4] {
    [command[0], command[1], command[2], client]
}

#[test]
fn moved_folders_are_used_and_found_again_without_the_variables() {
    let machine = Machine::new();
    let (claude, codex) = (machine.at("work/claude"), machine.at("work/codex"));
    let moved = Some((claude.as_path(), codex.as_path()));
    machine.write("work/claude/settings.json", "{\n  \"model\": \"opus\"\n}\n");
    for client in ["claude", "codex"] {
        machine.ok(moved, &with(ENABLE, client));
        machine.ok(
            moved,
            &[
                "mcp",
                "connect",
                "--client",
                client,
                "--root",
                machine.at("home").to_str().unwrap(),
            ],
        );
    }
    assert!(
        machine
            .read("work/claude/settings.json")
            .contains("optimize-hook")
    );
    assert!(machine.read("work/claude/.claude.json").contains("kedvio"));
    assert!(machine.read("work/codex/AGENTS.md").contains("KEDVIO"));
    assert!(machine.read("work/codex/config.toml").contains("kedvio"));
    assert_eq!(fs::read_dir(machine.at("home")).unwrap().count(), 0);

    // The Mac app and other terminals don't have the variables.
    machine.ok(None, &with(DISABLE, "claude"));
    assert!(
        !machine
            .read("work/claude/settings.json")
            .contains("optimize-hook")
    );
    machine.ok(None, &["uninstall", "--yes"]);
    assert_eq!(
        machine.read("work/claude/settings.json"),
        "{\n  \"model\": \"opus\"\n}\n"
    );
    assert!(!machine.read("work/claude/.claude.json").contains("kedvio"));
    assert!(!machine.read("work/codex/AGENTS.md").contains("KEDVIO"));
    assert!(!machine.read("work/codex/config.toml").contains("kedvio"));
    assert_eq!(machine.left("state"), Vec::<PathBuf>::new());
}

#[test]
fn a_variable_set_later_does_not_split_what_is_set_up() {
    let machine = Machine::new();
    machine.ok(None, &with(ENABLE, "claude"));
    let (claude, codex) = (machine.at("work/claude"), machine.at("work/codex"));
    let moved = Some((claude.as_path(), codex.as_path()));
    let text = machine.run(moved, &["doctor"]).1;
    assert!(text.contains("CLAUDE_CONFIG_DIR points"), "{text}");
    assert!(!text.contains("CODEX_HOME points"), "{text}");
    machine.ok(moved, &with(DISABLE, "claude"));
    assert!(
        !machine
            .read("home/.claude/settings.json")
            .contains("optimize-hook")
    );
    // Nothing is left there, so the new folder is used from now on.
    machine.ok(moved, &with(ENABLE, "claude"));
    assert!(
        machine
            .read("work/claude/settings.json")
            .contains("optimize-hook")
    );
}

#[test]
fn a_linked_agent_folder_without_settings_can_be_set_up() {
    let machine = Machine::new();
    fs::create_dir_all(machine.at("home/dotfiles/codex")).unwrap();
    symlink(machine.at("home/dotfiles/codex"), machine.at("home/.codex")).unwrap();
    machine.ok(None, &with(ENABLE, "codex"));
    assert!(
        machine
            .read("home/dotfiles/codex/AGENTS.md")
            .contains("KEDVIO")
    );
    // A link that leads nowhere is refused.
    symlink(machine.at("gone"), machine.at("home/.claude")).unwrap();
    assert!(!machine.run(None, &with(ENABLE, "claude")).0);
}

#[test]
fn a_disconnected_server_does_not_hold_on_to_the_old_folder() {
    let machine = Machine::new();
    let root = machine.at("bin");
    let connect = |verb| ["mcp", verb, "--client", "codex"];
    let grant = [&connect("connect")[..], &["--root", root.to_str().unwrap()]].concat();
    machine.ok(None, &grant);
    machine.ok(None, &connect("disconnect"));
    let codex = machine.at("work/codex");
    machine.ok(Some((Path::new(""), &codex)), &grant);
    assert!(machine.read("work/codex/config.toml").contains("kedvio"));
}

/// A Codex that lists its calls, and keeps its plugin unless `removes`.
fn codex_with_plugin(machine: &Machine, folder: &str, removes: bool) {
    let config = "[plugins.\"ponytail@ponytail\"]\nenabled = true\n";
    machine.write(&format!("{folder}/config.toml"), config);
    machine.write(
        &format!("{folder}/plugins/cache/ponytail/ponytail/1/a"),
        "x",
    );
    let remove = if removes {
        "rm -r \"${CODEX_HOME:-$HOME/.codex}/plugins/cache/ponytail\""
    } else {
        "exit 1"
    };
    machine.write(
        "bin/codex",
        &format!(
            "#!/bin/sh\necho \"${{CODEX_HOME:-usual}} $*\" >> \"$HOME/calls\"\ncase \"$*\" in \"plugin remove\"*) {remove};; esac\necho 2.1.0\n"
        ),
    );
    machine.write(
        "state/receipts/ponytail-1.0.0.json",
        r#"{"schema_version":1,"tool":"ponytail","version":"1.0.0","checksum":"x","installed_at":"x","paths":[],"clients":{"codex":{"entry_type":"plugin","entry_name":"ponytail","entry_content":{}}}}"#,
    );
}

const PLUGIN: &str = "plugins/cache/ponytail/ponytail/1/a";

#[test]
fn a_plugin_is_removed_from_the_folder_it_was_installed_in() {
    // Kedvio's is in the usual folder, and the user's own in the one the variable names; then the
    // other way round, with the variable missing.
    for (ours, theirs, set) in [
        ("home/.codex", "work/codex", true),
        ("work/codex", "home/.codex", false),
    ] {
        let machine = Machine::new();
        let codex = machine.at("work/codex");
        codex_with_plugin(&machine, theirs, true);
        codex_with_plugin(&machine, ours, true);
        machine.write(
            "state/receipts/plugins-codex",
            machine.at(ours).to_str().unwrap(),
        );
        let folders = set.then_some((Path::new(""), codex.as_path()));
        machine.ok(folders, &["uninstall", "--yes"]);
        assert!(!machine.at(ours).join(PLUGIN).exists(), "{ours}");
        assert!(machine.at(theirs).join(PLUGIN).exists(), "{theirs}");
        assert_eq!(machine.left("state"), Vec::<PathBuf>::new());
    }
}

#[test]
fn a_plugin_from_an_earlier_version_gets_its_folder_recorded() {
    let machine = Machine::new();
    codex_with_plugin(&machine, "home/.codex", true);
    machine.ok(None, &with(ENABLE, "claude"));
    assert_eq!(
        machine.read("state/receipts/plugins-codex"),
        machine.at("home/.codex").to_str().unwrap()
    );
}

#[test]
fn a_plugin_that_may_be_the_users_is_kept() {
    let machine = Machine::new();
    let codex = machine.at("work/codex");
    codex_with_plugin(&machine, "work/codex", true);
    codex_with_plugin(&machine, "home/.codex", true);
    let moved = Some((Path::new(""), codex.as_path()));
    machine.ok(moved, &with(ENABLE, "claude"));
    assert!(!machine.at("state/receipts/plugins-codex").exists());
    let text = machine.ok(moved, &["uninstall", "--yes"]);
    assert!(
        text.contains("Ponytail is in two settings folders"),
        "{text}"
    );
    assert!(codex.join(PLUGIN).exists());
    assert!(machine.at("home/.codex").join(PLUGIN).exists());
}

#[test]
fn a_damaged_record_of_a_plugin_is_kept_while_the_plugin_is() {
    let machine = Machine::new();
    codex_with_plugin(&machine, "home/.codex", true);
    machine.write("state/receipts/ponytail-1.0.0.json", "{");
    machine.ok(None, &["uninstall", "--yes"]);
    assert!(machine.at("home/.codex").join(PLUGIN).exists());
    assert_eq!(machine.read("state/receipts/ponytail-1.0.0.json"), "{");
    fs::remove_dir_all(machine.at("home/.codex")).unwrap();
    machine.ok(None, &["uninstall", "--yes"]);
    assert_eq!(machine.left("state"), Vec::<PathBuf>::new());
}

#[test]
fn the_command_to_remove_a_plugin_reaches_the_right_folder() {
    for (ours, set, expected) in [
        ("home/.codex", true, "`env -u CODEX_HOME codex plugin"),
        ("home/.codex", false, "`codex plugin remove"),
        ("work/O'Brien", false, r"O'\''Brien' codex plugin remove"),
    ] {
        let machine = Machine::new();
        codex_with_plugin(&machine, ours, false);
        let folder = machine.at(ours);
        machine.write("state/receipts/plugins-codex", folder.to_str().unwrap());
        let other = machine.at("other");
        let folders = set.then_some((Path::new(""), other.as_path()));
        let text = machine.ok(folders, &["uninstall", "--yes"]);
        assert!(text.contains(expected), "{expected}: {text}");
    }
}

#[test]
fn a_plugin_that_could_not_be_removed_can_be_removed_later() {
    let machine = Machine::new();
    codex_with_plugin(&machine, "work/codex", false);
    let codex = machine.at("work/codex");
    machine.write("state/receipts/plugins-codex", codex.to_str().unwrap());
    let text = machine.ok(None, &["uninstall", "--yes"]);
    let command = format!("CODEX_HOME='{}' codex plugin remove", codex.display());
    assert!(text.contains(&command), "{text}");
    assert!(text.contains("record of the plugin was kept"), "{text}");
    assert!(!text.contains("didn't create"), "{text}");
    codex_with_plugin(&machine, "work/codex", true);
    machine.ok(None, &["uninstall", "--yes"]);
    assert!(!codex.join(PLUGIN).exists());
    assert_eq!(machine.left("state"), Vec::<PathBuf>::new());
}

/// `script` gives the command a terminal; its options differ on Linux.
#[cfg(target_os = "macos")]
#[test]
fn a_terminal_without_the_variable_is_told_and_the_mac_app_is_not() {
    let machine = Machine::new();
    let codex = machine.at("work/codex");
    machine.ok(Some((Path::new(""), &codex)), &with(ENABLE, "codex"));
    let warning = "CODEX_HOME isn't set in this terminal";
    assert!(!machine.run(None, &["doctor"]).1.contains(warning));
    let output = Command::new("/usr/bin/script")
        .args(["-q", "/dev/null", env!("CARGO_BIN_EXE_kedvio"), "doctor"])
        .env("HOME", machine.at("home"))
        .env("KEDVIO_ROOT", machine.at("state"))
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", machine.at("bin").display()),
        )
        .env("COLUMNS", "1000")
        .env_remove("CLAUDE_CONFIG_DIR")
        .env_remove("CODEX_HOME")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains(warning), "{text}");
}

#[test]
fn a_variable_that_is_not_a_full_path_is_reported() {
    let machine = Machine::new();
    let folders = Some((Path::new("work"), Path::new("")));
    for args in [
        &["doctor"][..],
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        &["setup", "--tools", "rtk", "--client", "claude", "--dry-run"],
    ] {
        let text = machine.run(folders, args).1;
        assert!(
            text.contains("CLAUDE_CONFIG_DIR is not a full path"),
            "{args:?}: {text}"
        );
        let text = machine.run(None, args).1;
        assert!(!text.contains("CLAUDE_CONFIG_DIR"), "{args:?}: {text}");
    }
}

#[test]
fn naming_the_usual_claude_folder_still_moves_its_json_file() {
    let machine = Machine::new();
    let (claude, codex) = (machine.at("home/.claude"), machine.at("home/.codex"));
    let usual = Some((claude.as_path(), codex.as_path()));
    machine.ok(
        usual,
        &[
            "mcp",
            "connect",
            "--client",
            "claude",
            "--root",
            machine.at("bin").to_str().unwrap(),
        ],
    );
    assert!(machine.read("home/.claude/.claude.json").contains("kedvio"));
    assert!(!machine.at("home/.claude.json").exists());
}

#[test]
fn links_into_a_dotfiles_folder_can_be_switched_on_and_off() {
    let machine = Machine::new();
    let settings = "{\n    \"zeta\": 1,\n    \"alpha\": {\"y\": 1, \"b\": [1, 2]}\n}\n";
    machine.write("home/dotfiles/settings.json", settings);
    machine.write("home/dotfiles/AGENTS.md", "# Mine\n");
    for (target, link) in [
        ("home/dotfiles/settings.json", "home/.claude/settings.json"),
        ("home/dotfiles/AGENTS.md", "home/.codex/AGENTS.md"),
    ] {
        fs::create_dir_all(machine.at(link).parent().unwrap()).unwrap();
        symlink(machine.at(target), machine.at(link)).unwrap();
    }
    for client in ["claude", "codex"] {
        machine.ok(None, &with(ENABLE, client));
    }
    let changed = machine.read("home/dotfiles/settings.json");
    assert!(changed.contains("optimize-hook"), "{changed}");
    assert!(
        changed.starts_with("{\n    \"zeta\": 1,\n    \"alpha\": {\"y\": 1, \"b\": [1, 2]}"),
        "the user's order and layout changed: {changed}"
    );
    for client in ["claude", "codex"] {
        machine.ok(None, &with(DISABLE, client));
    }
    assert_eq!(machine.read("home/dotfiles/settings.json"), settings);
    assert_eq!(machine.read("home/dotfiles/AGENTS.md"), "# Mine\n");
    assert!(machine.at("home/.claude/settings.json").is_symlink());
    assert!(machine.at("home/.codex/AGENTS.md").is_symlink());
}
