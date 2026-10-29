//! Clients may attach stdio using Unix stream socket pairs rather than FIFOs.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]
use std::{
    io::{BufRead, BufReader, Write},
    os::{fd::OwnedFd, unix::net::UnixStream},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
struct Reap(Child);
impl Drop for Reap {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
#[test]
fn unix_stream_stdio_negotiates_lists_and_exits_on_half_closed_input() {
    let temp = tempfile::tempdir().unwrap();
    let (mut input, child_input) = UnixStream::pair().unwrap();
    let (output, child_output) = UnixStream::pair().unwrap();
    output
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .args(["serve", "--mcp", "--root"])
        .arg(temp.path())
        .env("KEDVIO_ROOT", temp.path().join("state"))
        .stdin(Stdio::from(OwnedFd::from(child_input)))
        .stdout(Stdio::from(OwnedFd::from(child_output)))
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut child = Reap(child);
    let mut output = BufReader::new(output);
    writeln!(input,"{}",serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"socket-pair-test","version":"1"}}})).unwrap();
    let mut line = String::new();
    assert!(
        output.read_line(&mut line).unwrap() > 0,
        "socket-backed stdio closed before initialization"
    );
    let value: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(value["result"]["protocolVersion"], "2025-11-25");
    writeln!(input,"{{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}}\n{{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\",\"params\":{{}}}}").unwrap();
    line.clear();
    output.read_line(&mut line).unwrap();
    let value: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(value["result"]["tools"].as_array().unwrap().len(), 3);
    input.shutdown(std::net::Shutdown::Write).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        assert!(
            Instant::now() < deadline,
            "socket peer EOF did not stop session"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}
