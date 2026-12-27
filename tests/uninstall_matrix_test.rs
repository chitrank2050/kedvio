//! Installs every tool for every client, breaks one thing, and checks that uninstall is honest.
//!
//! Uninstall may report success only when nothing of Kedvio's is left, or when what is left is
//! named. When it fails, repairing the cause and running it again must finish the job.
//! Run with `--nocapture` to see the outcome of every case.

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use kedvio::catalog::schema::McpEntry;
use kedvio::clients::editors::{EditorAdapter, EditorKind};
use kedvio::clients::shell::ShellManager;
use kedvio::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use kedvio::core::paths::KedvioPaths;
use kedvio::integrations::{MarkItDownIntegration, RtkIntegration};
use kedvio::runtime::PythonRuntime;
use kedvio::state::receipt::{ClientChange, RECEIPT_SCHEMA_VERSION, Receipt};
use tempfile::TempDir;

/// The user's own files, with content that must survive.
const OWN: [(&str, &str); 11] = [
    (".claude.json", r#"{"mine":true}"#),
    (".claude/settings.json", r#"{"mine":true}"#),
    (".claude/CLAUDE.md", "# mine\n"),
    (".codex/config.toml", "mine = true\n"),
    (".codex/hooks.json", r#"{"mine":true}"#),
    (".codex/AGENTS.md", "# mine"),
    (".config/opencode/opencode.json", r#"{"mine":true}"#),
    (
        ".config/opencode/AGENTS.md",
        "# mine\r\n\r\n\r\n  indented\r\n## Next",
    ),
    (".cursor/mcp.json", r#"{"mine":true}"#),
    (".zshrc", "# mine\n"),
    (".zshenv", "# mine\n"),
];

/// Files a user may keep elsewhere and link.
const LINKABLE: [&str; 13] = [
    ".claude.json",
    ".claude/settings.json",
    ".claude/CLAUDE.md",
    ".claude/skills/context7-mcp/SKILL.md",
    ".codex/config.toml",
    ".codex/hooks.json",
    ".codex/AGENTS.md",
    ".codex/RTK.md",
    ".config/opencode/opencode.json",
    ".config/opencode/AGENTS.md",
    ".config/opencode/plugins/rtk.ts",
    ".cursor/mcp.json",
    ".zshrc",
];

/// How Codex lists an installed Ponytail.
const PONYTAIL: &str = r#"plugins = { "ponytail@ponytail" = { enabled = true } }"#;

const TRACES: [&str; 7] = [
    "kedvio",
    "rtk",
    "markitdown",
    "context7",
    "serena",
    "codebase-memory",
    "ponytail",
];

struct Home {
    folder: PathBuf,
    /// Deletes the folder when the test ends.
    _temp: Option<TempDir>,
    paths: KedvioPaths,
}

impl Home {
    fn new(temp: TempDir) -> Self {
        Self {
            folder: temp.path().into(),
            paths: KedvioPaths::from_root(temp.path().join("root")),
            _temp: Some(temp),
        }
    }

    fn dir(&self) -> PathBuf {
        self.folder.join("home")
    }

    fn path(&self, file: &str) -> PathBuf {
        self.dir().join(file)
    }

    fn run(&self, args: &[&str]) -> (bool, String) {
        let bin = self.folder.join("bin");
        let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .args(args)
            .current_dir(&self.folder)
            .env("HOME", self.dir())
            .env("KEDVIO_ROOT", &self.paths.root)
            .env("KEDVIO_TEST_SKIP_SYNC", "1")
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("CODEX_HOME")
            .output()
            .unwrap();
        let text = [output.stdout, output.stderr].concat();
        (
            output.status.success(),
            String::from_utf8_lossy(&text).into(),
        )
    }

    fn uninstall(&self) -> (bool, String) {
        let (success, text) = self.run(&["uninstall", "--yes"]);
        assert_eq!(success, text.contains("uninstalled successfully"), "{text}");
        (success, text)
    }

    /// Files in the home folder, and the Kedvio folder, that still hold something of Kedvio's.
    fn traces(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut folders = vec![self.dir()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                let text = fs::read(&path).unwrap_or_default();
                let text = String::from_utf8_lossy(&text).to_lowercase();
                let name = entry.file_name().to_string_lossy().to_lowercase();
                if TRACES.iter().any(|t| text.contains(t) || name.contains(t)) {
                    found.push(path);
                }
            }
        }
        if self.paths.root.exists() {
            found.push(self.paths.root.clone());
        }
        found
    }

    /// Success is honest when every trace left is named and the user's content is untouched.
    /// Returns what is left besides Kedvio's copies of the user's own files.
    fn check_success(&self, case: &str, text: &str) -> Vec<PathBuf> {
        let mut left = self.traces();
        let messages: String = text
            .lines()
            .filter(|line| !line.starts_with("A backup was kept"))
            .collect();
        for path in &left {
            let shown = path.display().to_string();
            let backup = shown.ends_with(".kedvio-backup");
            // Naming a file's backup doesn't name the file.
            let text = if backup { text } else { &messages };
            // A plugin is named by the command that removes it, a linked file by its link.
            let plugin = shown.contains("/plugins/installed_plugins.json")
                || shown.contains("/plugins/cache/ponytail")
                || (shown.ends_with(".codex/config.toml")
                    && fs::read_to_string(path)
                        .unwrap()
                        .lines()
                        .all(|line| line == PONYTAIL || !TRACES.iter().any(|t| line.contains(t))));
            let named = text.contains(&shown)
                || (plugin && text.contains("ponytail@ponytail"))
                || LINKABLE.iter().any(|link| {
                    let link = self.path(link);
                    link.is_symlink()
                        && text.contains(&link.display().to_string())
                        && fs::canonicalize(link).unwrap() == fs::canonicalize(path).unwrap()
                });
            assert!(named, "{case}: {shown} was left without a word\n{text}");
        }
        for (file, _) in OWN {
            let content = fs::read_to_string(self.path(file)).unwrap();
            assert!(content.contains("mine"), "{case}: {file}: {content}");
        }
        left.retain(|path| !path.to_string_lossy().ends_with(".kedvio-backup"));
        left
    }
}

fn entry(tool: &str) -> McpEntry {
    McpEntry {
        command: format!("/opt/kedvio/{tool}"),
        args: vec!["serve".into()],
        base_args: vec![],
        env: BTreeMap::new(),
        env_var: None,
    }
}

fn script(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn save_receipt(paths: &KedvioPaths, tool: &str, version: &str, kind: &str, clients: &[&str]) {
    let change = ClientChange {
        entry_type: kind.into(),
        entry_name: tool.into(),
        entry_content: serde_json::to_value(entry(tool)).unwrap(),
    };
    Receipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        tool: tool.into(),
        version: version.into(),
        checksum: "sha256:fixture".into(),
        installed_at: "2026-12-01T00:00:00Z".into(),
        paths: vec![],
        clients: clients
            .iter()
            .map(|client| ((*client).to_string(), change.clone()))
            .collect(),
        extra: BTreeMap::new(),
    }
    .save(&paths.receipts)
    .unwrap();
}

/// A home where every tool is installed for every client, with stand-in client programs.
///
/// Set up in a process of its own, where writes can skip waiting for the disk.
fn installed() -> Home {
    let temp = TempDir::new().unwrap();
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "install_child", "--nocapture"])
        .env("KEDVIO_TEST_SKIP_SYNC", "1")
        .env("KEDVIO_TEST_INSTALL_IN", temp.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    Home::new(temp)
}

#[test]
fn install_child() {
    let Some(folder) = std::env::var_os("KEDVIO_TEST_INSTALL_IN") else {
        return;
    };
    let folder = PathBuf::from(folder);
    let paths = KedvioPaths::from_root(folder.join("root"));
    paths.ensure_dirs().unwrap();
    install(&Home {
        folder,
        _temp: None,
        paths,
    });
}

fn install(home: &Home) {
    let (dir, paths) = (home.dir(), &home.paths);
    for (file, content) in OWN {
        fs::create_dir_all(home.path(file).parent().unwrap()).unwrap();
        fs::write(home.path(file), content).unwrap();
    }

    // The client programs drop a plugin when asked to. Codex also lists it in its settings.
    let config = home.path(".codex/config.toml");
    fs::write(&config, format!("{PONYTAIL}\nmine = true\n")).unwrap();
    let plugins = home.path(".claude/plugins");
    let cache = home.path(".codex/plugins/cache/ponytail");
    let bin = home.folder.join("bin");
    for (client, target) in [("claude", &plugins), ("codex", &cache)] {
        let body = format!(
            "case \"$*\" in 'plugin uninstall '*) rm -rf '{0}';;\n'plugin remove '*) rm -rf '{0}'; left=$(grep -v ponytail@ '{1}'); echo \"$left\" > '{1}';; esac\n",
            target.display(),
            config.display()
        );
        script(&bin.join(client), &body);
    }
    fs::create_dir_all(plugins.join("installed")).unwrap();
    let list = serde_json::json!({"plugins": {"ponytail@ponytail": [
        {"scope": "user", "installPath": plugins.join("installed")}
    ]}});
    fs::write(plugins.join("installed_plugins.json"), list.to_string()).unwrap();
    fs::create_dir_all(cache.join("ponytail/1.0.0")).unwrap();
    save_receipt(paths, "ponytail", "1.0.0", "plugin", &["claude", "codex"]);

    let claude = ClaudeCodeAdapter::new(dir.clone(), paths.receipts.clone());
    let codex = CodexAdapter::new(dir.clone(), paths.receipts.clone());
    let opencode = OpenCodeAdapter::new(dir.clone(), paths.receipts.clone());
    let clients: [&dyn ClientAdapter; 3] = [&claude, &codex, &opencode];
    let ids = ["claude", "codex", "opencode"];
    for (tool, version) in [
        ("context7", "4.9.15"),
        ("serena", "1.7.0"),
        ("codebase-memory", "0.10.8"),
    ] {
        for client in clients {
            client.write_mcp_entry(tool, &entry(tool)).unwrap();
        }
        save_receipt(paths, tool, version, "mcp", &ids);
        fs::create_dir_all(paths.tools.join(tool).join("versions").join(version)).unwrap();
    }
    claude.disable_mcp_entry("serena").unwrap();

    let shell = ShellManager::from_home(&dir);
    let archive = home.folder.join("rtk.tar");
    let program = "#!/bin/sh\nif [ \"$1\" = --version ]; then echo 'rtk 1.4.0'; exit 0; fi\nif [ \"$1\" = init ]; then\nmkdir -p \"$XDG_CONFIG_HOME/opencode/plugins\"\necho '// rtk plugin' > \"$XDG_CONFIG_HOME/opencode/plugins/rtk.ts\"\nfi\nexit 0\n";
    let mut header = tar::Header::new_gnu();
    header.set_size(program.len() as u64);
    header.set_mode(0o755);
    let mut tar = tar::Builder::new(fs::File::create(&archive).unwrap());
    tar.append_data(&mut header, "rtk", program.as_bytes())
        .unwrap();
    tar.finish().unwrap();
    RtkIntegration::new(paths.clone(), shell.clone())
        .install_from_archive(&archive, &clients)
        .unwrap();

    let markitdown =
        MarkItDownIntegration::new(paths.clone(), PythonRuntime::new(paths.clone()), shell);
    script(&markitdown.hook_script_path(), "");
    claude.install_hook(&markitdown.hook_spec()).unwrap();
    for client in [&codex as &dyn ClientAdapter, &opencode] {
        let text = markitdown.managed_instructions();
        client.write_tool_instructions("markitdown", text).unwrap();
    }
    save_receipt(paths, "markitdown", "0.1.10", "instructions", &ids);

    for client in ids {
        let (on, text) = home.run(&["optimize", "enable", "--client", client]);
        assert!(on, "{text}");
    }
    assert!(home.run(&["metrics", "enable"]).0);
    for client in ["claude", "codex"] {
        let (on, text) = home.run(&["metrics", "tool-calls", "enable", "--client", client]);
        assert!(on, "{text}");
    }
    for kind in [
        EditorKind::ClaudeDesktop,
        EditorKind::ClaudeCode,
        EditorKind::Codex,
        EditorKind::OpenCode,
        EditorKind::Cursor,
        EditorKind::Windsurf,
        EditorKind::Devin,
        EditorKind::Antigravity,
        EditorKind::VsCode,
    ] {
        EditorAdapter::new(dir.clone(), paths.receipts.clone(), kind)
            .write_mcp_entry("kedvio", &entry("kedvio"))
            .unwrap();
    }
}

/// Runs one case and returns its row: what the first and second uninstall reported.
fn case(name: &str, break_it: impl FnOnce(&Home), repair: impl FnOnce(&Home)) -> String {
    let home = installed();
    break_it(&home);
    let (first, text) = home.uninstall();
    if first {
        let kept = if home.check_success(name, &text).is_empty() {
            "finished, nothing left"
        } else {
            "finished, leftovers named"
        };
        println!("| {name} | {kept} | - |");
        return text;
    }
    repair(&home);
    let (second, retry) = home.uninstall();
    assert!(second, "{name}: the retry failed\n{text}\n{retry}");
    home.check_success(name, &retry);
    println!("| {name} | failed | finished after the repair |");
    text
}

#[test]
fn nothing_broken_leaves_nothing() {
    let home = installed();
    assert!(!home.traces().is_empty());
    let (success, text) = home.uninstall();
    assert!(success, "{text}");
    let left = home.check_success("nothing broken", &text);
    assert!(left.is_empty(), "{left:?}\n{text}");
    for (file, content) in OWN {
        if file.ends_with(".md") || file.starts_with(".z") {
            assert_eq!(
                fs::read_to_string(home.path(file)).unwrap(),
                content,
                "{file}"
            );
        }
    }
}

/// Uninstalls while Cursor's settings are broken, lets the user act, and uninstalls again.
fn retry_after(home: &Home, act: impl FnOnce()) -> String {
    let cursor = fs::read_to_string(home.path(".cursor/mcp.json")).unwrap();
    fs::write(home.path(".cursor/mcp.json"), "{ broken").unwrap();
    let (success, text) = home.uninstall();
    assert!(!success, "{text}");
    fs::write(home.path(".cursor/mcp.json"), cursor).unwrap();
    act();
    let (success, text) = home.uninstall();
    assert!(success, "{text}");
    text
}

#[test]
fn a_retry_leaves_what_the_user_installed_since() {
    let home = installed();
    // Records of older versions are kept next to the current one.
    let receipts = &home.paths.receipts;
    for (tool, version) in [("ponytail", "1_0_0"), ("rtk", "1_4_0"), ("serena", "1_7_0")] {
        let record = receipts.join(format!("{tool}-{version}.json"));
        fs::copy(record, receipts.join(format!("{tool}-0_9_0.json"))).unwrap();
    }
    let guidance = home.path(".claude/CLAUDE.md");
    let edited = fs::read_to_string(&guidance).unwrap() + "<!-- END KEDVIO CONTEXT7 GUIDANCE -->";
    fs::write(&guidance, edited).unwrap();
    let text = fs::read_to_string(&guidance).unwrap();
    fs::write(
        &guidance,
        text.replace("Use Context7 for", "Prefer Context7 for"),
    )
    .unwrap();

    let plugins = home.path(".claude/plugins");
    let codex_plugin = home.path(".codex/plugins/cache/ponytail/ponytail/1.0.0");
    let list = fs::read(plugins.join("installed_plugins.json")).unwrap();
    let own: Vec<_> = [
        ".config/opencode/plugins/rtk.ts",
        ".codex/RTK.md",
        ".claude/skills/context7-mcp/SKILL.md",
    ]
    .map(|file| (home.path(file), fs::read(home.path(file)).unwrap()))
    .into();
    retry_after(&home, || {
        fs::create_dir_all(plugins.join("installed")).unwrap();
        fs::write(plugins.join("installed_plugins.json"), &list).unwrap();
        fs::create_dir_all(&codex_plugin).unwrap();
        let config = home.path(".codex/config.toml");
        let text = fs::read_to_string(&config).unwrap();
        fs::write(&config, format!("{PONYTAIL}\n{text}")).unwrap();
        for (path, content) in &own {
            assert!(!path.exists(), "{path:?}");
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
    });
    assert!(plugins.join("installed_plugins.json").exists());
    assert!(codex_plugin.exists());
    for (path, content) in own {
        assert_eq!(fs::read(&path).ok(), Some(content), "{path:?}");
    }
}

#[test]
fn one_client_refusing_does_not_put_the_others_new_plugin_at_risk() {
    let home = installed();
    script(&home.folder.join("bin/codex"), "exit 1\n");
    let plugins = home.path(".claude/plugins");
    let list = fs::read(plugins.join("installed_plugins.json")).unwrap();
    let text = retry_after(&home, || {
        fs::create_dir_all(plugins.join("installed")).unwrap();
        fs::write(plugins.join("installed_plugins.json"), &list).unwrap();
    });
    assert!(plugins.join("installed_plugins.json").exists(), "{text}");
    assert!(text.contains("codex plugin remove"), "{text}");
}

#[test]
fn a_retry_after_an_undeletable_file_names_everything_again() {
    for stuck in ["root/tools/rtk", "root"] {
        undeletable(stuck);
    }
}

fn undeletable(stuck: &str) {
    let home = installed();
    let edits = [
        (".claude.json", "/opt/kedvio/context7", "/my/context7"),
        (".claude/settings.json", "optimize-hook", "optimize-hook -v"),
        (".config/opencode/plugins/rtk.ts", "// rtk", "// my rtk"),
    ];
    for (file, from, to) in edits {
        let content = fs::read_to_string(home.path(file)).unwrap();
        fs::write(home.path(file), content.replacen(from, to, 1)).unwrap();
    }
    let folder = home.folder.join(stuck);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
    let (success, text) = home.uninstall();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(!success, "{text}");
    let (success, text) = home.uninstall();
    assert!(success, "{text}");
    let left = home.check_success("undeletable tool", &text);
    for (file, _, _) in edits {
        assert!(left.contains(&home.path(file)), "{file}: {left:?}");
    }
}

#[test]
fn hooks_the_user_moved_or_copied_are_named() {
    for copied in [false, true] {
        for (file, command) in [
            (".claude/settings.json", "rtk-bash-filter.sh"),
            (".codex/hooks.json", "tool-call-hook"),
        ] {
            let home = installed();
            let path = home.path(file);
            let mut settings: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            let events = settings["hooks"].as_object_mut().unwrap();
            let (event, index) = events
                .iter()
                .find_map(|(event, entries)| {
                    let mut entries = entries.as_array()?.iter();
                    let index = entries.position(|entry| entry.to_string().contains(command))?;
                    Some((event.clone(), index))
                })
                .unwrap();
            let entries = events[&event].as_array_mut().unwrap();
            if copied {
                let mut copy = entries[index].clone();
                copy["matcher"] = "Read".into();
                entries.push(copy);
            } else {
                let moved = entries.remove(index);
                events.insert("Stop".into(), serde_json::json!([moved]));
            }
            fs::write(&path, settings.to_string()).unwrap();
            let (success, text) = home.uninstall();
            assert!(success, "{text}");
            let left = home.check_success("moved hook", &text);
            assert_eq!(left, [path], "{text}");
        }
    }
}

#[test]
fn similar_hooks_of_the_users_are_not_called_kedvios() {
    let home = installed();
    let path = home.path(".claude/settings.json");
    let mut settings: serde_json::Value =
        serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let own = [
        "~/bin/image-optimize-hook.sh",
        "bash ~/kedvio/optimize-hook.sh",
        "/my/tool-call-hook",
        "bash '/my/hooks/rtk-bash-filter.sh'",
    ]
    .map(|command| serde_json::json!({"hooks": [{"type": "command", "command": command}]}));
    settings["hooks"]["Stop"] = own.to_vec().into();
    fs::write(&path, settings.to_string()).unwrap();
    let (success, text) = home.uninstall();
    assert!(success && !text.contains("hook under"), "{text}");
    let left: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(left["hooks"], serde_json::json!({"Stop": own}));
}

#[test]
fn an_unfinished_uninstall_keeps_every_record() {
    let home = installed();
    // A kind of record this version has never heard of is kept too.
    fs::write(home.paths.receipts.join("claude_code_future_kind.json"), "").unwrap();
    let records = || {
        let mut names: Vec<_> = fs::read_dir(&home.paths.receipts)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.ends_with(".json"))
            .collect();
        names.sort();
        names
    };
    let before = records();
    let folders = [
        ".",
        ".claude",
        ".codex",
        ".config/opencode",
        ".config/opencode/plugins",
        ".cursor",
    ];
    let mode = |mode| {
        for folder in folders {
            fs::set_permissions(home.path(folder), fs::Permissions::from_mode(mode)).unwrap();
        }
    };
    mode(0o500);
    let (success, text) = home.uninstall();
    mode(0o700);
    assert!(!success, "{text}");
    let after = records();
    for name in before {
        // What was removed cleanly elsewhere needs no record any more.
        let done = [
            "desktop",
            "windsurf",
            "devin",
            "antigravity",
            "vscode",
            "ponytail",
        ];
        assert!(
            after.contains(&name) || done.iter().any(|client| name.contains(client)),
            "{name} was dropped\n{text}"
        );
    }
}

#[test]
fn unreadable_files_and_folders() {
    for file in [
        ".claude.json",
        ".claude/settings.json",
        ".codex/config.toml",
        ".codex/hooks.json",
        ".config/opencode/opencode.json",
        ".cursor/mcp.json",
    ] {
        let saved = std::cell::RefCell::new(String::new());
        let text = case(
            &format!("invalid content in {file}"),
            |home| {
                *saved.borrow_mut() = fs::read_to_string(home.path(file)).unwrap();
                fs::write(home.path(file), "{ broken").unwrap();
            },
            |home| fs::write(home.path(file), saved.borrow().as_str()).unwrap(),
        );
        assert!(text.contains("Error"), "{file}\n{text}");
    }
    for folder in [".", ".claude", ".codex", ".config/opencode", ".cursor"] {
        let mode = |home: &Home, mode| {
            fs::set_permissions(home.path(folder), fs::Permissions::from_mode(mode)).unwrap();
        };
        case(
            &format!("unwritable folder {folder}"),
            |home| mode(home, 0o500),
            |home| mode(home, 0o700),
        );
    }
    let mode = |home: &Home, mode| {
        let folder = home.paths.tools.join("rtk");
        fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
    };
    case(
        "unwritable tool folder",
        |home| mode(home, 0o500),
        |home| mode(home, 0o700),
    );
}

#[test]
fn linked_files() {
    for file in LINKABLE {
        let home = installed();
        let target = home.path("dotfiles/linked");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::rename(home.path(file), &target).unwrap();
        symlink(&target, home.path(file)).unwrap();
        let (success, text) = home.uninstall();
        assert!(success, "{file}\n{text}");
        home.check_success(file, &text);
        assert!(home.path(file).is_symlink(), "{file}: the link is gone");
        let content = fs::read_to_string(&target).unwrap();
        if file.ends_with("CLAUDE.md") || file.ends_with("AGENTS.md") {
            let original = OWN.iter().find(|(own, _)| *own == file).unwrap().1;
            assert_eq!(content, original, "{file}");
        }
        println!("| linked {file} | finished, link kept | - |");
    }
}

#[test]
fn links_that_lead_nowhere_are_named() {
    for file in [".claude/CLAUDE.md", ".codex/AGENTS.md"] {
        // One link has no target, the other is its own.
        for target in ["gone", file] {
            let saved = std::cell::RefCell::new(String::new());
            let text = case(
                &format!("link {file} to {target}"),
                |home| {
                    let path = home.path(file);
                    *saved.borrow_mut() = fs::read_to_string(&path).unwrap();
                    fs::remove_file(&path).unwrap();
                    symlink(home.path(target), path).unwrap();
                },
                |home| {
                    fs::remove_file(home.path(file)).unwrap();
                    fs::write(home.path(file), saved.borrow().as_str()).unwrap();
                },
            );
            for problem in text
                .split("; ")
                .filter(|part| part.contains("symbolic links"))
            {
                assert!(problem.contains(file), "{text}");
            }
            assert!(text.contains("Error") && text.contains(file), "{text}");
        }
    }
}

#[test]
fn edited_content() {
    for (file, from, to) in [
        (".claude.json", "/opt/kedvio/context7", "/my/context7"),
        (".codex/config.toml", "/opt/kedvio/serena", "/my/serena"),
        (
            ".config/opencode/opencode.json",
            "/opt/kedvio/codebase-memory",
            "/my/codebase-memory",
        ),
        (".cursor/mcp.json", "/opt/kedvio/kedvio", "/my/kedvio"),
        (".claude/settings.json", "optimize-hook", "optimize-hook -v"),
        (".codex/hooks.json", "tool-call-hook", "tool-call-hook -v"),
        (
            ".claude/CLAUDE.md",
            "Use Context7 for",
            "Always use Context7 for",
        ),
        (
            ".claude/CLAUDE.md",
            "<!-- END KEDVIO CONTEXT7 GUIDANCE -->",
            "",
        ),
        (
            ".codex/AGENTS.md",
            "BEGIN KEDVIO TOOL rtk -->",
            "BEGIN KEDVIO TOOL rtk -->\nmy edit",
        ),
        (
            ".config/opencode/AGENTS.md",
            "BEGIN KEDVIO TOOL markitdown -->",
            "BEGIN KEDVIO TOOL markitdown -->\nmy edit",
        ),
        (".codex/AGENTS.md", "<!-- END KEDVIO MANAGED -->", ""),
        (".codex/AGENTS.md", "<!-- END KEDVIO TOOL rtk -->", ""),
        (".codex/RTK.md", "\n", "\nmy edit\n"),
        (".claude/skills/context7-mcp/SKILL.md", "\n", "\nmy edit\n"),
        (
            ".config/opencode/plugins/rtk.ts",
            "// rtk",
            "// my edit\n// rtk",
        ),
        (".zshrc", "# END KEDVIO MANAGED", ""),
    ] {
        let name = format!("edited {file}: {}", from.trim());
        let home = installed();
        let content = fs::read_to_string(home.path(file)).unwrap();
        assert!(content.contains(from), "{name}: {content}");
        fs::write(home.path(file), content.replacen(from, to, 1)).unwrap();
        let (success, text) = home.uninstall();
        assert!(success, "{name}\n{text}");
        let left = home.check_success(&name, &text);
        assert!(left.contains(&home.path(file)), "{name}\n{text}");
        // Codex's instructions keep the line that includes an edited RTK.md.
        let expected = if file == ".codex/RTK.md" { 2 } else { 1 };
        assert_eq!(left.len(), expected, "{name}: {left:?}\n{text}");
        let content = fs::read_to_string(home.path(file)).unwrap();
        assert!(content.contains(to), "{name}: the edit is gone\n{content}");
        println!("| {name} | finished, edit kept and named | - |");
    }
}

#[test]
fn a_retry_names_again_what_the_first_run_kept() {
    let home = installed();
    let edited = [
        ".codex/RTK.md",
        ".config/opencode/plugins/rtk.ts",
        ".claude/skills/context7-mcp/SKILL.md",
        ".claude/CLAUDE.md",
    ];
    for file in edited {
        let content = fs::read_to_string(home.path(file)).unwrap();
        let content = content.replacen("Context7", "My Context7", 1) + "my edit\n";
        fs::write(home.path(file), content).unwrap();
    }
    script(&home.folder.join("bin/claude"), "exit 1\n");
    let cursor = fs::read_to_string(home.path(".cursor/mcp.json")).unwrap();
    fs::write(home.path(".cursor/mcp.json"), "{ broken").unwrap();
    let (success, text) = home.uninstall();
    assert!(!success, "{text}");

    fs::write(home.path(".cursor/mcp.json"), cursor).unwrap();
    let (success, text) = home.uninstall();
    assert!(success, "{text}");
    let left = home.check_success("retry after edits", &text);
    for file in edited {
        assert!(left.contains(&home.path(file)), "{file}: {left:?}");
    }
}

/// Breaks each JSON record in turn, so a new kind of record is covered without a change here.
fn damage_every_record(damage: &str) {
    let names: Vec<_> = fs::read_dir(&installed().paths.receipts)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".json"))
        .collect();
    assert!(names.len() > 25, "{names:?}");
    let one = |name: &String| {
        let saved = std::cell::RefCell::new(String::new());
        let text = case(
            &format!("damaged record {name} ({damage})"),
            |home| {
                let record = home.paths.receipts.join(name);
                *saved.borrow_mut() = fs::read_to_string(&record).unwrap();
                fs::write(record, damage).unwrap();
            },
            |home| fs::write(home.paths.receipts.join(name), saved.borrow().as_str()).unwrap(),
        );
        if !text.contains("uninstalled successfully") || name.contains("_editor_") {
            assert!(text.contains(name.as_str()), "{name} isn't named\n{text}");
        }
    };
    std::thread::scope(|scope| {
        for names in names.chunks(8) {
            scope.spawn(|| names.iter().for_each(one));
        }
    });
}

#[test]
fn records_that_are_not_json() {
    damage_every_record("{ broken");
}

#[test]
fn records_that_are_empty() {
    damage_every_record("{}");
}

#[test]
fn a_damaged_hook_record_leaves_the_other_hooks_to_be_removed() {
    let home = installed();
    let record = home
        .paths
        .receipts
        .join("claude_code_hook_kedvio-tool-calls.json");
    assert!(record.exists());
    fs::write(&record, "{ broken").unwrap();
    let (success, text) = home.uninstall();
    assert!(
        !success && text.contains(&record.display().to_string()),
        "{text}"
    );
    let codex = fs::read_to_string(home.path(".codex/hooks.json")).unwrap();
    assert!(!codex.contains("tool-call-hook"), "{codex}");
    let settings: serde_json::Value =
        serde_json::from_slice(&fs::read(home.path(".claude/settings.json")).unwrap()).unwrap();
    assert!(settings["hooks"].get("PostToolUseFailure").is_none());

    // Removing the hook by hand, as the message says, is enough.
    fs::write(home.path(".claude/settings.json"), r#"{"mine":true}"#).unwrap();
    let (success, text) = home.uninstall();
    assert!(success, "{text}");
    home.check_success("hook removed by hand", &text);
}

#[test]
fn linked_or_invalid_files_without_anything_of_kedvios_do_not_stop_uninstall() {
    let temp = TempDir::new().unwrap();
    let home = Home::new(temp);
    home.paths.ensure_dirs().unwrap();
    fs::create_dir_all(home.path("dotfiles")).unwrap();
    for (file, _) in OWN {
        let target = home.path("dotfiles").join(file.replace('/', "_"));
        fs::write(&target, "{ mine").unwrap();
        fs::create_dir_all(home.path(file).parent().unwrap()).unwrap();
        symlink(&target, home.path(file)).unwrap();
    }
    let (success, text) = home.uninstall();
    assert!(success, "{text}");
    for (file, _) in OWN {
        assert!(home.path(file).is_symlink());
        assert_eq!(fs::read_to_string(home.path(file)).unwrap(), "{ mine");
    }
}
