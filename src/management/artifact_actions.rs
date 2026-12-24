//! Bounded descriptor-relative artifact discovery and explicit content reads.

use super::error::Error;
use crate::core::paths::KedvioPaths;
use crate::state::artifacts::{ArtifactStore, Limits};
use rustix::fs::{self, AtFlags, Mode, OFlags};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read};

fn directory(paths: &KedvioPaths) -> Result<Option<File>, Error> {
    match std::fs::symlink_metadata(&paths.root) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Error::Storage),
        Ok(_) => (),
    }
    let root = super::private::directory(&paths.root, false)?;
    match fs::openat(
        &root,
        "artifacts",
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(fd) => {
            use std::os::unix::fs::MetadataExt;
            let directory = File::from(fd);
            let metadata = directory.metadata().map_err(|_| Error::Storage)?;
            if metadata.uid() != rustix::process::getuid().as_raw() || metadata.mode() & 0o022 != 0
            {
                return Err(Error::UnsafePath);
            }
            Ok(Some(directory))
        }
        Err(rustix::io::Errno::NOENT) => Ok(None),
        Err(_) => Err(Error::UnsafePath),
    }
}

fn ids(directory: &File) -> Result<Vec<String>, Error> {
    let mut ids = Vec::new();
    let entries = fs::Dir::read_from(directory).map_err(|_| Error::Storage)?;
    let mut seen = 0;
    for entry in entries {
        let entry = entry.map_err(|_| Error::Storage)?;
        if matches!(entry.file_name().to_bytes(), b"." | b"..") {
            continue;
        }
        seen += 1;
        // 524,288 outputs, at two files each: the largest limit holds that many averaging 1 KB.
        if seen > 1_048_576 {
            return Err(Error::Storage);
        }
        let Ok(name) = entry.file_name().to_str() else {
            continue;
        };
        let Some(id) = name.strip_suffix(".log") else {
            continue;
        };
        if id.len() == 64
            && id
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            ids.push(id.to_owned());
        }
    }
    ids.sort();
    Ok(ids)
}

pub(super) fn storage(paths: &KedvioPaths) -> Result<Value, Error> {
    let mut count = 0_u64;
    let mut bytes = 0_u64;
    if let Some(directory) = directory(paths)? {
        for id in ids(&directory)? {
            let name = format!("{id}.log");
            let stat = match fs::statat(&directory, name.as_str(), AtFlags::SYMLINK_NOFOLLOW) {
                // Caught while a clean-up was removing it: no longer a stored output.
                Ok(stat) if stat.st_nlink == 0 => continue,
                Ok(stat) => stat,
                // An automatic clean-up removed it since it was listed.
                Err(rustix::io::Errno::NOENT) => continue,
                Err(_) => return Err(Error::Storage),
            };
            if fs::FileType::from_raw_mode(stat.st_mode) != fs::FileType::RegularFile
                || stat.st_nlink != 1
                || stat.st_size < 0
            {
                return Err(Error::UnsafePath);
            }
            count += 1;
            bytes = bytes
                .checked_add(stat.st_size as u64)
                .ok_or(Error::Storage)?;
        }
    }
    let limits = ArtifactStore::new(&paths.artifacts).limits().ok();
    let default = Limits::default();
    Ok(json!({
        "artifactCount": count,
        "artifactBytes": bytes,
        "defaultRetentionDays": default.days,
        "defaultMaxMb": default.max_mb,
        // Without readable limits nothing is deleted automatically.
        "automaticCleanup": limits.is_some(),
        "retentionDays": limits.map(|limits| limits.days),
        "maxMb": limits.map(|limits| limits.max_mb),
        "retentionDaysRange": [Limits::DAYS.start(), Limits::DAYS.end()],
        "maxMbRange": [Limits::MAX_MB.start(), Limits::MAX_MB.end()],
    }))
}

pub(super) fn artifact(paths: &KedvioPaths, prefix: &str) -> Result<Value, Error> {
    if !(8..=64).contains(&prefix.len()) || !prefix.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Error::InvalidArtifact);
    }
    let prefix = prefix.to_ascii_lowercase();
    let directory = directory(paths)?.ok_or(Error::InvalidArtifact)?;
    let matches: Vec<_> = ids(&directory)?
        .into_iter()
        .filter(|id| id.starts_with(&prefix))
        .collect();
    if matches.len() != 1 {
        return Err(Error::InvalidArtifact);
    }
    let id = &matches[0];
    let name = format!("{id}.log");
    let file = File::from(
        fs::openat(
            &directory,
            name.as_str(),
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|_| Error::UnsafePath)?,
    );
    let metadata = file.metadata().map_err(|_| Error::Storage)?;
    use std::os::unix::fs::MetadataExt;
    if !metadata.is_file()
        || metadata.nlink() != 1
        || metadata.uid() != rustix::process::getuid().as_raw()
    {
        return Err(Error::UnsafePath);
    }
    const LIMIT: usize = 1024 * 1024;
    if metadata.len() > LIMIT as u64 {
        return Err(Error::ArtifactTooLarge);
    }
    let mut bytes = Vec::new();
    file.take(LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Storage)?;
    if bytes.len() > LIMIT {
        return Err(Error::ArtifactTooLarge);
    }
    if hex::encode(Sha256::digest(&bytes)) != *id {
        return Err(Error::InvalidArtifact);
    }
    let content = String::from_utf8(bytes).map_err(|_| Error::InvalidArtifact)?;
    Ok(json!({"id": id, "byteCount": content.len(), "content": content}))
}

#[derive(Clone, PartialEq, Eq, serde::Serialize)]
struct Evidence {
    device: u64,
    inode: u64,
    size: u64,
    modified: (i64, i64),
    changed: (i64, i64),
    mode: u32,
}
fn evidence(directory: &File, name: &str) -> Result<Option<Evidence>, Error> {
    use std::os::unix::fs::MetadataExt;
    let file = match fs::openat(
        directory,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    ) {
        Ok(fd) => File::from(fd),
        Err(rustix::io::Errno::NOENT) => return Ok(None),
        Err(_) => return Err(Error::UnsafePath),
    };
    let metadata = file.metadata().map_err(|_| Error::Storage)?;
    if !metadata.is_file()
        || metadata.nlink() != 1
        || metadata.uid() != rustix::process::getuid().as_raw()
    {
        return Err(Error::UnsafePath);
    }
    Ok(Some(Evidence {
        device: metadata.dev(),
        inode: metadata.ino(),
        size: metadata.len(),
        modified: (metadata.mtime(), metadata.mtime_nsec()),
        changed: (metadata.ctime(), metadata.ctime_nsec()),
        mode: metadata.mode(),
    }))
}
struct Candidate {
    id: String,
    log: Evidence,
    metadata: Option<Evidence>,
    selected: bool,
}
fn candidates(directory: &File, days: u64, max_mb: u64) -> Result<Vec<Candidate>, Error> {
    let age = days.checked_mul(86400).ok_or(Error::InvalidPlan)?;
    let quota = max_mb.checked_mul(1024 * 1024).ok_or(Error::InvalidPlan)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| Error::Storage)?
        .as_secs();
    let mut result = Vec::new();
    let mut total = 0_u64;
    let ids = ids(directory)?;
    // Far more than a plan can hold, so there is no point in reading them all.
    if ids.len() > 16_384 {
        return Err(Error::PlanTooLarge);
    }
    for id in ids {
        let log = evidence(directory, &format!("{id}.log"))?.ok_or(Error::StalePlan)?;
        let metadata = evidence(directory, &format!("{id}.meta.json"))?;
        let size = log
            .size
            .checked_add(metadata.as_ref().map_or(0, |value| value.size))
            .ok_or(Error::Storage)?;
        total = total.checked_add(size).ok_or(Error::Storage)?;
        let selected =
            days == 0 || (log.modified.0 >= 0 && now.saturating_sub(log.modified.0 as u64) > age);
        if selected {
            total = total.saturating_sub(size);
        }
        result.push(Candidate {
            id,
            log,
            metadata,
            selected,
        });
    }
    result.sort_by(|a, b| {
        a.log
            .modified
            .cmp(&b.log.modified)
            .then_with(|| a.id.cmp(&b.id))
    });
    for candidate in &mut result {
        if !candidate.selected && total > quota {
            candidate.selected = true;
            total = total.saturating_sub(
                candidate.log.size + candidate.metadata.as_ref().map_or(0, |value| value.size),
            );
        }
    }
    result.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(result)
}
fn fingerprints(candidates: &[Candidate]) -> Result<Vec<super::plan::Fingerprint>, Error> {
    let mut result = Vec::new();
    for candidate in candidates {
        for (suffix, evidence) in [
            ("log", Some(&candidate.log)),
            ("meta.json", candidate.metadata.as_ref()),
        ] {
            result.push(super::plan::Fingerprint {
                root: true,
                path: std::path::Path::new("artifacts").join(format!("{}.{suffix}", candidate.id)),
                sha256: Some(hex::encode(Sha256::digest(
                    serde_json::to_vec(&(candidate.selected, evidence))
                        .map_err(|_| Error::Storage)?,
                ))),
            });
        }
    }
    Ok(result)
}
pub(super) fn preflight(
    paths: &KedvioPaths,
    days: u64,
    max_mb: u64,
) -> Result<Vec<super::plan::Fingerprint>, Error> {
    match directory(paths)? {
        Some(directory) => fingerprints(&candidates(&directory, days, max_mb)?),
        None => {
            days.checked_mul(86400).ok_or(Error::InvalidPlan)?;
            max_mb.checked_mul(1024 * 1024).ok_or(Error::InvalidPlan)?;
            Ok(Vec::new())
        }
    }
}
pub(super) fn effects(
    paths: &KedvioPaths,
    days: u64,
    max_mb: u64,
) -> Result<Vec<super::plan::Effect>, Error> {
    let selected = match directory(paths)? {
        Some(directory) => candidates(&directory, days, max_mb)?
            .into_iter()
            .filter(|candidate| candidate.selected)
            .count(),
        None => 0,
    };
    Ok(vec![super::plan::Effect {
        path: paths.artifacts.clone(),
        change: format!(
            "Move {selected} reviewed artifact(s) out of the active store into a private recovery backup under {}. Preserve new/replaced entries and all measurement/source data. This does not reclaim the backup's disk space or schedule background cleanup",
            paths.backups.display()
        ),
        network: false,
    }])
}
pub(super) fn apply(
    paths: &KedvioPaths,
    days: u64,
    max_mb: u64,
    expected: &[super::plan::Fingerprint],
    result: &mut super::apply::OperationResult,
) -> Result<(), Error> {
    let Some(directory) = directory(paths)? else {
        return if expected.is_empty() {
            Ok(())
        } else {
            Err(Error::StalePlan)
        };
    };
    let candidates = candidates(&directory, days, max_mb)?;
    if fingerprints(&candidates)? != expected {
        return Err(Error::StalePlan);
    }
    let root = super::private::directory(&paths.root, false)?;
    let backups = super::private::child(&root, "backups", true)?;
    let backup = super::private::child(&backups, &format!("artifacts-{}", result.id), true)?;
    let store = super::storage::Store::open(paths)?;
    for candidate in candidates
        .into_iter()
        .filter(|candidate| candidate.selected)
    {
        if store
            .read::<bool>("cancellations", &result.id)?
            .unwrap_or(false)
        {
            return Err(Error::Cancelled);
        }
        for (suffix, expected) in [
            ("log", Some(candidate.log)),
            ("meta.json", candidate.metadata),
        ] {
            let name = format!("{}.{suffix}", candidate.id);
            if evidence(&directory, &name)? != expected {
                return Err(Error::StalePlan);
            }
            let Some(expected) = expected else {
                continue;
            };
            fs::renameat_with(
                &directory,
                name.as_str(),
                &backup,
                name.as_str(),
                fs::RenameFlags::NOREPLACE,
            )
            .map_err(|_| Error::Storage)?;
            // Renaming can change ctime; identity, size, mode and mtime must still match.
            let moved = evidence(&backup, &name)?.ok_or(Error::Storage)?;
            if moved.device != expected.device
                || moved.inode != expected.inode
                || moved.size != expected.size
                || moved.modified != expected.modified
                || moved.mode != expected.mode
            {
                let _ = fs::renameat_with(
                    &backup,
                    name.as_str(),
                    &directory,
                    name.as_str(),
                    fs::RenameFlags::NOREPLACE,
                );
                return Err(Error::StalePlan);
            }
            result.committed.push(format!("artifact_backup:{name}"));
            store.write("operations", &result.id, result)?;
        }
    }
    directory.sync_all().map_err(|_| Error::Storage)?;
    backup.sync_all().map_err(|_| Error::Storage)?;
    Ok(())
}

pub(super) fn recent_ids(paths: &KedvioPaths, limit: usize) -> Result<Vec<String>, Error> {
    let Some(directory) = directory(paths)? else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for id in ids(&directory)? {
        if let Some(evidence) = evidence(&directory, &format!("{id}.log"))? {
            found.push((evidence.modified, id));
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    Ok(found
        .into_iter()
        .take(limit.min(20))
        .map(|(_, id)| id)
        .collect())
}
