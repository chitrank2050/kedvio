//! Output of a program that may hang, print without end or leave children behind.

use std::io::Read;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// How long to keep reading after the program ended. What it printed is already waiting by then,
/// so output still open belongs to something it left running.
const GRACE: Duration = Duration::from_millis(250);

/// Runs `command` without input and returns what it printed. Returns `None` if it can't start,
/// fails, prints more than `max` bytes or takes longer than `limit`. Whatever still runs or holds
/// its output open by then is stopped.
pub(crate) fn output_within(command: &mut Command, limit: Duration, max: u64) -> Option<Vec<u8>> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command.spawn().ok()?;
    let Some(mut stdout) = child.stdout.take() else {
        stop(&mut child);
        return None;
    };
    let output = Arc::new(Mutex::new(Vec::new()));
    let (sender, receiver) = mpsc::sync_channel(1);
    let shared = Arc::clone(&output);
    let _reader = thread::spawn(move || {
        let mut buffer = [0; 8192];
        let result = loop {
            match stdout.read(&mut buffer) {
                Ok(0) => break Ok(()),
                Ok(read) => {
                    let Ok(mut output) = shared.lock() else {
                        return;
                    };
                    output.extend_from_slice(&buffer[..read]);
                    if output.len() as u64 > max {
                        break Ok(());
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => break Err(error),
            }
        };
        let _ = sender.send(result);
    });
    let deadline = Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                match receiver.recv_timeout(GRACE) {
                    Ok(Ok(())) => {}
                    Err(RecvTimeoutError::Timeout) => stop(&mut child),
                    Ok(Err(_)) | Err(RecvTimeoutError::Disconnected) => return None,
                }
                let output = std::mem::take(&mut *output.lock().ok()?);
                return (status.success() && output.len() as u64 <= max).then_some(output);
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
