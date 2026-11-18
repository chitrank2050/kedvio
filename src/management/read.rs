//! Bounded read-only access beneath an explicitly selected directory.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Component, Path};

pub(super) fn bounded(base: &Path, relative: &Path) -> io::Result<Option<Vec<u8>>> {
    bounded_with_limit(base, relative, 2 * 1024 * 1024)
}

pub(super) fn bounded_with_limit(
    base: &Path,
    relative: &Path,
    limit: u64,
) -> io::Result<Option<Vec<u8>>> {
    match read(base, relative, limit) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        value => value.map(Some),
    }
}

fn read(base: &Path, relative: &Path, limit: u64) -> io::Result<Vec<u8>> {
    if !base.is_absolute() || relative.is_absolute() {
        return Err(io::Error::other("inspection requires explicit paths"));
    }
    let names: Vec<_> = relative.components().collect();
    if names.is_empty() || names.iter().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(io::Error::other("invalid relative inspection path"));
    }
    // Resolve the explicitly granted base once, including OS aliases such as /var.
    // Descendants are opened relative to that descriptor without following links.
    let base = base.canonicalize()?;
    #[cfg(unix)]
    let file = {
        use rustix::fs::{Mode, OFlags, open, openat};
        let mut file = File::from(open(
            &base,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )?);
        for (index, name) in names.iter().enumerate() {
            let mut flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK;
            if index + 1 < names.len() {
                flags |= OFlags::DIRECTORY;
            }
            file = File::from(openat(&file, name.as_os_str(), flags, Mode::empty())?);
        }
        file
    };
    #[cfg(not(unix))]
    let file = {
        let mut path = base;
        for name in names {
            path.push(name.as_os_str());
            if std::fs::symlink_metadata(&path)?.file_type().is_symlink() {
                return Err(io::Error::other("linked inspection path"));
            }
        }
        File::open(path)?
    };
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() > limit {
        return Err(io::Error::other("inspection file unavailable or oversized"));
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::other("inspection limit exceeded"));
    }
    Ok(bytes)
}
