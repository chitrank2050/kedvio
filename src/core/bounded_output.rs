//! Output of a program that may hang, print without end or leave children behind.

use std::io::Read;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// Runs `command` without input and returns what it printed. Returns `None` if it can't start,
/// fails, prints more than `max` bytes or takes longer than `limit`, in which case it is stopped
/// together with everything it started.
pub(crate) fn output_within(command: &mut Command, limit: Duration, max: u64) -> Option<Vec<u8>> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command.spawn().ok()?;
    let Some(stdout) = child.stdout.take() else {
        stop(&mut child);
        return None;
    };
    let (sender, receiver) = mpsc::sync_channel(1);
    let _reader = thread::spawn(move || {
        let mut limited = stdout.take(max + 1);
        let mut bytes = Vec::new();
        let result = limited.read_to_end(&mut bytes).map(|_| bytes);
        let _ = sender.send(result);
    });
    let deadline = Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let remaining = deadline.saturating_duration_since(Instant::now());
                let Ok(Ok(output)) = receiver.recv_timeout(remaining) else {
                    stop(&mut child);
                    return None;
                };
                if !status.success() || output.len() as u64 > max {
                    return None;
                }
                return Some(output);
            }
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            Ok(None) | Err(_) => {
                stop(&mut child);
                return None;
            }
        }
    }
}

fn stop(child: &mut Child) {
    #[cfg(unix)]
    crate::core::process_group::kill(child.id());
    let _ = child.kill();
    let _ = child.wait();
}
