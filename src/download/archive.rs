//! Safe archive extraction with path-traversal and symlink protection.

use std::fs;
use std::io::{self, Read, Seek};
use std::path::{Component, Path, PathBuf};

use crate::core::error::KedvioError;

/// Rejects any path component containing `..` or a root.
fn validate_component_path(path: &Path) -> Result<(), KedvioError> {
    for comp in path.components() {
        match comp {
            Component::ParentDir => {
                return Err(KedvioError::ArchiveUnsafe(format!(
                    "archive entry contains '..' traversal: {}",
                    path.display()
                )));
            }
            Component::RootDir => {
                return Err(KedvioError::ArchiveUnsafe(format!(
                    "archive entry contains absolute path: {}",
                    path.display()
                )));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Joins `dest` and the entry path, then verifies the result stays within `dest`.
///
/// # Errors
///
/// Returns [`KedvioError::ArchiveUnsafe`] if the entry escapes `dest`.
fn safe_join(dest: &Path, entry: &Path) -> Result<PathBuf, KedvioError> {
    validate_component_path(entry)?;
    let joined = dest.join(entry);
    // Lexically normalize the joined path, then check containment.
    let normalized = normalize_path(&joined);
    if !starts_with_ignoring_symlinks(&normalized, dest) {
        return Err(KedvioError::ArchiveUnsafe(format!(
            "archive entry escapes destination: {}",
            entry.display()
        )));
    }
    // Never write through existing links, including links left by an earlier extraction.
    let mut existing = dest.to_path_buf();
    for component in entry.components() {
        existing.push(component);
        match fs::symlink_metadata(&existing) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(KedvioError::ArchiveUnsafe(format!(
                    "archive entry traverses a symlink: {}",
                    entry.display()
                )));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(normalized)
}

/// Lexically normalizes a path, resolving `..` and redundant separators.
fn normalize_path(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::ParentDir => {
                if !result.pop() {
                    // Went above root; keep at root.
                }
            }
            Component::RootDir => {
                result.push("/");
            }
            _ => {
                result.push(comp.as_os_str());
            }
        }
    }
    result
}

/// Checks if `child` starts with `parent`, ignoring trailing components.
fn starts_with_ignoring_symlinks(child: &Path, parent: &Path) -> bool {
    let child_comps: Vec<_> = child.components().collect();
    let parent_comps: Vec<_> = parent.components().collect();
    if parent_comps.len() > child_comps.len() {
        return false;
    }
    for (c, p) in child_comps.iter().zip(parent_comps.iter()) {
        if c != p {
            return false;
        }
    }
    true
}

/// Extracts a tar archive (optionally gzipped) into `dest`.
///
/// Rejects entries with `..`, absolute paths, or symlinks pointing outside `dest`.
/// Extraction is performed manually (not via `entry.unpack`) so the target
/// location can be validated for every entry.
///
/// # Errors
///
/// Returns [`KedvioError::Io`] on read/write failure, or [`KedvioError::Other`]
/// if an entry violates path safety.
pub fn extract_tar(archive: &Path, dest: &Path) -> Result<(), KedvioError> {
    fs::create_dir_all(dest)?;
    let destination = fs::canonicalize(dest)?;
    let dest = destination.as_path();

    let mut file = fs::File::open(archive)?;
    let mut magic = [0u8; 2];
    let is_gzip = if file.read_exact(&mut magic).is_ok() {
        magic == [0x1f, 0x8b]
    } else {
        false
    };
    file.seek(io::SeekFrom::Start(0))?;

    let reader: Box<dyn io::Read> = if is_gzip {
        Box::new(flate2::read::GzDecoder::new(file))
    } else {
        Box::new(io::BufReader::new(file))
    };

    let mut ar = tar::Archive::new(reader);
    let mut links = Vec::new();
    for entry in ar.entries()? {
        let mut entry = entry?;
        let entry_path: PathBuf = entry.path()?.to_path_buf();

        let target = safe_join(dest, &entry_path)?;

        match entry.header().entry_type() {
            tar::EntryType::Directory => {
                fs::create_dir_all(&target)?;
            }
            tar::EntryType::Symlink | tar::EntryType::Link => {
                let link_path = entry
                    .link_name()?
                    .ok_or_else(|| KedvioError::ArchiveUnsafe("archive link has no target".into()))?
                    .into_owned();
                if link_path.is_absolute() {
                    return Err(KedvioError::ArchiveUnsafe(
                        "archive link has an absolute target".into(),
                    ));
                }
                let hard_link = entry.header().entry_type() == tar::EntryType::Link;
                let parent = target.parent().unwrap_or(dest);
                let resolved = normalize_path(&if hard_link {
                    dest.join(&link_path)
                } else {
                    parent.join(&link_path)
                });
                if !resolved.starts_with(dest) {
                    return Err(KedvioError::ArchiveUnsafe(
                        "archive link escapes destination".into(),
                    ));
                }
                // Delay links until every regular entry is written so no archive entry
                // can redirect subsequent writes through a link.
                links.push((entry_path, link_path, resolved, hard_link));
            }
            tar::EntryType::Regular => {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                let mut out = fs::File::create(&target)?;
                io::copy(&mut entry, &mut out)?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    out.set_permissions(fs::Permissions::from_mode(
                        entry.header().mode()? & 0o777,
                    ))?;
                }
            }
            _ => {
                return Err(KedvioError::ArchiveUnsafe(
                    "unsupported archive entry type".into(),
                ));
            }
        }
    }
    for (entry_path, link_path, resolved, hard_link) in &links {
        let target = safe_join(dest, entry_path)?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        if *hard_link {
            let source = fs::canonicalize(resolved)?;
            if !source.starts_with(dest) {
                return Err(KedvioError::ArchiveUnsafe(
                    "archive hard link escapes destination".into(),
                ));
            }
            fs::hard_link(source, target)?;
        } else {
            #[cfg(unix)]
            std::os::unix::fs::symlink(link_path, &target)?;
        }
    }
    for (entry_path, _, _, _) in &links {
        let target = dest.join(entry_path);
        let resolved = fs::canonicalize(&target)?;
        if !resolved.starts_with(dest) {
            return Err(KedvioError::ArchiveUnsafe(
                "archive link escapes destination".into(),
            ));
        }
    }
    Ok(())
}

/// Extracts a zip archive into `dest` with the same safety guarantees.
///
/// # Errors
///
/// Returns [`KedvioError::Io`] or [`KedvioError::ArchiveUnsafe`].
pub fn extract_zip(archive: &Path, dest: &Path) -> Result<(), KedvioError> {
    fs::create_dir_all(dest)?;
    let destination = fs::canonicalize(dest)?;
    let dest = destination.as_path();

    let file = fs::File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| KedvioError::Other(e.to_string()))?;

    for i in 0..zip.len() {
        let mut file = zip
            .by_index(i)
            .map_err(|e| KedvioError::Other(e.to_string()))?;
        let name = file.enclosed_name().ok_or_else(|| {
            KedvioError::ArchiveUnsafe(format!("zip entry has unsafe path: {}", file.name()))
        })?;

        let target = safe_join(dest, &name)?;

        if file.is_dir() {
            fs::create_dir_all(&target)?;
            continue;
        }

        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut out = fs::File::create(&target)?;
        io::copy(&mut file, &mut out)?;
        #[cfg(unix)]
        if let Some(mode) = file.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            out.set_permissions(fs::Permissions::from_mode(mode & 0o777))?;
        }
    }
    Ok(())
}

/// Dispatches extraction based on file extension.
///
/// # Errors
///
/// Returns [`KedvioError::ArchiveUnsafe`] for unsupported archive types.
pub fn extract_archive(archive: &Path, dest: &Path) -> Result<(), KedvioError> {
    let ext = archive
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        "tar" | "tgz" | "gz" => extract_tar(archive, dest),
        "zip" => extract_zip(archive, dest),
        other => Err(KedvioError::ArchiveUnsafe(format!(
            "unsupported archive type: {other}"
        ))),
    }
}
