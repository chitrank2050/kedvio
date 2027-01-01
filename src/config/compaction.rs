//! Private snapshots for explicitly embedded tool metadata; configuration bytes are not usage.
use crate::core::error::KedvioError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

const LIMIT: u64 = 1024 * 1024;
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    schema: u8,
    path: PathBuf,
    original: String,
    compacted: String,
}
fn invalid() -> KedvioError {
    KedvioError::InvalidConfig("Compaction snapshot unavailable or changed; configuration and recovery backup retained for manual inspection".into())
}
fn hash(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}
fn read(path: &Path) -> Result<Option<Vec<u8>>, KedvioError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    if !metadata.is_file() || metadata.len() > LIMIT {
        return Err(invalid());
    }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err(invalid());
    }
    Ok(Some(bytes))
}
fn create(path: &Path, bytes: &[u8]) -> Result<(), KedvioError> {
    let mut temporary = tempfile::Builder::new()
        .prefix(".kedvio-compact-recovery-")
        .tempfile_in(path.parent().ok_or_else(invalid)?)?;
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    temporary.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(())
}

pub(crate) fn run(
    path: &Path,
    receipts: &Path,
    client: &str,
    compact: Option<bool>,
) -> Result<usize, KedvioError> {
    #[cfg(not(unix))]
    {
        let _ = (path, receipts, compact);
        return Err(KedvioError::UnsupportedOperation {
            client: client.into(),
            operation: "verified configuration compaction".into(),
        });
    }
    #[cfg(unix)]
    run_unix(path, receipts, client, compact)
}

#[cfg(unix)]
fn run_unix(
    path: &Path,
    receipts: &Path,
    client: &str,
    compact: Option<bool>,
) -> Result<usize, KedvioError> {
    // Settings kept elsewhere and linked here: change the real file and leave the link alone.
    let linked = match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_symlink() => Some(fs::canonicalize(path)?),
        _ => None,
    };
    let path = linked.as_deref().unwrap_or(path);
    let backup = receipts.join(format!("{client}_compact_backup.bak"));
    let receipt = receipts.join(format!("{client}_compact_receipt.json"));
    let saved = read(&backup)?;
    let record = read(&receipt)?;
    let current = read(path)?;
    if saved.is_some() || record.is_some() {
        let saved = saved.ok_or_else(invalid)?;
        let record: Receipt =
            serde_json::from_slice(&record.ok_or_else(invalid)?).map_err(|_| invalid())?;
        if record.schema != 1 || record.path != path || record.original != hash(&saved) {
            return Err(invalid());
        }
        let current = current.ok_or_else(invalid)?;
        let digest = hash(&current);
        if digest != record.compacted && digest != record.original {
            return Err(invalid());
        }
        if compact.is_some() {
            if digest == record.compacted {
                return Ok(0);
            }
            return Err(invalid());
        }
        if digest != record.original {
            replace(path, &current, &saved, || {})?;
        }
        // Remove receipt last: a missing backup then fails safely on the next invocation.
        fs::remove_file(&backup)?;
        fs::remove_file(&receipt)?;
        return Ok(0);
    }
    let Some(aggressive) = compact else {
        return Ok(0);
    };
    let Some(current) = current else { return Ok(0) };
    // TOML registrations do not contain the MCP server's dynamically advertised schemas.
    if client == "codex" {
        return Ok(0);
    }
    let text = std::str::from_utf8(&current).map_err(|_| invalid())?;
    if text.trim().is_empty() {
        return Ok(0);
    }
    let document = super::json::document::Document::parse(text)?;
    let updated = document.compact_embedded_tools(aggressive)?;
    if updated.as_bytes() == current {
        return Ok(0);
    }
    if updated.len() as u64 > LIMIT {
        return Err(invalid());
    }
    fs::create_dir_all(receipts)?;
    create(&backup, &current)?;
    let record = Receipt {
        schema: 1,
        path: path.into(),
        original: hash(&current),
        compacted: hash(updated.as_bytes()),
    };
    create(&receipt, &serde_json::to_vec(&record)?)?;
    replace(path, &current, updated.as_bytes(), || {})?;
    Ok(current.len().saturating_sub(updated.len()))
}

#[cfg(unix)]
fn replace(
    path: &Path,
    expected: &[u8],
    updated: &[u8],
    before_exchange: impl FnOnce(),
) -> Result<(), KedvioError> {
    use std::os::unix::fs::MetadataExt;
    let parent = fs::File::open(path.parent().ok_or_else(invalid)?)?;
    let name = path.file_name().ok_or_else(invalid)?;
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() {
        return Err(invalid());
    }
    let mut staged = tempfile::Builder::new()
        .prefix(".kedvio-compact-recovery-")
        .tempfile_in(path.parent().ok_or_else(invalid)?)?;
    staged.write_all(updated)?;
    staged.as_file().set_permissions(metadata.permissions())?;
    staged.as_file().sync_all()?;
    if read(path)?.as_deref() != Some(expected) {
        return Err(invalid());
    }
    before_exchange();
    // From the exchange onward, an error must retain displaced bytes rather than
    // let a temporary-file destructor delete a concurrent writer's configuration.
    let (file, staging_path) = staged.keep().map_err(|e| e.error)?;
    let staging_name = staging_path.file_name().ok_or_else(invalid)?;
    rustix::fs::renameat_with(
        &parent,
        staging_name,
        &parent,
        name,
        rustix::fs::RenameFlags::EXCHANGE,
    )
    .map_err(std::io::Error::from)?;
    let displaced = fs::symlink_metadata(&staging_path)?;
    if read(&staging_path).ok().flatten().as_deref() != Some(expected)
        || displaced.dev() != metadata.dev()
        || displaced.ino() != metadata.ino()
    {
        let own = file.metadata()?;
        let live = fs::symlink_metadata(path)?;
        if live.dev() == own.dev()
            && live.ino() == own.ino()
            && read(path)?.as_deref() == Some(updated)
        {
            rustix::fs::renameat_with(
                &parent,
                staging_name,
                &parent,
                name,
                rustix::fs::RenameFlags::EXCHANGE,
            )
            .map_err(std::io::Error::from)?;
            // Keep both inodes: a writer may still hold either file descriptor.
        }
        return Err(invalid());
    }
    if read(path)?.as_deref() != Some(updated) {
        return Err(invalid());
    }
    // An external client can still write the displaced inode through an already-open
    // descriptor. Keep its name so a successful exchange never deletes those edits.
    eprintln!(
        "  Retained displaced configuration for recovery: {}",
        staging_path.display()
    );
    parent.sync_all()?;
    Ok(())
}

#[cfg(all(test, unix))]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    #[test]
    fn writer_holding_old_descriptor_retains_its_later_edit() {
        use std::io::{Seek, SeekFrom};
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config");
        fs::write(&path, b"original").unwrap();
        let mut writer = fs::OpenOptions::new().write(true).open(&path).unwrap();
        replace(&path, b"original", b"compacted", || {}).unwrap();
        writer.seek(SeekFrom::Start(0)).unwrap();
        writer.write_all(b"later client edit").unwrap();
        writer.sync_all().unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"compacted");
        let retained: Vec<_> = fs::read_dir(directory.path())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".kedvio-compact-recovery-")
            })
            .collect();
        assert_eq!(retained.len(), 1);
        assert_eq!(fs::read(retained[0].path()).unwrap(), b"later client edit");
    }

    #[test]
    fn blank_settings_have_nothing_to_compact() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("opencode.json");
        fs::write(&path, b"\n").unwrap();
        let receipts = directory.path().join("receipts");
        assert_eq!(run(&path, &receipts, "opencode", Some(false)).unwrap(), 0);
        assert_eq!(fs::read(&path).unwrap(), b"\n");
        assert!(!receipts.exists());
    }

    #[test]
    fn concurrent_replacement_at_exchange_is_restored() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config");
        fs::write(&path, b"original").unwrap();
        let result = replace(&path, b"original", b"compacted", || {
            fs::write(&path, b"concurrent edit").unwrap();
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&path).unwrap(), b"concurrent edit");
    }
}
