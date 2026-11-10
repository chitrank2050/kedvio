//! Bounded passive compatibility inspection of a checksum-verified executable.

use super::{error::Error, models::Inspection};
use crate::core::paths::KedvioPaths;
use rustix::process::{Pid, Signal, WaitId, WaitIdOptions, kill_process_group, waitid};
use std::{
    io::Read,
    os::unix::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

pub(super) fn inspect(
    paths: &KedvioPaths,
    home: &Path,
    executable: &Path,
    version: &str,
) -> Result<(), Error> {
    inspect_with_deadline(paths, home, executable, version, Duration::from_secs(10))
}

fn inspect_with_deadline(
    paths: &KedvioPaths,
    home: &Path,
    executable: &Path,
    version: &str,
    timeout: Duration,
) -> Result<(), Error> {
    let mut child = Command::new(executable)
        .args(["inspect", "--json"])
        .env_clear()
        .env("HOME", home)
        .env("KEDVIO_ROOT", &paths.root)
        .env("PATH", "/usr/bin:/bin")
        .env("LANG", "C")
        .current_dir(home)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(|_| Error::InvalidRelease)?;
    let Some(pid) = i32::try_from(child.id()).ok().and_then(Pid::from_raw) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Error::InvalidRelease);
    };
    let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
        stop(&mut child, pid);
        return Err(Error::InvalidRelease);
    };
    let output = std::thread::Builder::new()
        .spawn(move || {
            let mut bytes = Vec::new();
            stdout
                .take(2 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)
                .map(|_| bytes)
        })
        .map_err(|_| {
            stop(&mut child, pid);
            Error::InvalidRelease
        })?;
    let errors = std::thread::Builder::new().spawn(move || {
        let mut bytes = Vec::new();
        stderr
            .take(32 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let errors = match errors {
        Ok(errors) => errors,
        Err(_) => {
            stop(&mut child, pid);
            let _ = output.join();
            return Err(Error::InvalidRelease);
        }
    };
    let deadline = Instant::now() + timeout;
    let terminal = loop {
        // Keep the leader unreaped until group cleanup, so its PID cannot be reused.
        match waitid(
            WaitId::Pid(pid),
            WaitIdOptions::EXITED | WaitIdOptions::NOWAIT | WaitIdOptions::NOHANG,
        ) {
            Ok(Some(status)) => break status.exit_status() == Some(0),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            _ => break false,
        }
    };
    stop(&mut child, pid);
    let stdout = output
        .join()
        .map_err(|_| Error::InvalidRelease)?
        .map_err(|_| Error::InvalidRelease)?;
    let stderr = errors
        .join()
        .map_err(|_| Error::InvalidRelease)?
        .map_err(|_| Error::InvalidRelease)?;
    if !terminal || stdout.len() > 2 * 1024 * 1024 || stderr.len() > 32 * 1024 {
        return Err(Error::InvalidRelease);
    }
    let report: Inspection = serde_json::from_slice(&stdout).map_err(|_| Error::InvalidRelease)?;
    if report.schema != 1
        || report.management_schema != Some(1)
        || report.cache_schema != 1
        || report.core_version != version
        || !report.executable.is_absolute()
        || !report.root.is_absolute()
        || report
            .executable
            .canonicalize()
            .map_err(|_| Error::InvalidRelease)?
            != executable
                .canonicalize()
                .map_err(|_| Error::InvalidRelease)?
        || report
            .root
            .canonicalize()
            .map_err(|_| Error::InvalidRelease)?
            != paths
                .root
                .canonicalize()
                .map_err(|_| Error::InvalidRelease)?
    {
        return Err(Error::InvalidRelease);
    }
    Ok(())
}

fn stop(child: &mut std::process::Child, pid: Pid) {
    let _ = kill_process_group(pid, Signal::KILL);
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn compatibility_probe_bounds_timeout_and_cleans_descendant_pipes() {
        let fixture = tempfile::tempdir().unwrap();
        let paths = KedvioPaths::from_root(fixture.path().join("state"));
        std::fs::create_dir(&paths.root).unwrap();
        let executable = fixture.path().join("probe");
        let payload = serde_json::json!({
            "schema":1,"management_schema":1,"cache_schema":1,"core_version":"synthetic",
            "executable":executable,"root":paths.root,"integrations":[],
            "consent":{"ordinary":"not_enabled","claude":"disabled","codex":"disabled"}
        })
        .to_string();
        let quoted = format!("'{}'", payload.replace('\'', "'\\''"));
        std::fs::write(
            &executable,
            format!("#!/bin/sh\n/bin/sleep 30 &\nprintf '%s' {quoted}\n"),
        )
        .unwrap();
        std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
        let started = Instant::now();
        inspect_with_deadline(
            &paths,
            fixture.path(),
            &executable,
            "synthetic",
            Duration::from_secs(2),
        )
        .unwrap();
        assert!(started.elapsed() < Duration::from_secs(2));
        std::fs::write(&executable, "#!/bin/sh\n/bin/sleep 30\n").unwrap();
        let started = Instant::now();
        assert!(
            inspect_with_deadline(
                &paths,
                fixture.path(),
                &executable,
                "synthetic",
                Duration::from_millis(60)
            )
            .is_err()
        );
        assert!(started.elapsed() < Duration::from_secs(2));
    }
}
