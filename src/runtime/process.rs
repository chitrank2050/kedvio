//! Bounded execution of managed runtime version checks.

use std::path::Path;
use std::process::{Output, Stdio};
use std::time::Duration;

use crate::core::error::KedvioError;
use tokio::io::AsyncReadExt;

pub(crate) async fn version_output(path: &Path, timeout: Duration) -> Result<Output, KedvioError> {
    let mut child = tokio::process::Command::new(path)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| KedvioError::RuntimeSetup("Runtime stdout unavailable".into()))?;
    let mut stderr = child
        .stderr
        .take()
        .ok_or_else(|| KedvioError::RuntimeSetup("Runtime stderr unavailable".into()))?;
    let mut stdout_bytes = Vec::new();
    let mut stderr_bytes = Vec::new();
    let result = tokio::time::timeout(timeout, async {
        tokio::try_join!(
            child.wait(),
            stdout.read_to_end(&mut stdout_bytes),
            stderr.read_to_end(&mut stderr_bytes)
        )
    })
    .await;
    match result {
        Ok(Ok((status, _, _))) => Ok(Output {
            status,
            stdout: stdout_bytes,
            stderr: stderr_bytes,
        }),
        Ok(Err(error)) => {
            child.kill().await?;
            Err(error.into())
        }
        Err(_) => {
            // Tokio kill waits for termination, so no child or blocking worker survives.
            child.kill().await?;
            Err(KedvioError::RuntimeSetup(format!(
                "Runtime smoke test timed out after {} seconds. {}",
                timeout.as_secs(),
                if cfg!(target_os = "macos") {
                    "Check macOS Gatekeeper or reinstall the runtime."
                } else {
                    "Reinstall the runtime."
                }
            )))
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    #[tokio::test]
    async fn timeout_terminates_and_reaps_child() {
        let temp = tempfile::tempdir().unwrap();
        let script = temp.path().join("runtime");
        let pid_file = temp.path().join("pid");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\necho $$ > '{}'\nexec sleep 30\n",
                pid_file.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        // A busy machine can take over a second to start the script, so allow longer until it has.
        for seconds in [1, 2, 4, 8] {
            let result = version_output(&script, Duration::from_secs(seconds)).await;
            assert!(result.is_err());
            if pid_file.exists() {
                break;
            }
        }
        let pid = std::fs::read_to_string(pid_file).unwrap();
        let alive = Command::new("kill")
            .args(["-0", pid.trim()])
            .output()
            .unwrap()
            .status
            .success();
        assert!(!alive, "Timed-out runtime process is still alive");
    }
}
