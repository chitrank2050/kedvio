//! Bounded payload identity checks against the approved Git tree.
use crate::core::error::KedvioError;
use std::{collections::BTreeMap, path::PathBuf};

#[derive(PartialEq, Eq)]
pub(super) struct FileIdentity {
    pub(super) mode: u32,
    pub(super) blob: String,
}

pub(super) type Manifest = BTreeMap<PathBuf, FileIdentity>;

fn mismatch() -> KedvioError {
    KedvioError::Other("Ponytail payload differs from the approved Git tree; preserve custom files and inspect native plugin state before retrying".into())
}

#[cfg(unix)]
pub(super) fn verify(
    root: &std::path::Path,
    expected: &Manifest,
    repository: bool,
    hash: &mut impl FnMut(Vec<u8>) -> Result<String, KedvioError>,
) -> Result<(), KedvioError> {
    use rustix::fs::{self, Mode, OFlags};
    let directory = std::fs::File::from(
        fs::open(
            root,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|_| mismatch())?,
    );
    let mut seen = std::collections::BTreeSet::new();
    let mut budget = (0usize, 0usize);
    walk(
        &directory,
        std::path::Path::new(""),
        expected,
        repository,
        hash,
        &mut seen,
        &mut budget,
    )?;
    if seen.len() != expected.len() {
        return Err(mismatch());
    }
    Ok(())
}

#[cfg(unix)]
fn walk(
    directory: &std::fs::File,
    relative: &std::path::Path,
    expected: &Manifest,
    repository: bool,
    hash: &mut impl FnMut(Vec<u8>) -> Result<String, KedvioError>,
    seen: &mut std::collections::BTreeSet<PathBuf>,
    budget: &mut (usize, usize),
) -> Result<(), KedvioError> {
    use rustix::fs::{self, Mode, OFlags};
    use std::{io::Read, os::unix::fs::MetadataExt};
    if relative.components().count() > 16 {
        return Err(mismatch());
    }
    for entry in fs::Dir::read_from(directory).map_err(|_| mismatch())? {
        let entry = entry.map_err(|_| mismatch())?;
        let name = entry.file_name();
        if matches!(name.to_bytes(), b"." | b"..") {
            continue;
        }
        budget.0 += 1;
        if budget.0 > 256 {
            return Err(mismatch());
        }
        let name = name.to_str().map_err(|_| mismatch())?;
        let path = relative.join(name);
        let file = std::fs::File::from(
            fs::openat(
                directory,
                name,
                OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(|_| mismatch())?,
        );
        let metadata = file.metadata()?;
        if metadata.is_dir() {
            if relative.as_os_str().is_empty() && name == ".git" && repository {
                continue;
            }
            // Claude keeps one marker here for each session that uses the plugin.
            if relative.as_os_str().is_empty() && name == ".in_use" && !repository {
                for marker in fs::Dir::read_from(&file).map_err(|_| mismatch())? {
                    let marker = marker.map_err(|_| mismatch())?;
                    let name = marker.file_name();
                    if !matches!(name.to_bytes(), b"." | b"..") && !is_session_marker(&file, name) {
                        return Err(mismatch());
                    }
                }
                continue;
            }
            if !expected
                .keys()
                .any(|expected_path| expected_path.starts_with(&path))
            {
                return Err(mismatch());
            }
            walk(&file, &path, expected, repository, hash, seen, budget)?;
        } else if relative.as_os_str().is_empty() && name == ".orphaned_at" && !repository {
            // Claude leaves this timestamp in a plugin's folder after the plugin is removed.
            let mut stamp = Vec::new();
            (&file).take(33).read_to_end(&mut stamp)?;
            if !metadata.is_file() || stamp.len() > 32 || !stamp.iter().all(u8::is_ascii_digit) {
                return Err(mismatch());
            }
        } else {
            let identity = expected.get(&path).ok_or_else(mismatch)?;
            if !metadata.is_file()
                || metadata.len() > 1_048_576
                || metadata.mode() & 0o777 != identity.mode
            {
                return Err(mismatch());
            }
            let mut bytes = Vec::new();
            (&file).take(1_048_577).read_to_end(&mut bytes)?;
            budget.1 = budget.1.checked_add(bytes.len()).ok_or_else(mismatch)?;
            if bytes.len() > 1_048_576
                || budget.1 > 2_097_152
                || bytes.len() as u64 != metadata.len()
                || hash(bytes)? != identity.blob
            {
                return Err(mismatch());
            }
            seen.insert(path);
        }
    }
    Ok(())
}

/// Whether `name` is a small regular file that is named after, and records, one process ID.
#[cfg(unix)]
fn is_session_marker(directory: &std::fs::File, name: &std::ffi::CStr) -> bool {
    use rustix::fs::{self, Mode, OFlags};
    use std::io::Read;
    let Some(pid) = name.to_str().ok().and_then(|name| name.parse::<u32>().ok()) else {
        return false;
    };
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let Ok(file) = fs::openat(directory, name, flags, Mode::empty()).map(std::fs::File::from)
    else {
        return false;
    };
    let mut bytes = Vec::new();
    file.metadata().is_ok_and(|metadata| metadata.is_file())
        && file.take(1025).read_to_end(&mut bytes).is_ok()
        && bytes.len() <= 1024
        && serde_json::from_slice::<serde_json::Value>(&bytes)
            .is_ok_and(|marker| marker["pid"] == pid)
}

#[cfg(not(unix))]
pub(super) fn verify(
    _: &std::path::Path,
    _: &Manifest,
    _: bool,
    _: &mut impl FnMut(Vec<u8>) -> Result<String, KedvioError>,
) -> Result<(), KedvioError> {
    Err(mismatch())
}
