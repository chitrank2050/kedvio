//! Whether Codex will run Kedvio's tool-call hook.
//!
//! Codex skips a new or changed command hook until the user approves it, and only shows a small
//! button for that. Kedvio asks Codex itself through `codex app-server`'s `hooks/list`, so the
//! answer follows Codex's own approval rules rather than a copy of them. Kedvio changes nothing;
//! Codex runs briefly to answer and does its usual start-up work in its own folder. It is only
//! started when Kedvio's hook is in Codex's hooks file.

use crate::clients::ClientAdapter;
use crate::health::drift::{DriftIssue, DriftKind};
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Longest wait for Codex to list its hooks. It usually answers in well under a second.
const ANSWER_WITHIN: Duration = Duration::from_secs(5);
/// Part of the command Kedvio writes for its Codex tool-call hook.
const HOOK_COMMAND: &str = "tool-call-hook --client codex";

/// What Codex reports for Kedvio's tool-call hook.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Approval {
    /// Codex runs it.
    Approved,
    /// Never approved.
    NotApproved,
    /// Approved once, then changed, so it needs approving again.
    ChangedSinceApproval,
    /// Turned off in Codex.
    TurnedOff,
    /// Codex doesn't list it, although it is in Codex's hooks file.
    NotListed,
}

/// The Codex app's own copy of the CLI, tried when `codex` isn't on PATH.
const APP_CODEX: &str = "/Applications/ChatGPT.app/Contents/Resources/codex-cli/bin/codex";

/// Codex executables to try, in order.
const CODEX: [&str; 2] = ["codex", APP_CODEX];

impl Approval {
    /// Stable name for JSON output.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Approved => "approved",
            Self::NotApproved => "not_approved",
            Self::ChangedSinceApproval => "changed_since_approval",
            Self::TurnedOff => "turned_off",
            Self::NotListed => "not_listed",
        }
    }
}

/// An advisory when Kedvio's Codex tool-call hook is installed but Codex won't run it.
pub fn check(adapters: &[&dyn ClientAdapter]) -> Option<DriftIssue> {
    if !codex_reads(&codex_home(adapters)?) {
        return None;
    }
    check_with(adapters, &CODEX.map(OsStr::new))
}

/// How Codex treats Kedvio's tool-call hook in `codex_home` (Codex's folder, `~/.codex`).
/// `None` when the hook isn't in Codex's hooks file or Codex can't be asked.
pub fn hook_approval(codex_home: &Path) -> Option<Approval> {
    if !codex_reads(codex_home) {
        return None;
    }
    ask(codex_home, &CODEX.map(OsStr::new))
}

/// [`check`] with the Codex executables to try, in order. The next one is tried only when the
/// previous one can't be started.
pub(crate) fn check_with(adapters: &[&dyn ClientAdapter], codex: &[&OsStr]) -> Option<DriftIssue> {
    let codex_home = codex_home(adapters)?;
    let description = match ask(&codex_home, codex)? {
        Approval::Approved => return None,
        Approval::NotApproved => {
            "Codex hasn't approved Kedvio's tool-call hook, so MCP tool calls from Codex aren't recorded. Approve it with Review hooks in the Codex app's message box, or with /hooks in the Codex CLI"
        }
        Approval::ChangedSinceApproval => {
            "Kedvio's tool-call hook changed since you approved it in Codex, so Codex won't run it until you approve it again. Use Review hooks in the Codex app's message box, or /hooks in the Codex CLI"
        }
        Approval::TurnedOff => {
            "Kedvio's tool-call hook is turned off in Codex, so MCP tool calls from Codex aren't recorded. Turn it on in Codex's hook settings or with /hooks in the Codex CLI"
        }
        Approval::NotListed => {
            "Codex doesn't list Kedvio's tool-call hook from its hooks file, so it won't run. Check that hooks are turned on in Codex"
        }
    };
    Some(DriftIssue::new(
        "tool_calls",
        "codex_hook_approval",
        DriftKind::Unverified,
        description,
        false,
    ))
}

/// Whether Codex uses `codex_home`. It reads hooks from `CODEX_HOME` when that is set, while
/// Kedvio writes them to `~/.codex`; asking about a folder Codex doesn't use would give a
/// wrong answer either way.
fn codex_reads(codex_home: &Path) -> bool {
    let Some(elsewhere) = std::env::var_os("CODEX_HOME").filter(|v| !v.is_empty()) else {
        return true;
    };
    let elsewhere = Path::new(&elsewhere);
    elsewhere == codex_home
        || matches!(
            (elsewhere.canonicalize(), codex_home.canonicalize()),
            (Ok(a), Ok(b)) if a == b
        )
}

/// Asks Codex about Kedvio's hook in `codex_home`, unless the hook isn't there.
fn ask(codex_home: &Path, codex: &[&OsStr]) -> Option<Approval> {
    let hooks = std::fs::read_to_string(codex_home.join("hooks.json")).ok()?;
    if !hooks.contains(HOOK_COMMAND) {
        return None;
    }
    approval(codex, codex_home)
}

/// Codex's folder, from the configuration file its adapter manages.
fn codex_home(adapters: &[&dyn ClientAdapter]) -> Option<PathBuf> {
    adapters
        .iter()
        .find(|adapter| adapter.id() == "codex")?
        .managed_files()
        .into_iter()
        .find(|path| path.file_name().is_some_and(|name| name == "config.toml"))?
        .parent()
        .map(Path::to_path_buf)
}

/// Asks Codex how it treats Kedvio's hook. `None` when Codex can't be asked or its answer
/// can't be read, so an old or missing Codex produces no advisory.
pub(crate) fn approval(codex: &[&OsStr], codex_home: &Path) -> Option<Approval> {
    let answer = list_hooks(codex, codex_home)?;
    let entries = answer.get("result")?.get("data")?.as_array()?;
    let reported_problems = entries.iter().any(|entry| {
        ["warnings", "errors"].iter().any(|field| {
            entry
                .get(field)
                .and_then(serde_json::Value::as_array)
                .is_some_and(|list| !list.is_empty())
        })
    });
    let hooks = entries
        .iter()
        .filter_map(|entry| entry.get("hooks")?.as_array())
        .flatten();
    let mut listed = false;
    for hook in hooks {
        let command = hook.get("command").and_then(|c| c.as_str()).unwrap_or("");
        if !command.contains(HOOK_COMMAND) {
            continue;
        }
        listed = true;
        let state = if hook.get("enabled").and_then(serde_json::Value::as_bool) == Some(false) {
            Approval::TurnedOff
        } else {
            match hook.get("trustStatus").and_then(|s| s.as_str())? {
                "trusted" | "managed" => Approval::Approved,
                "untrusted" => Approval::NotApproved,
                "modified" => Approval::ChangedSinceApproval,
                _ => return None,
            }
        };
        if state != Approval::Approved {
            return Some(state);
        }
    }
    if listed {
        Some(Approval::Approved)
    } else if reported_problems {
        // Codex couldn't read its hooks, for example a JSON error: its own warning says more
        // than a guess here would.
        None
    } else {
        Some(Approval::NotListed)
    }
}

/// Sends `initialize` and `hooks/list` to `codex app-server` over stdio and returns the
/// `hooks/list` response. Codex is stopped afterwards, answered or not.
fn list_hooks(codex: &[&OsStr], codex_home: &Path) -> Option<serde_json::Value> {
    let mut child = codex.iter().find_map(|program| {
        Command::new(program)
            .arg("app-server")
            .env("CODEX_HOME", codex_home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()
    })?;
    let answer = exchange(&mut child, codex_home);
    let _ = child.kill();
    let _ = child.wait();
    answer
}

fn exchange(child: &mut std::process::Child, codex_home: &Path) -> Option<serde_json::Value> {
    let cwd = codex_home.parent().unwrap_or(codex_home);
    let requests = [
        serde_json::json!({"id": 1, "method": "initialize", "params": {"clientInfo": {"name": "kedvio", "version": env!("CARGO_PKG_VERSION")}}}),
        serde_json::json!({"method": "initialized"}),
        serde_json::json!({"id": 2, "method": "hooks/list", "params": {"cwds": [cwd]}}),
    ];
    // Stdin stays open until the answer arrives: Codex stops when it closes.
    let mut stdin = child.stdin.take()?;
    for request in requests {
        writeln!(stdin, "{request}").ok()?;
    }
    stdin.flush().ok()?;
    let stdout = child.stdout.take()?;
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    let deadline = Instant::now() + ANSWER_WITHIN;
    loop {
        let left = deadline.checked_duration_since(Instant::now())?;
        let line = receiver.recv_timeout(left).ok()?;
        let Ok(message) = serde_json::from_str::<serde_json::Value>(&line) else {
            continue;
        };
        if message.get("id") == Some(&serde_json::json!(2)) {
            drop(stdin);
            return Some(message);
        }
    }
}

#[cfg(all(test, unix))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::clients::CodexAdapter;
    use std::os::unix::fs::PermissionsExt;

    /// A stand-in `codex` that answers `hooks/list` with `hooks` once asked.
    fn fake_codex(dir: &Path, hooks: &str) -> PathBuf {
        fake_codex_listing(dir, &format!(r#"{{"cwd":"/","hooks":{hooks}}}"#))
    }

    /// A stand-in `codex` that answers `hooks/list` with one `entry` of its `data`.
    fn fake_codex_listing(dir: &Path, entry: &str) -> PathBuf {
        let path = dir.join("codex");
        let reply = format!(r#"{{"id":2,"result":{{"data":[{entry}]}}}}"#);
        let script = format!(
            "#!/bin/sh\nwhile read -r line; do\n  case \"$line\" in\n    *hooks/list*) echo 'not json'; echo '{{\"method\":\"note\"}}'; echo '{reply}' ;;\n  esac\ndone\n"
        );
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    fn hook(status: &str, enabled: bool) -> String {
        format!(
            r#"[{{"command":"env KEDVIO_ROOT=/k /k/kedvio {HOOK_COMMAND}","enabled":{enabled},"trustStatus":"{status}"}}]"#
        )
    }

    fn setup(hooks_json: &str) -> (tempfile::TempDir, CodexAdapter) {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        std::fs::create_dir_all(home.join(".codex")).unwrap();
        std::fs::write(home.join(".codex/hooks.json"), hooks_json).unwrap();
        let adapter = CodexAdapter::new(home, temp.path().join("receipts"));
        (temp, adapter)
    }

    #[test]
    fn reports_each_state_codex_gives() {
        let temp = tempfile::tempdir().unwrap();
        let cases = [
            (hook("trusted", true), Approval::Approved),
            (hook("managed", true), Approval::Approved),
            (hook("untrusted", true), Approval::NotApproved),
            (hook("modified", true), Approval::ChangedSinceApproval),
            (hook("trusted", false), Approval::TurnedOff),
            (
                r#"[{"command":"other","enabled":true,"trustStatus":"untrusted"}]"#.to_string(),
                Approval::NotListed,
            ),
        ];
        for (hooks, expected) in cases {
            let codex = fake_codex(temp.path(), &hooks);
            assert_eq!(
                approval(&[codex.as_os_str()], temp.path()),
                Some(expected),
                "{hooks}"
            );
        }
    }

    #[test]
    fn an_unknown_status_or_a_missing_codex_says_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let codex = fake_codex(temp.path(), &hook("someday", true));
        assert_eq!(approval(&[codex.as_os_str()], temp.path()), None);
        let missing = temp.path().join("no-codex");
        assert_eq!(approval(&[missing.as_os_str()], temp.path()), None);
    }

    #[test]
    fn codex_is_asked_only_when_kedvio_hook_is_in_its_hooks_file() {
        let temp = tempfile::tempdir().unwrap();
        let codex = fake_codex(temp.path(), &hook("untrusted", true));
        let codex_home = temp.path().join(".codex");
        std::fs::create_dir_all(&codex_home).unwrap();
        assert_eq!(ask(&codex_home, &[codex.as_os_str()]), None);
        std::fs::write(codex_home.join("hooks.json"), format!("\"{HOOK_COMMAND}\"")).unwrap();
        assert_eq!(
            ask(&codex_home, &[codex.as_os_str()]),
            Some(Approval::NotApproved)
        );
        assert_eq!(Approval::NotApproved.as_str(), "not_approved");
    }

    #[test]
    fn hooks_codex_could_not_read_say_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let codex = fake_codex_listing(
            temp.path(),
            r#"{"cwd":"/","hooks":[],"warnings":["failed to parse hooks.json"],"errors":[]}"#,
        );
        assert_eq!(approval(&[codex.as_os_str()], temp.path()), None);
    }

    #[test]
    fn the_next_codex_is_tried_when_one_cannot_start() {
        let temp = tempfile::tempdir().unwrap();
        let codex = fake_codex(temp.path(), &hook("untrusted", true));
        let missing = temp.path().join("no-codex");
        assert_eq!(
            approval(&[missing.as_os_str(), codex.as_os_str()], temp.path()),
            Some(Approval::NotApproved)
        );
    }

    #[test]
    fn a_codex_that_never_answers_is_given_up_on() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("codex");
        std::fs::write(&path, "#!/bin/sh\nexec sleep 30\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let started = Instant::now();
        assert_eq!(approval(&[path.as_os_str()], temp.path()), None);
        assert!(started.elapsed() < ANSWER_WITHIN + Duration::from_secs(2));
    }

    #[test]
    fn advises_only_when_kedvio_hook_is_installed_and_not_run() {
        let installed = format!(
            r#"{{"hooks":{{"PostToolUse":[{{"hooks":[{{"command":"kedvio {HOOK_COMMAND}"}}]}}]}}}}"#
        );
        let (temp, adapter) = setup(&installed);
        let adapters: [&dyn ClientAdapter; 1] = [&adapter];

        let codex = fake_codex(temp.path(), &hook("untrusted", true));
        let issue = check_with(&adapters, &[codex.as_os_str()]).expect("advisory");
        assert_eq!(issue.tool_id, "tool_calls");
        assert_eq!(issue.component, "codex_hook_approval");
        assert_eq!(issue.kind, DriftKind::Unverified);
        assert!(!issue.repairable);
        assert!(issue.description.contains("Review hooks"));

        let codex = fake_codex(temp.path(), &hook("trusted", true));
        assert!(check_with(&adapters, &[codex.as_os_str()]).is_none());

        // Without Kedvio's hook in the file, Codex isn't asked at all.
        let (temp, adapter) = setup(r#"{"hooks":{}}"#);
        let adapters: [&dyn ClientAdapter; 1] = [&adapter];
        let codex = fake_codex(temp.path(), &hook("untrusted", true));
        assert!(check_with(&adapters, &[codex.as_os_str()]).is_none());
    }
}
