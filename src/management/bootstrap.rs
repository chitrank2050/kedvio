//! Durable installation of the explicitly reviewed running engine, without PATH replacement.

use super::{
    error::Error,
    plan::{self, Fingerprint},
    private,
    storage::{Store, random_id},
};
use crate::core::paths::KedvioPaths;
use rustix::fs::{self, AtFlags, OFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

pub(super) const RECEIPT: &str = "00000000000000000000000000000001";
const LIMIT: u64 = 256 * 1024 * 1024;
#[derive(Serialize, Deserialize)]
pub(super) struct Ownership {
    pub root: PathBuf,
    pub sha256: String,
}

pub(super) fn validate_root(root: &Path) -> Result<(), Error> {
    if !root.is_absolute()
        || root.components().any(|part| {
            let value = part.as_os_str().to_string_lossy();
            value.to_ascii_lowercase().ends_with(".app")
                || value.eq_ignore_ascii_case("staging")
                || value == ".."
        })
    {
        return Err(Error::UnsafePath);
    }
    Ok(())
}

fn digest(file: &mut File) -> Result<String, Error> {
    let mut hash = Sha256::new();
    let mut bytes = [0u8; 32768];
    let mut total = 0;
    loop {
        let count = file.read(&mut bytes).map_err(|_| Error::Storage)?;
        if count == 0 {
            break;
        }
        total += count as u64;
        if total > LIMIT {
            return Err(Error::Storage);
        }
        hash.update(&bytes[..count]);
    }
    Ok(hex::encode(hash.finalize()))
}

fn installed(paths: &KedvioPaths) -> Result<Option<String>, Error> {
    let root = private::directory(&paths.root, false)?;
    match fs::statat(&root, "bin", AtFlags::SYMLINK_NOFOLLOW) {
        Err(rustix::io::Errno::NOENT) => return Ok(None),
        Ok(_) => (),
        _ => return Err(Error::UnsafePath),
    }
    let bin = private::child(&root, "bin", false)?;
    match fs::statat(&bin, "kedvio", AtFlags::SYMLINK_NOFOLLOW) {
        Err(rustix::io::Errno::NOENT) => Ok(None),
        Ok(_) => digest(&mut private::file(&bin, "kedvio", OFlags::RDONLY)?).map(Some),
        _ => Err(Error::UnsafePath),
    }
}

pub(super) fn preflight(
    paths: &KedvioPaths,
    seed: &Path,
    expected: &str,
) -> Result<Vec<Fingerprint>, Error> {
    validate_root(&paths.root)?;
    let current = std::env::current_exe()
        .and_then(|path| path.canonicalize())
        .map_err(|_| Error::Storage)?;
    if seed.canonicalize().map_err(|_| Error::UnsafePath)? != current
        || expected.len() != 64
        || plan::engine_hash(&current)? != expected
    {
        return Err(Error::StalePlan);
    }
    destination_preflight(paths)
}

pub(super) fn destination_preflight(paths: &KedvioPaths) -> Result<Vec<Fingerprint>, Error> {
    validate_root(&paths.root)?;
    let existing = installed(paths)?;
    if let Some(hash) = &existing {
        let receipt = Store::open(paths)?
            .read::<Ownership>("installations", RECEIPT)?
            .ok_or(Error::UnsafePath)?;
        if receipt.root != paths.root.canonicalize().map_err(|_| Error::UnsafePath)?
            || receipt.sha256 != *hash
        {
            return Err(Error::StalePlan);
        }
    }
    let receipt_path = PathBuf::from(format!("management/installations/{RECEIPT}.json"));
    let receipt =
        super::read::bounded(&paths.root, &receipt_path).map_err(|_| Error::UnsafePath)?;
    Ok(vec![
        Fingerprint {
            root: true,
            path: "bin/kedvio".into(),
            sha256: existing,
        },
        Fingerprint {
            root: true,
            path: receipt_path,
            sha256: receipt.map(|value| hex::encode(Sha256::digest(value))),
        },
    ])
}

pub(super) fn install(paths: &KedvioPaths, seed: &Path, expected: &str) -> Result<(), Error> {
    let before = preflight(paths, seed, expected)?;
    if before[0].sha256.as_deref() == Some(expected) {
        return Ok(());
    }
    let root = private::directory(&paths.root, false)?;
    let bin = private::child(&root, "bin", true)?;
    let name = format!("engine-{}", random_id()?);
    let mut output = private::file(&bin, &name, OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL)?;
    let result = (|| {
        let mut input = File::open(seed)
            .map_err(|_| Error::Storage)?
            .take(LIMIT + 1);
        let count = std::io::copy(&mut input, &mut output).map_err(|_| Error::Storage)?;
        if count > LIMIT {
            return Err(Error::Storage);
        }
        output
            .flush()
            .and_then(|_| output.sync_all())
            .map_err(|_| Error::Storage)?;
        output
            .set_permissions(std::fs::Permissions::from_mode(0o700))
            .map_err(|_| Error::Storage)?;
        let hash = digest(&mut private::file(&bin, &name, OFlags::RDONLY)?)?;
        if hash != expected || preflight(paths, seed, expected)? != before {
            return Err(Error::StalePlan);
        }
        if before[0].sha256.is_some() {
            let old = private::file(&bin, "kedvio", OFlags::RDONLY)?;
            let mut bytes = Vec::new();
            old.take(LIMIT + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| Error::Storage)?;
            if bytes.len() as u64 > LIMIT {
                return Err(Error::Storage);
            }
            Store::open(paths)?.bytes("backups", &format!("engine-{}", random_id()?), &bytes)?;
        }
        fs::renameat(&bin, name.as_str(), &bin, "kedvio").map_err(|_| Error::Storage)?;
        bin.sync_all().map_err(|_| Error::Storage)?;
        Store::open(paths)?.write(
            "installations",
            RECEIPT,
            &Ownership {
                root: paths.root.canonicalize().map_err(|_| Error::UnsafePath)?,
                sha256: hash,
            },
        )?;
        if installed(paths)?.as_deref() != Some(expected) {
            return Err(Error::Recovery);
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::unlinkat(&bin, name.as_str(), AtFlags::empty());
    }
    result
}

#[derive(Serialize, Deserialize)]
struct LinkOwnership {
    destination: PathBuf,
    target: PathBuf,
}
const LINK_RECEIPT: &str = "00000000000000000000000000000002";

pub(super) fn link_preflight(
    paths: &KedvioPaths,
    home: &Path,
    destination: &Path,
) -> Result<Vec<Fingerprint>, Error> {
    let expected = home.join(".local/bin/kedvio");
    if destination != expected {
        return Err(Error::UnsafePath);
    }
    let owned: Ownership = Store::open(paths)?
        .read("installations", RECEIPT)?
        .ok_or(Error::Unsupported)?;
    if installed(paths)?.as_deref() != Some(owned.sha256.as_str()) {
        return Err(Error::StalePlan);
    }
    let target = paths
        .root
        .canonicalize()
        .map_err(|_| Error::UnsafePath)?
        .join("bin/kedvio");
    let value = if destination.symlink_metadata().is_ok() {
        let parent = private::directory(&home.join(".local/bin"), false)?;
        let value = fs::readlinkat(&parent, "kedvio", Vec::new()).map_err(|_| Error::UnsafePath)?;
        let receipt: LinkOwnership = Store::open(paths)?
            .read("installations", LINK_RECEIPT)?
            .ok_or(Error::UnsafePath)?;
        if receipt.destination != destination
            || receipt.target != target
            || value.to_bytes() != target.as_os_str().as_encoded_bytes()
        {
            return Err(Error::StalePlan);
        }
        Some(hex::encode(Sha256::digest(value.to_bytes())))
    } else {
        // Reject a linked ancestor even when its destination file is absent.
        for relative in [".local", ".local/bin"] {
            if home.join(relative).symlink_metadata().is_ok() {
                private::directory(&home.join(relative), false)?;
            }
        }
        None
    };
    Ok(vec![
        Fingerprint {
            root: false,
            path: ".local/bin/kedvio".into(),
            sha256: value,
        },
        Fingerprint {
            root: true,
            path: "bin/kedvio".into(),
            sha256: Some(owned.sha256),
        },
    ])
}

pub(super) fn link(paths: &KedvioPaths, home: &Path, destination: &Path) -> Result<(), Error> {
    let before = link_preflight(paths, home, destination)?;
    if before[0].sha256.is_some() {
        return Ok(());
    }
    let parent = private::directory(&home.join(".local/bin"), true)?;
    let target = paths
        .root
        .canonicalize()
        .map_err(|_| Error::UnsafePath)?
        .join("bin/kedvio");
    let temp = format!("link-{}", random_id()?);
    fs::symlinkat(&target, &parent, temp.as_str()).map_err(|_| Error::Storage)?;
    let result = (|| {
        if link_preflight(paths, home, destination)? != before {
            return Err(Error::StalePlan);
        }
        fs::renameat_with(
            &parent,
            temp.as_str(),
            &parent,
            "kedvio",
            fs::RenameFlags::NOREPLACE,
        )
        .map_err(|_| Error::Storage)?;
        parent.sync_all().map_err(|_| Error::Storage)?;
        Store::open(paths)?.write(
            "installations",
            LINK_RECEIPT,
            &LinkOwnership {
                destination: destination.into(),
                target,
            },
        )?;
        link_preflight(paths, home, destination)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::unlinkat(&parent, temp.as_str(), AtFlags::empty());
    }
    result
}
