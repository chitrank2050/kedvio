//! Descriptor-relative private management storage; only OS-owned aliases are followed.

use super::error::Error;
use rustix::fs::{self, Mode, OFlags};
use std::{
    fs::File,
    os::unix::fs::MetadataExt,
    path::{Component, Path},
};

fn walk(path: &Path, create: bool) -> Result<File, Error> {
    if !path.is_absolute() {
        return Err(Error::UnsafePath);
    }
    let mut current = File::from(
        fs::open(
            "/",
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|_| Error::Storage)?,
    );
    for (index, component) in path.components().enumerate() {
        let name = match component {
            Component::RootDir => continue,
            Component::Normal(name) => name,
            _ => return Err(Error::UnsafePath),
        };
        if index == 1 && ["tmp", "var", "etc"].iter().any(|alias| name == *alias) {
            let alias = Path::new("/").join(name);
            let meta = std::fs::symlink_metadata(&alias).map_err(|_| Error::Storage)?;
            if meta.file_type().is_symlink() && meta.uid() == 0 {
                current = walk(&alias.canonicalize().map_err(|_| Error::Storage)?, false)?;
                continue;
            }
        }
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let fd = match fs::openat(&current, name, flags, Mode::empty()) {
            Ok(fd) => fd,
            Err(rustix::io::Errno::NOENT) if create => {
                match fs::mkdirat(&current, name, Mode::from_raw_mode(0o700)) {
                    Ok(()) | Err(rustix::io::Errno::EXIST) => (),
                    _ => return Err(Error::Storage),
                }
                fs::openat(&current, name, flags, Mode::empty()).map_err(|_| Error::UnsafePath)?
            }
            Err(_) => return Err(Error::UnsafePath),
        };
        current = File::from(fd);
    }
    Ok(current)
}

pub(super) fn directory(path: &Path, create: bool) -> Result<File, Error> {
    let current = walk(path, create)?;
    let meta = current.metadata().map_err(|_| Error::Storage)?;
    if meta.uid() != rustix::process::getuid().as_raw() || meta.mode() & 0o022 != 0 {
        return Err(Error::UnsafePath);
    }
    Ok(current)
}

pub(super) fn child(dir: &File, name: &str, create: bool) -> Result<File, Error> {
    safe_name(name)?;
    if create {
        match fs::mkdirat(dir, name, Mode::from_raw_mode(0o700)) {
            Ok(()) | Err(rustix::io::Errno::EXIST) => (),
            _ => return Err(Error::Storage),
        }
    }
    let file = File::from(
        fs::openat(
            dir,
            name,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|_| Error::UnsafePath)?,
    );
    check_private(&file, true)?;
    Ok(file)
}

pub(super) fn file(dir: &File, name: &str, flags: OFlags) -> Result<File, Error> {
    safe_name(name)?;
    let file = File::from(
        fs::openat(
            dir,
            name,
            flags | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o600),
        )
        .map_err(|_| Error::Storage)?,
    );
    check_private(&file, false)?;
    Ok(file)
}

fn check_private(file: &File, directory: bool) -> Result<(), Error> {
    let meta = file.metadata().map_err(|_| Error::Storage)?;
    if meta.uid() != rustix::process::getuid().as_raw()
        || meta.mode() & 0o077 != 0
        || if directory {
            !meta.is_dir()
        } else {
            !meta.is_file() || meta.nlink() != 1
        }
    {
        return Err(Error::UnsafePath);
    }
    Ok(())
}

pub(super) fn safe_name(name: &str) -> Result<(), Error> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    {
        return Err(Error::UnsafePath);
    }
    Ok(())
}
