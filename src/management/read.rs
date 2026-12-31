//! Bounded read-only access beneath an explicitly selected directory.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Component, Path};

pub(super) fn bounded(base: &Path, relative: &Path) -> io::Result<Option<Vec<u8>>> {
    bounded_with_limit(base, relative, 2 * 1024 * 1024)
}

/// Reads a file under `home`, or where the agent's folder was moved. A link counts when it leads
/// to a file in one of those folders, as in a dotfiles repository.
pub(super) fn in_home(home: &Path, relative: &Path) -> io::Result<Option<Vec<u8>>> {
    use crate::clients::folders;
    if relative.is_absolute() {
        return Err(io::Error::other("invalid relative inspection path"));
    }
    let path = folders::path(home, relative);
    let target = match path.canonicalize() {
        Ok(target) => target,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            // A missing file is fine, a link that leads nowhere isn't.
            let linked = path
                .ancestors()
                .find(|part| part.symlink_metadata().is_ok())
                .is_some_and(|part| part.metadata().is_err());
            return if linked { Err(error) } else { Ok(None) };
        }
        Err(error) => return Err(error),
    };
    for root in folders::roots(home) {
        let Ok(root) = root.canonicalize() else {
            continue;
        };
        if let Ok(inside) = target.strip_prefix(&root) {
            return bounded(&root, inside);
        }
    }
    Err(io::Error::other("linked inspection path"))
}

/// Reads a file of Kedvio's own when `root` is set, and of the user's home otherwise.
pub(super) fn either(
    paths: &crate::core::paths::KedvioPaths,
    home: &Path,
    root: bool,
    relative: &Path,
) -> io::Result<Option<Vec<u8>>> {
    if root {
        bounded(&paths.root, relative)
    } else {
        in_home(home, relative)
    }
}

/// The full path of what [`either`] reads.
pub(super) fn location(
    paths: &crate::core::paths::KedvioPaths,
    home: &Path,
    root: bool,
    relative: &Path,
) -> std::path::PathBuf {
    if root {
        paths.root.join(relative)
    } else {
        crate::clients::folders::path(home, relative)
    }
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
