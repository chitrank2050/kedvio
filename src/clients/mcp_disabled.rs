//! Explicit disablement for clients that remove MCP registrations when disabled.

use std::path::{Path, PathBuf};

use crate::core::error::KedvioError;

fn path(receipts: &Path, client: &str, server: &str) -> PathBuf {
    let encode = |value: &str| -> String {
        value
            .bytes()
            .map(|byte| {
                if byte.is_ascii_alphanumeric() || byte == b'-' {
                    char::from(byte).to_string()
                } else {
                    format!("%{byte:02X}")
                }
            })
            .collect()
    };
    receipts.join(format!("{}_{}.disabled", encode(client), encode(server)))
}

pub(super) fn recorded(receipts: &Path, client: &str, server: &str) -> Result<bool, KedvioError> {
    match std::fs::read(path(receipts, client, server)) {
        Ok(bytes) if bytes == b"disabled\n" => Ok(true),
        Ok(_) => Err(KedvioError::Other("Invalid MCP disablement record".into())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

/// The client's settings from just before `server` was switched off, which hold what the user had
/// added to it. Other backups are replaced by every change, so they can't be relied on for this.
pub(super) fn before(backup: &Path) -> PathBuf {
    let mut name = std::ffi::OsString::from("before-off-");
    name.push(backup.file_name().unwrap_or_default());
    backup.with_file_name(name)
}

/// `removed` is the backup the removal made, if there was a server to remove.
pub(super) fn record(
    receipts: &Path,
    client: &str,
    server: &str,
    backup: &Path,
    removed: bool,
) -> Result<(), KedvioError> {
    if removed {
        crate::config::back_up(backup, &before(backup))?;
    }
    let path = path(receipts, client, server);
    std::fs::create_dir_all(receipts)?;
    crate::config::atomic_write(&path, b"disabled\n")?;
    Ok(())
}

pub(super) fn clear(
    receipts: &Path,
    client: &str,
    server: &str,
    backup: &Path,
) -> Result<(), KedvioError> {
    let _ = std::fs::remove_file(before(backup));
    match std::fs::remove_file(path(receipts, client, server)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}
