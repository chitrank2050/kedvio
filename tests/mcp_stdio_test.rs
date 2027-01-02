//! Process-level scoped MCP protocol, access, redaction and lifecycle regressions.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    time::Duration,
};
struct Session {
    child: Child,
    input: Option<ChildStdin>,
    output: Receiver<Value>,
    errors: Receiver<String>,
    reader_closed: Receiver<()>,
}
impl Session {
    fn start(root: &Path, state: &Path, ids: &[String]) -> Self {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kedvio"));
        command
            .env("KEDVIO_ROOT", state)
            .args(["--verbose", "serve", "--mcp", "--root"])
            .arg(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for id in ids {
            command.arg("--artifact-id").arg(id);
        }
        let mut child = command.spawn().unwrap();
        let input = child.stdin.take();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        let (tx, output) = mpsc::sync_channel(1);
        let (etx, errors) = mpsc::channel();
        let (closed_tx, reader_closed) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let line = line.unwrap();
                let value =
                    serde_json::from_str(&line).unwrap_or_else(|_| json!({"invalid_stdout":line}));
                if tx.send(value).is_err() {
                    break;
                }
            }
            let _ = closed_tx.send(());
        });
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                if etx.send(line.unwrap()).is_err() {
                    break;
                }
            }
        });
        Self {
            child,
            input,
            output,
            errors,
            reader_closed,
        }
    }
    fn raw(&mut self, bytes: &[u8]) {
        self.input.as_mut().unwrap().write_all(bytes).unwrap();
        self.input.as_mut().unwrap().flush().unwrap();
    }
    fn send(&mut self, value: Value) {
        let mut bytes = serde_json::to_vec(&value).unwrap();
        bytes.push(b'\n');
        self.raw(&bytes);
    }
    fn recv(&self) -> Value {
        self.output.recv_timeout(Duration::from_secs(4)).unwrap()
    }
    fn initialize(&mut self) {
        self.send(json!({"jsonrpc":"2.0","id":"init","method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}));
        let value = self.recv();
        assert_eq!(value["result"]["protocolVersion"], "2025-11-25");
        assert!(value["result"]["capabilities"]["tools"].is_object());
        self.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
    }
    fn call(&mut self, name: &str, args: Value) -> Value {
        self.send(json!({"jsonrpc":"2.0","id":"call","method":"tools/call","params":{"name":name,"arguments":args}}));
        self.recv()
    }
    fn exit(&mut self) {
        self.input.take();
        self.wait_open();
    }
    fn wait_open(&mut self) {
        let start = std::time::Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
fn text(value: &Value) -> &str {
    value["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("missing tool content: {value}"))
}
fn fixture() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("workspace");
    std::fs::create_dir(&root).unwrap();
    let state = tmp.path().join("state");
    (tmp, root, state)
}
#[test]
fn read_only_tools_redact_preserve_ids_and_never_enable_metrics() {
    let (_tmp, root, state) = fixture();
    let secret = format!("sk-ant-{}", "a".repeat(80));
    std::fs::write(
        root.join("lib.rs"),
        format!("pub fn core() {{}}\nconst API_KEY: &str = \"{secret}\";\n"),
    )
    .unwrap();
    std::fs::write(
        root.join("main.rs"),
        "use crate::lib::core;\npub fn main() { core(); }\n",
    )
    .unwrap();
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    server.send(json!({"jsonrpc":"2.0","id":42,"method":"tools/list","params":{}}));
    let list = server.recv();
    assert_eq!(list["id"], 42);
    assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 3);
    for (name, args) in [
        ("kedvio_outline", json!({"path":"lib.rs"})),
        ("kedvio_pack", json!({"format":"json"})),
        ("kedvio_map", json!({})),
    ] {
        let value = server.call(name, args);
        assert_ne!(value["result"]["isError"], true, "{name}: {value}");
        assert!(!text(&value).contains(&secret));
        assert!(text(&value).contains("lib.rs"));
        assert!(serde_json::to_vec(&value).unwrap().len() < 2 * 1024 * 1024);
    }
    let denied = server.call("kedvio_pack", json!({"no_redact":true}));
    assert_eq!(denied["error"]["code"], -32602);
    assert!(
        !state.exists(),
        "MCP must not create app state or enable telemetry"
    );
    server.exit();
}
#[test]
fn framing_notifications_initialization_and_unknown_methods_are_explicit() {
    let (_tmp, root, state) = fixture();
    let mut server = Session::start(&root, &state, &[]);
    server.send(json!({"jsonrpc":"2.0","id":0,"method":"ping"}));
    assert_eq!(server.recv()["error"]["code"], -32002);
    server.initialize();
    server.raw(b"not-json\n");
    let error = server.recv();
    assert_eq!(error["error"]["code"], -32700);
    assert!(error["id"].is_null());
    let mut oversized = vec![b'x'; 70 * 1024];
    oversized.extend_from_slice(b"\n");
    server.raw(&oversized);
    assert_eq!(server.recv()["error"]["code"], -32600);
    server.send(json!({"jsonrpc":"2.0","method":"notifications/not-supported"}));
    server.send(json!({"jsonrpc":"2.0","id":"unknown","method":"missing/method"}));
    let error = server.recv();
    assert_eq!(error["id"], "unknown");
    assert_eq!(error["error"]["code"], -32601);
    server.send(json!({"jsonrpc":"2.0","id":7,"method":"ping"}));
    assert_eq!(server.recv()["id"], 7);
    server.exit();
}
#[test]
fn root_escapes_symlinks_hardlinks_and_special_files_never_read_private_content() {
    let (tmp, root, state) = fixture();
    let outside = tmp.path().join("private.rs");
    std::fs::write(&outside, "PRIVATE_OUTSIDE_SENTINEL").unwrap();
    std::os::unix::fs::symlink(&outside, root.join("link.rs")).unwrap();
    std::fs::hard_link(&outside, root.join("hard.rs")).unwrap();
    assert!(
        Command::new("mkfifo")
            .arg(root.join("pipe.rs"))
            .status()
            .unwrap()
            .success()
    );
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    for path in [
        "../private.rs",
        "/etc/passwd",
        "link.rs",
        "hard.rs",
        "pipe.rs",
    ] {
        let value = server.call("kedvio_outline", json!({"path":path}));
        assert_eq!(value["result"]["isError"], true);
        assert!(!value.to_string().contains("PRIVATE_OUTSIDE_SENTINEL"));
        assert!(!value.to_string().contains(tmp.path().to_str().unwrap()));
    }
    let held = tmp.path().join("held");
    std::fs::rename(&root, &held).unwrap();
    std::fs::create_dir(&root).unwrap();
    std::fs::write(root.join("private.rs"), "PRIVATE_REPLACEMENT_SENTINEL").unwrap();
    let value = server.call("kedvio_outline", json!({"path":"private.rs"}));
    assert_eq!(value["result"]["isError"], true);
    assert!(!value.to_string().contains("PRIVATE_REPLACEMENT_SENTINEL"));
    server.exit();
}
#[test]
fn expand_requires_exact_independent_grants_and_verifies_integrity() {
    use kedvio::state::artifacts::ArtifactStore;
    let (_tmp, root, state) = fixture();
    let store = ArtifactStore::new(state.join("artifacts"));
    let artifact = store.store("Original artifact text", None, None).unwrap();
    let mut server = Session::start(&root, &state, std::slice::from_ref(&artifact.id));
    server.initialize();
    server.send(json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}));
    assert_eq!(
        server.recv()["result"]["tools"].as_array().unwrap().len(),
        4
    );
    assert_eq!(
        text(&server.call("kedvio_expand", json!({"artifact_id":artifact.id}))),
        "Original artifact text"
    );
    assert_eq!(
        server.call("kedvio_expand", json!({"artifact_id":"b".repeat(64)}))["result"]["isError"],
        true
    );
    assert!(
        server.call("kedvio_expand", json!({"artifact_id":artifact.short_id()}))["error"]
            .is_object()
    );
    std::fs::write(store.log_path(&artifact.id), "PRIVATE_TAMPER_SENTINEL").unwrap();
    let value = server.call("kedvio_expand", json!({"artifact_id":artifact.id}));
    assert_eq!(value["result"]["isError"], true);
    assert!(!value.to_string().contains("PRIVATE_TAMPER_SENTINEL"));
    server.exit();
}
#[test]
fn work_and_token_budgets_fail_without_truncated_success() {
    let (_tmp, root, state) = fixture();
    std::fs::write(root.join("big.rs"), "pub fn core() {}\n".repeat(17000)).unwrap();
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    let value = server.call("kedvio_pack", json!({}));
    assert_eq!(value["result"]["isError"], true);
    assert!(text(&value).contains("limit"));
    std::fs::write(root.join("big.rs"), "pub fn core() {}\n").unwrap();
    let value = server.call("kedvio_pack", json!({"max_tokens":1}));
    assert_eq!(value["result"]["isError"], true);
    assert!(text(&value).contains("budget"));
    server.exit();
}

fn heavy(root: &Path) {
    let source = "pub fn recurring() { let x = 1; }\n".repeat(7000);
    for i in 0..16 {
        std::fs::write(root.join(format!("m{i}.rs")), &source).unwrap();
    }
}
fn alive(pid: u32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success()
}
fn gone(pid: u32) {
    let start = std::time::Instant::now();
    while alive(pid) {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "worker {pid} remained alive"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn active(server: &mut Session) -> u32 {
    server.send(json!({"jsonrpc":"2.0","id":"long","method":"tools/call","params":{"name":"kedvio_map","arguments":{}}}));
    let line = server.errors.recv_timeout(Duration::from_secs(3)).unwrap();
    line.strip_prefix("MCP worker started pid=")
        .unwrap()
        .parse()
        .unwrap()
}
#[test]
fn cancellation_stops_and_reaps_active_work_and_session_remains_usable() {
    let (_tmp, root, state) = fixture();
    heavy(&root);
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    let pid = active(&mut server);
    assert!(alive(pid));
    server.send(json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":"long","reason":"test"}}));
    gone(pid);
    server.send(json!({"jsonrpc":"2.0","id":"after","method":"ping"}));
    let mut ping = false;
    for _ in 0..2 {
        let value = server.recv();
        if value["id"] == "after" {
            ping = true;
            break;
        }
    }
    assert!(ping);
    server.exit();
}
#[test]
fn cancelled_requests_free_their_slots_once_and_are_never_answered() {
    let cancel = |server: &mut Session, id: &str| {
        server.send(
            json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":id}}),
        );
    };
    let outline = |id: &str| json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":"kedvio_outline","arguments":{"path":"m0.rs"}}});
    let (_tmp, root, state) = fixture();
    heavy(&root);
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    // Twice as many as there are slots, each cancelled twice while its worker runs.
    for _ in 0..16 {
        let pid = active(&mut server);
        cancel(&mut server, "long");
        cancel(&mut server, "long");
        gone(pid);
        // The ID can be used again once its slot is free.
        let mut value = Value::Null;
        for _ in 0..100 {
            server.send(outline("long"));
            value = server.recv();
            if value["error"]["code"] != -32000 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(value["id"], "long");
        assert!(text(&value).contains("recurring"), "{value}");
        let _ = server.errors.recv_timeout(Duration::from_secs(3)).unwrap();
    }
    // Cancelled before the work starts, after it finished, and never sent.
    for i in 0..16 {
        let id = format!("early{i}");
        let mut frames = serde_json::to_vec(&outline(&id)).unwrap();
        frames.extend_from_slice(b"\n{\"jsonrpc\":\"2.0\",\"method\":\"notifications/cancelled\",\"params\":{\"requestId\":\"");
        frames.extend_from_slice(id.as_bytes());
        frames.extend_from_slice(b"\"}}\n");
        server.raw(&frames);
        cancel(&mut server, "unknown");
        server.send(json!({"jsonrpc":"2.0","id":"ping","method":"ping"}));
        let value = server.recv();
        assert!(
            value["id"] == "ping" && value["result"].is_object(),
            "{value}"
        );
        cancel(&mut server, "ping");
    }
    // Every slot is free again: eight requests fit at once.
    for i in 0..8 {
        server.send(json!({"jsonrpc":"2.0","id":i,"method":"ping"}));
    }
    for _ in 0..8 {
        assert!(server.recv()["result"].is_object());
    }
    server.exit();
}
#[test]
fn eof_and_termination_reap_workers_and_end_the_session() {
    for terminate in [false, true] {
        let (_tmp, root, state) = fixture();
        heavy(&root);
        let mut server = Session::start(&root, &state, &[]);
        server.initialize();
        let pid = active(&mut server);
        assert!(alive(pid));
        if terminate {
            assert!(
                Command::new("kill")
                    .args(["-TERM", &server.child.id().to_string()])
                    .status()
                    .unwrap()
                    .success()
            );
        } else {
            server.input.take();
        }
        gone(pid);
        if terminate {
            server.wait_open();
        } else {
            server.exit();
        }
    }
}
#[test]
fn one_active_worker_has_no_unbounded_tool_queue() {
    let (_tmp, root, state) = fixture();
    heavy(&root);
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    let pid = active(&mut server);
    assert!(alive(pid));
    server.send(json!({"jsonrpc":"2.0","id":"busy","method":"tools/call","params":{"name":"kedvio_map","arguments":{}}}));
    let value = server.recv();
    assert_eq!(value["id"], "busy");
    assert_eq!(value["result"]["isError"], true);
    assert!(text(&value).contains("busy"));
    server.input.take();
    gone(pid);
    server.exit();
}
#[test]
fn ignores_are_local_deterministic_and_default_exclusions_can_be_overridden() {
    let (_tmp, root, state) = fixture();
    std::fs::create_dir(root.join("target")).unwrap();
    std::fs::write(root.join("target/kept.rs"), "pub fn kept() {}\n").unwrap();
    std::fs::write(root.join(".gitignore"), "hidden.rs\n").unwrap();
    std::fs::write(root.join(".kedvioignore"), "!target/\n").unwrap();
    std::fs::write(root.join("hidden.rs"), "IGNORED_SENTINEL").unwrap();
    std::fs::write(root.join("binary"), [255, 254, 253]).unwrap();
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    let a = server.call("kedvio_pack", json!({"format":"json"}));
    let b = server.call("kedvio_pack", json!({"format":"json"}));
    assert_eq!(text(&a), text(&b));
    let files: Value = serde_json::from_str(text(&a)).unwrap();
    assert!(
        files
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["path"] == "target/kept.rs")
    );
    assert!(!text(&a).contains("IGNORED_SENTINEL"));
    assert!(
        !files
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["path"] == "binary")
    );
    server.exit();
}
#[test]
fn an_excluded_folder_stays_excluded_when_asked_for_by_name() {
    let (_tmp, root, state) = fixture();
    for dir in ["private/deep", "src/generated", "src/kept", "dist", ".git"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
        std::fs::write(root.join(dir).join("a.rs"), "pub fn sentinel() {}\n").unwrap();
    }
    std::fs::write(root.join(".kedvioignore"), "private/\n/src/kept/b.rs\n").unwrap();
    std::fs::write(root.join("src/.gitignore"), "generated/\n").unwrap();
    std::fs::write(root.join("src/kept/b.rs"), "pub fn hidden() {}\n").unwrap();
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    for tool in ["kedvio_pack", "kedvio_map"] {
        for path in [
            "private",
            "private/deep",
            "./private",
            "src/generated",
            ".git",
            ".GIT",
        ] {
            let answer = server.call(tool, json!({ "path": path }));
            assert!(
                !answer.to_string().contains("sentinel"),
                "{tool} {path}: {answer}"
            );
        }
        for path in ["src/kept", "dist"] {
            let answer = server.call(tool, json!({ "path": path }));
            assert!(
                text(&answer).contains("sentinel"),
                "{tool} {path}: {answer}"
            );
            assert!(!text(&answer).contains("hidden"), "{tool} {path}: {answer}");
        }
    }
    let answer = server.call("kedvio_outline", json!({"path": ".git/a.rs"}));
    assert!(!answer.to_string().contains("sentinel"), "{answer}");
    server.exit();
}
/// The command line follows a linked `.kedvioignore`. The server follows no links, so it refuses
/// instead of sending what the file leaves out.
#[test]
fn a_linked_kedvioignore_is_not_skipped_silently() {
    let (tmp, root, state) = fixture();
    std::fs::write(root.join("hidden.rs"), "pub fn sentinel() {}\n").unwrap();
    let rules = tmp.path().join("shared-rules");
    std::fs::write(&rules, "hidden.rs\n").unwrap();
    std::os::unix::fs::symlink(&rules, root.join(".kedvioignore")).unwrap();
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    for tool in ["kedvio_pack", "kedvio_map"] {
        let answer = server.call(tool, json!({}));
        assert_eq!(answer["result"]["isError"], true, "{tool}: {answer}");
        assert!(!answer.to_string().contains("sentinel"), "{tool}: {answer}");
    }
    server.exit();
}
#[test]
fn linked_worktrees_below_the_selected_path_are_skipped_but_submodules_are_kept() {
    let (_tmp, root, state) = fixture();
    for (directory, git_file) in [
        ("worktrees/copy", "gitdir: /repo/.git/worktrees/copy\n"),
        (
            "worktrees/library",
            "gitdir: ../../.git/modules/worktrees/library\n",
        ),
        ("malformed", "not a git file\n"),
    ] {
        let directory = root.join(directory);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join(".git"), git_file).unwrap();
        std::fs::write(directory.join("a.rs"), "pub fn item() {}\n").unwrap();
    }
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    for name in ["kedvio_pack", "kedvio_map"] {
        let result = server.call(name, json!({}));
        assert_ne!(result["result"]["isError"], true, "{name}: {result}");
        assert!(text(&result).contains("worktrees/library/a.rs"), "{name}");
        assert!(text(&result).contains("malformed/a.rs"), "{name}");
        assert!(!text(&result).contains("worktrees/copy"), "{name}");
    }
    let selected = server.call(
        "kedvio_pack",
        json!({"path":"worktrees/copy","format":"json"}),
    );
    let files: Value = serde_json::from_str(text(&selected)).unwrap();
    assert_eq!(files[0]["path"], "a.rs", "{files}");
    server.exit();
}
#[test]
fn startup_never_infers_roots_and_rejects_symlink_roots() {
    let (tmp, root, state) = fixture();
    for args in [
        vec!["serve", "--mcp"],
        vec!["serve", "--root", root.to_str().unwrap()],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .env("KEDVIO_ROOT", &state)
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
    }
    let alias = tmp.path().join("alias");
    std::os::unix::fs::symlink(&root, &alias).unwrap();
    let mut server = Session::start(&alias, &state, &[]);
    let status = server.child.wait().unwrap();
    assert!(!status.success());
    assert!(
        server
            .output
            .recv_timeout(Duration::from_millis(100))
            .is_err()
    );
}

#[test]
fn unsolicited_responses_do_not_consume_request_admission() {
    let (_tmp, root, state) = fixture();
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    for id in 100..112 {
        server.send(json!({"jsonrpc":"2.0","id":id,"result":{}}));
    }
    server.send(json!({"jsonrpc":"2.0","id":"usable","method":"ping"}));
    assert_eq!(server.recv()["id"], "usable");
    server.exit();
}
#[test]
fn request_shaped_initialized_message_receives_error_without_advancing_state() {
    let (_tmp, root, state) = fixture();
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    server.send(
        json!({"jsonrpc":"2.0","id":"not-a-notification","method":"notifications/initialized"}),
    );
    let value = server.recv();
    assert_eq!(value["id"], "not-a-notification");
    assert!(value["error"].is_object());
    server.exit();
}

#[test]
fn broken_stdout_stops_active_work_without_leaving_a_worker() {
    let (_tmp, root, state) = fixture();
    heavy(&root);
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    let pid = active(&mut server);
    assert!(alive(pid));
    drop(std::mem::replace(&mut server.output, mpsc::channel().1));
    server.send(json!({"jsonrpc":"2.0","id":"close-reader","method":"ping"}));
    server
        .reader_closed
        .recv_timeout(Duration::from_secs(2))
        .unwrap();
    assert!(alive(pid));
    server.send(json!({"jsonrpc":"2.0","id":"broken-writer","method":"ping"}));
    gone(pid);
    server.exit();
}
#[test]
fn concurrent_directory_replacement_cannot_escape_the_granted_descriptor() {
    let (tmp, root, state) = fixture();
    let inner = root.join("src");
    std::fs::create_dir(&inner).unwrap();
    std::fs::write(inner.join("file.rs"), "pub fn allowed() {}\n").unwrap();
    let outside = tmp.path().join("private");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("file.rs"), "PRIVATE_RACE_SENTINEL").unwrap();
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    let held = root.join("held");
    let swap = std::thread::spawn(move || {
        for _ in 0..150 {
            std::fs::rename(&inner, &held).unwrap();
            std::os::unix::fs::symlink(&outside, &inner).unwrap();
            std::thread::sleep(Duration::from_millis(1));
            std::fs::remove_file(&inner).unwrap();
            std::fs::rename(&held, &inner).unwrap();
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    for _ in 0..20 {
        let value = server.call("kedvio_outline", json!({"path":"src/file.rs"}));
        assert!(!value.to_string().contains("PRIVATE_RACE_SENTINEL"));
        if value["result"]["isError"] != true {
            assert!(text(&value).contains("allowed"));
        }
    }
    swap.join().unwrap();
    server.exit();
}
#[test]
fn file_count_depth_and_encoded_outline_limits_fail_explicitly() {
    for case in 0..3 {
        let (_tmp, root, state) = fixture();
        match case {
            0 => {
                for i in 0..257 {
                    std::fs::write(root.join(format!("f{i}.rs")), "pub fn a(){}\n").unwrap();
                }
            }
            1 => {
                let mut deep = root.clone();
                for _ in 0..33 {
                    deep = deep.join("nested");
                    std::fs::create_dir(&deep).unwrap();
                }
            }
            _ => {
                std::fs::write(root.join("big.py"), "def f():0\n".repeat(27000)).unwrap();
            }
        }
        let mut server = Session::start(&root, &state, &[]);
        server.initialize();
        let value = if case == 2 {
            server.call("kedvio_outline", json!({"path":"big.py"}))
        } else {
            server.call("kedvio_pack", json!({}))
        };
        assert_eq!(value["result"]["isError"], true, "case={case}: {value}");
        assert!(text(&value).contains("limit"));
        assert!(serde_json::to_vec(&value).unwrap().len() < 2 * 1024 * 1024);
        server.exit();
    }
}

#[test]
fn a_large_workspace_can_be_mapped_but_still_has_a_limit() {
    let (_tmp, root, state) = fixture();
    for i in 0..300 {
        std::fs::write(root.join(format!("f{i}.rs")), "pub fn a(){}\n").unwrap();
    }
    let source = |bytes: usize| format!("pub fn b(){{}}\n//{}\n", "x".repeat(bytes));
    std::fs::write(root.join("large.rs"), source(300 * 1024)).unwrap();
    std::fs::write(root.join("oversized.rs"), source(1024 * 1024)).unwrap();
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    let value = server.call("kedvio_map", json!({"max_tokens":16000}));
    assert_ne!(value["result"]["isError"], true, "{value}");
    assert!(text(&value).contains("large.rs"));
    assert!(
        text(&value).contains(r#"Left out 1 source file too large to read: ["oversized.rs"]"#),
        "{value}"
    );
    assert!(!text(&value).contains("\"oversized.rs\" rank="));

    for i in 300..2100 {
        std::fs::write(root.join(format!("f{i}.rs")), "pub fn a(){}\n").unwrap();
    }
    let value = server.call("kedvio_map", json!({"max_tokens":16000}));
    assert_eq!(value["result"]["isError"], true, "{value}");
    assert!(text(&value).contains("narrower path"));
    server.exit();
}

#[test]
fn completed_response_releases_admission_before_the_next_reused_id() {
    let (_tmp, root, state) = fixture();
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    for _ in 0..150 {
        server.send(json!({"jsonrpc":"2.0","id":"reused","method":"ping"}));
        let value = server.recv();
        assert_eq!(value["id"], "reused", "{value}");
        assert!(value.get("result").is_some(), "{value}");
    }
    server.exit();
}

#[test]
fn fresh_overloaded_requests_keep_their_own_ids() {
    let (_tmp, root, state) = fixture();
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    for id in 0..150 {
        server.send(json!({"jsonrpc":"2.0","id":id,"method":"ping"}));
    }
    let mut ids = std::collections::BTreeSet::new();
    for _ in 0..150 {
        let value = server.recv();
        assert!(value["id"].is_i64(), "{value}");
        ids.insert(value["id"].as_i64().unwrap());
    }
    assert_eq!(ids.len(), 150);
    server.exit();
}

#[test]
fn partial_frames_survive_interleaved_responses_without_suffix_reinterpretation() {
    let (_tmp, root, state) = fixture();
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    server.send(json!({"jsonrpc":"2.0","id":"first","method":"ping"}));
    server.raw(b"{\"jsonrpc\":\"2.0\",\"id\":\"second\",");
    assert_eq!(server.recv()["id"], "first");
    server.raw(b"\"method\":\"ping\"}\n");
    assert_eq!(server.recv()["id"], "second");
    let mut oversized = vec![b'x'; 70000];
    oversized.extend_from_slice(b"{\"jsonrpc\":\"2.0\",\"id\":\"suffix\",\"method\":\"ping\"}\n");
    server.raw(&oversized);
    assert!(server.recv()["id"].is_null());
    server.send(json!({"jsonrpc":"2.0","id":"after","method":"ping"}));
    assert_eq!(server.recv()["id"], "after");
    server.exit();
}
#[test]
fn a_full_stdout_pipe_cannot_keep_the_session_alive_forever() {
    let (_tmp, root, state) = fixture();
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    // The bounded test reader stops draining after its first queued response.
    // Keep both pipes open while output fills, proving the service write/runtime
    // deadlines rather than helping it exit by closing stdin or stdout.
    let mut flood = Vec::new();
    for id in 0..1000 {
        let mut line =
            serde_json::to_vec(&json!({"jsonrpc":"2.0","id":id,"method":"tools/list"})).unwrap();
        line.push(b'\n');
        flood.extend(line);
    }
    let start = std::time::Instant::now();
    let _ = server.input.as_mut().unwrap().write_all(&flood);
    server.wait_open();
    assert!(start.elapsed() < Duration::from_secs(4));
}

#[test]
fn workspace_grants_never_substitute_for_exact_artifact_grants() {
    use kedvio::state::artifacts::ArtifactStore;
    let (_tmp, root, _state) = fixture();
    let state = root.join("manager-state");
    let store = ArtifactStore::new(state.join("artifacts"));
    let artifact = store.store("PRIVATE_HISTORY_SENTINEL", None, None).unwrap();
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    for (name, args) in [
        ("kedvio_pack", json!({"path":"manager-state/artifacts"})),
        ("kedvio_map", json!({"path":"manager-state/artifacts"})),
        (
            "kedvio_outline",
            json!({"path":format!("manager-state/artifacts/{}.log",artifact.id)}),
        ),
    ] {
        let value = server.call(name, args);
        assert_eq!(value["result"]["isError"], true, "{name}: {value}");
        assert!(!value.to_string().contains("PRIVATE_HISTORY_SENTINEL"));
    }
    let value = server.call("kedvio_pack", json!({"format":"json"}));
    assert_ne!(value["result"]["isError"], true);
    assert!(!text(&value).contains("PRIVATE_HISTORY_SENTINEL"));
    assert!(!text(&value).contains(&artifact.id));
    // The pinned cache identity stays excluded even if its directory is moved.
    std::fs::rename(store.dir(), root.join("relocated-cache")).unwrap();
    let denied = server.call(
        "kedvio_outline",
        json!({"path":format!("relocated-cache/{}.log",artifact.id)}),
    );
    assert_eq!(denied["result"]["isError"], true);
    let packed = server.call("kedvio_pack", json!({"format":"json"}));
    assert_ne!(packed["result"]["isError"], true);
    assert!(!text(&packed).contains("PRIVATE_HISTORY_SENTINEL"));
    assert!(!text(&packed).contains(&artifact.id));
    server.exit();
}

#[test]
fn an_artifact_store_created_after_startup_stays_private() {
    use kedvio::state::artifacts::ArtifactStore;
    let (_tmp, root, _state) = fixture();
    let state = root.join("manager-state");
    std::fs::create_dir(&state).unwrap();
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    let store = ArtifactStore::new(state.join("artifacts"));
    let artifact = store.store("PRIVATE_HISTORY_SENTINEL", None, None).unwrap();
    // On a case-insensitive disk these spellings open the same folder; elsewhere they fail.
    for (name, path) in [
        ("kedvio_pack", "manager-state/Artifacts".to_string()),
        ("kedvio_pack", "MANAGER-STATE".to_string()),
        (
            "kedvio_outline",
            format!("manager-state/ARTIFACTS/{}.log", artifact.id),
        ),
    ] {
        let value = server.call(name, json!({"path": path}));
        assert!(
            !value.to_string().contains("PRIVATE_HISTORY_SENTINEL"),
            "{name} {path}: {value}"
        );
    }
    server.exit();
}

#[test]
fn source_expressions_are_not_reinterpreted_as_configuration_secrets() {
    let (_temp, root, state) = fixture();
    let source = "def auth(password: bytes | str) -> str:\n    password = str(password)\n    return password\n";
    std::fs::write(root.join("auth.py"), source).unwrap();
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    let packed = server.call("kedvio_pack", json!({"format":"json"}));
    assert_ne!(packed["result"]["isError"], true, "{packed}");
    let files: Value = serde_json::from_str(text(&packed)).unwrap();
    assert_eq!(files[0]["content"], source);
    for (name, arguments) in [
        ("kedvio_outline", json!({"path":"auth.py"})),
        ("kedvio_map", json!({})),
    ] {
        let response = server.call(name, arguments);
        assert_ne!(response["result"]["isError"], true, "{response}");
        assert!(text(&response).contains("password"));
        assert!(!text(&response).contains("REDACTED_SECRET"));
    }
    server.exit();
}

#[test]
fn prose_that_reads_like_an_assignment_does_not_fail_an_outline() {
    let (_temp, root, state) = fixture();
    // Joined into one line, the apostrophes enclose the declaration between them.
    let source = "/// It isn't stored.\n/// Pass reset_token: ResetToken here.\n/// That's all.\npub fn reset() {}\n";
    std::fs::write(root.join("reset.rs"), source).unwrap();
    let mut server = Session::start(&root, &state, &[]);
    server.initialize();
    let response = server.call("kedvio_outline", json!({"path":"reset.rs"}));
    assert!(text(&response).contains("pub fn reset()"), "{response}");
    server.exit();
}

#[test]
fn outlines_are_recorded_only_with_consent_and_name_the_client() {
    let (_tmp, root, state) = fixture();
    let source = format!("pub fn core() {{\n{}}}\n", "    work();\n".repeat(200));
    std::fs::write(root.join("lib.rs"), &source).unwrap();
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(state.join("metrics.enabled"), "enabled\n").unwrap();
    let mut server = Session::start(&root, &state, &[]);
    server.send(json!({"jsonrpc":"2.0","id":"init","method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"codex-mcp-client","version":"1"}}}));
    server.recv();
    server.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
    let value = server.call("kedvio_outline", json!({"path":"lib.rs"}));
    let shown = text(&value).len();
    // Neither a refused path nor another tool counts as an outline.
    server.call("kedvio_outline", json!({"path":"missing.rs"}));
    server.call("kedvio_map", json!({}));
    server.exit();
    let ledger = std::fs::read_to_string(state.join("metrics.jsonl")).unwrap();
    let events: Vec<Value> = ledger
        .lines()
        .skip(1)
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(events.len(), 1, "{ledger}");
    assert_eq!(events[0]["client"], "codex");
    assert_eq!(events[0]["source"], "outline");
    assert_eq!(events[0]["input_bytes"], source.len());
    assert_eq!(events[0]["output_bytes"], shown);
    assert!(!ledger.contains("lib.rs"));
}
