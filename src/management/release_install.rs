//! Verified release staging and ownership-preserving publication.

use super::{
    apply::OperationResult,
    error::Error,
    plan::{ManagementRequest, Record},
    private,
    release_http::{ARCHIVE_LIMIT, EXECUTABLE_LIMIT, Source},
    releases,
    storage::{Store, random_id},
};
use crate::core::paths::KedvioPaths;
use rustix::fs::{self, AtFlags, OFlags};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::Duration,
};

struct Stage {
    parent: File,
    directory: File,
    name: String,
    path: PathBuf,
}

impl Stage {
    fn new(paths: &KedvioPaths) -> Result<Self, Error> {
        let root = private::directory(&paths.root, false)?;
        let parent = private::child(&root, "management", false)?;
        let name = format!("release-download-{}", random_id()?);
        let directory = private::child(&parent, &name, true)?;
        let path = paths.root.join("management").join(&name);
        Ok(Self {
            parent,
            directory,
            name,
            path,
        })
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        for name in ["archive", "kedvio"] {
            let _ = fs::unlinkat(&self.directory, name, AtFlags::empty());
        }
        let _ = fs::unlinkat(&self.parent, self.name.as_str(), AtFlags::REMOVEDIR);
    }
}

pub(super) struct PreparedRelease {
    _stage: Stage,
    executable: File,
    binary_sha256: String,
    version: String,
    selection_id: String,
}

pub(super) fn prepare(
    paths: &KedvioPaths,
    home: &Path,
    id: &str,
) -> Result<Option<PreparedRelease>, Error> {
    prepare_with(paths, home, id, Source::official)
}

fn prepare_with(
    paths: &KedvioPaths,
    home: &Path,
    id: &str,
    source: impl FnOnce() -> Result<Source, Error>,
) -> Result<Option<PreparedRelease>, Error> {
    let store = Store::open(paths)?;
    let record: Record = store.read("plans", id)?.ok_or(Error::InvalidPlan)?;
    let ManagementRequest::InstallRelease { selection_id } = &record.request else {
        return Ok(None);
    };
    let selection;
    {
        let _lock = store.lock()?;
        super::apply::validate_identity(paths, home, id, &record)?;
        if let Some(result) = store.read::<OperationResult>("operations", id)? {
            if result.status == "running" {
                return Err(if result.phase.as_deref() == Some("prepare") {
                    Error::Busy
                } else {
                    Error::Recovery
                });
            }
            return Ok(None);
        }
        super::apply::validate_pending(paths, home, id, &record)?;
        selection = releases::load(paths, home, selection_id)?;
        let cancelled = store.read::<bool>("cancellations", id)?.unwrap_or(false);
        store.write(
            "operations",
            id,
            &OperationResult {
                schema: 1,
                id: id.into(),
                status: if cancelled { "cancelled" } else { "running" }.into(),
                phase: if cancelled {
                    None
                } else {
                    Some("prepare".into())
                },
                committed: vec![],
                tools: vec![],
                message: Some(
                    if cancelled {
                        "Cancelled before download"
                    } else {
                        "Downloading and verifying the reviewed release"
                    }
                    .into(),
                ),
            },
        )?;
        if cancelled {
            return Ok(None);
        }
    }
    let prepared = (|| {
        let source = source()?;
        let stage = Stage::new(paths)?;
        let mut archive = private::file(
            &stage.directory,
            "archive",
            OFlags::RDWR | OFlags::CREATE | OFlags::EXCL,
        )?;
        let url = format!(
            "{}/{}/{}",
            source.downloads,
            selection.tag,
            releases::ARCHIVE
        );
        releases::runtime()?.block_on(source.fetch(
            &url,
            ARCHIVE_LIMIT,
            Duration::from_secs(300),
            &mut archive,
            || Ok(store.read::<bool>("cancellations", id)?.unwrap_or(false)),
        ))?;
        archive
            .flush()
            .and_then(|_| archive.sync_all())
            .map_err(|_| Error::Storage)?;
        if selection.selection.archive_bytes.is_some_and(|size| {
            archive
                .metadata()
                .map(|meta| meta.len() != size)
                .unwrap_or(true)
        }) {
            return Err(Error::InvalidRelease);
        }
        if file_hash(&mut archive, ARCHIVE_LIMIT)? != selection.selection.archive_sha256 {
            return Err(Error::InvalidRelease);
        }
        let mut executable = extract(&stage, &mut archive)?;
        let binary_sha256 = file_hash(&mut executable, EXECUTABLE_LIMIT)?;
        super::release_probe::inspect(
            paths,
            home,
            &stage.path.join("kedvio"),
            &selection.selection.version,
        )?;
        if store.read::<bool>("cancellations", id)?.unwrap_or(false) {
            return Err(Error::Cancelled);
        }
        Ok(PreparedRelease {
            _stage: stage,
            executable,
            binary_sha256,
            version: selection.selection.version,
            selection_id: selection_id.clone(),
        })
    })();
    match prepared {
        Ok(prepared) => Ok(Some(prepared)),
        Err(error) => {
            record_failure(paths, id, matches!(error, Error::Cancelled))?;
            Err(error)
        }
    }
}

pub(super) fn record_failure(paths: &KedvioPaths, id: &str, cancelled: bool) -> Result<(), Error> {
    let store = Store::open(paths)?;
    if let Some(mut result) = store.read::<OperationResult>("operations", id)? {
        if result.status == "running" {
            result.status = if cancelled { "cancelled" } else { "partial" }.into();
            result.message = Some("Release installation did not complete; inspect the retained installation before retrying".into());
            store.write("operations", id, &result)?;
        }
    }
    Ok(())
}

fn extract(stage: &Stage, archive: &mut File) -> Result<File, Error> {
    archive
        .seek(SeekFrom::Start(0))
        .map_err(|_| Error::Storage)?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    let entries = tar.entries().map_err(|_| Error::InvalidRelease)?.raw(true);
    let mut extracted = None;
    let mut metadata_seen = false;
    let mut pax_seen = false;
    for (index, entry) in entries.enumerate() {
        if index >= 3 {
            return Err(Error::InvalidRelease);
        }
        let mut entry = entry.map_err(|_| Error::InvalidRelease)?;
        let path = entry
            .path()
            .map_err(|_| Error::InvalidRelease)?
            .into_owned();
        if path == Path::new("PaxHeader/kedvio") {
            if pax_seen
                || extracted.is_some()
                || !entry.header().entry_type().is_pax_local_extensions()
                || entry.size() > 64 * 1024
            {
                return Err(Error::InvalidRelease);
            }
            let mut metadata = Vec::new();
            (&mut entry)
                .take(64 * 1024 + 1)
                .read_to_end(&mut metadata)
                .map_err(|_| Error::InvalidRelease)?;
            validate_pax(&metadata)?;
            pax_seen = true;
            continue;
        }
        if path == Path::new("._kedvio") {
            if metadata_seen
                || !entry.header().entry_type().is_file()
                || entry.size() > 64 * 1024
                || entry.size() < 8
            {
                return Err(Error::InvalidRelease);
            }
            let mut metadata = Vec::new();
            (&mut entry)
                .take(64 * 1024 + 1)
                .read_to_end(&mut metadata)
                .map_err(|_| Error::InvalidRelease)?;
            if metadata.len() > 64 * 1024 || !metadata.starts_with(&[0, 5, 0x16, 7, 0, 2, 0, 0]) {
                return Err(Error::InvalidRelease);
            }
            metadata_seen = true;
            continue;
        }
        if path != Path::new("kedvio")
            || extracted.is_some()
            || !entry.header().entry_type().is_file()
            || entry.size() < 16
            || entry.size() > EXECUTABLE_LIMIT
        {
            return Err(Error::InvalidRelease);
        }
        let mut output = private::file(
            &stage.directory,
            "kedvio",
            OFlags::RDWR | OFlags::CREATE | OFlags::EXCL,
        )?;
        let copied = std::io::copy(&mut (&mut entry).take(EXECUTABLE_LIMIT + 1), &mut output)
            .map_err(|_| Error::InvalidRelease)?;
        if copied > EXECUTABLE_LIMIT {
            return Err(Error::InvalidRelease);
        }
        extracted = Some(output);
    }
    let mut output = extracted.ok_or(Error::InvalidRelease)?;
    output
        .flush()
        .and_then(|_| output.sync_all())
        .map_err(|_| Error::Storage)?;
    output
        .seek(SeekFrom::Start(0))
        .map_err(|_| Error::Storage)?;
    let mut header = [0u8; 16];
    output
        .read_exact(&mut header)
        .map_err(|_| Error::InvalidRelease)?;
    if header[..4] != [0xcf, 0xfa, 0xed, 0xfe]
        || header[4..8] != 0x0100000cu32.to_le_bytes()
        || header[12..16] != 2u32.to_le_bytes()
    {
        return Err(Error::InvalidRelease);
    }
    output
        .set_permissions(std::fs::Permissions::from_mode(0o700))
        .map_err(|_| Error::Storage)?;
    Ok(output)
}

fn validate_pax(mut bytes: &[u8]) -> Result<(), Error> {
    if bytes.is_empty() || bytes.len() > 64 * 1024 {
        return Err(Error::InvalidRelease);
    }
    let mut count = 0;
    while !bytes.is_empty() {
        count += 1;
        if count > 32 {
            return Err(Error::InvalidRelease);
        }
        let space = bytes
            .iter()
            .position(|byte| *byte == b' ')
            .ok_or(Error::InvalidRelease)?;
        let length: usize = std::str::from_utf8(&bytes[..space])
            .map_err(|_| Error::InvalidRelease)?
            .parse()
            .map_err(|_| Error::InvalidRelease)?;
        if length <= space + 2 || length > bytes.len() || bytes[length - 1] != b'\n' {
            return Err(Error::InvalidRelease);
        }
        let record = &bytes[space + 1..length - 1];
        let equals = record
            .iter()
            .position(|byte| *byte == b'=')
            .ok_or(Error::InvalidRelease)?;
        let key = std::str::from_utf8(&record[..equals]).map_err(|_| Error::InvalidRelease)?;
        if !matches!(
            key,
            "mtime"
                | "atime"
                | "ctime"
                | "LIBARCHIVE.creationtime"
                | "LIBARCHIVE.xattr.com.apple.provenance"
                | "SCHILY.xattr.com.apple.provenance"
        ) {
            return Err(Error::InvalidRelease);
        }
        bytes = &bytes[length..];
    }
    Ok(())
}

fn file_hash(file: &mut File, limit: u64) -> Result<String, Error> {
    file.seek(SeekFrom::Start(0)).map_err(|_| Error::Storage)?;
    let mut hash = Sha256::new();
    let mut buffer = [0; 32768];
    let mut total = 0u64;
    loop {
        let count = file.read(&mut buffer).map_err(|_| Error::Storage)?;
        if count == 0 {
            break;
        }
        total += count as u64;
        if total > limit {
            return Err(Error::InvalidRelease);
        }
        hash.update(&buffer[..count]);
    }
    Ok(hex::encode(hash.finalize()))
}

pub(super) fn commit(
    paths: &KedvioPaths,
    home: &Path,
    selection_id: &str,
    prepared: &PreparedRelease,
) -> Result<(), Error> {
    if selection_id != prepared.selection_id {
        return Err(Error::InvalidPlan);
    }
    let before = super::bootstrap::destination_preflight(paths)?;
    let store = Store::open(paths)?;
    let receipt = super::bootstrap::RECEIPT;
    let previous: Option<super::bootstrap::Ownership> = store.read("installations", receipt)?;
    let root = private::directory(&paths.root, false)?;
    let bin = private::child(&root, "bin", true)?;
    let management = private::child(&root, "management", false)?;
    let backups = private::child(&management, "backups", false)?;
    let temporary = format!("release-engine-{}", random_id()?);
    let backup = format!("release-engine-{}", random_id()?);
    let mut published = false;
    let outcome = (|| {
        let mut source = prepared
            .executable
            .try_clone()
            .map_err(|_| Error::Storage)?;
        source
            .seek(SeekFrom::Start(0))
            .map_err(|_| Error::Storage)?;
        let mut output = private::file(
            &bin,
            &temporary,
            OFlags::RDWR | OFlags::CREATE | OFlags::EXCL,
        )?;
        let copied = std::io::copy(&mut source.take(EXECUTABLE_LIMIT + 1), &mut output)
            .map_err(|_| Error::Storage)?;
        output
            .flush()
            .and_then(|_| output.sync_all())
            .map_err(|_| Error::Storage)?;
        if copied > EXECUTABLE_LIMIT
            || file_hash(&mut output, EXECUTABLE_LIMIT)? != prepared.binary_sha256
            || super::bootstrap::destination_preflight(paths)? != before
        {
            return Err(Error::StalePlan);
        }
        output
            .set_permissions(std::fs::Permissions::from_mode(0o700))
            .map_err(|_| Error::Storage)?;
        if previous.is_some() {
            let old = private::file(&bin, "kedvio", OFlags::RDONLY)?;
            let mut saved = private::file(
                &backups,
                &backup,
                OFlags::RDWR | OFlags::CREATE | OFlags::EXCL,
            )?;
            let count = std::io::copy(&mut old.take(EXECUTABLE_LIMIT + 1), &mut saved)
                .map_err(|_| Error::Storage)?;
            let expected_old = before
                .first()
                .and_then(|value| value.sha256.as_deref())
                .ok_or(Error::StalePlan)?;
            if count > EXECUTABLE_LIMIT || file_hash(&mut saved, EXECUTABLE_LIMIT)? != expected_old
            {
                return Err(Error::StalePlan);
            }
            saved
                .flush()
                .and_then(|_| saved.sync_all())
                .map_err(|_| Error::Storage)?;
            saved
                .set_permissions(std::fs::Permissions::from_mode(0o700))
                .map_err(|_| Error::Storage)?;
        }
        if super::bootstrap::destination_preflight(paths)? != before {
            return Err(Error::StalePlan);
        }
        fs::renameat(&bin, temporary.as_str(), &bin, "kedvio").map_err(|_| Error::Storage)?;
        published = true;
        bin.sync_all().map_err(|_| Error::Storage)?;
        store.write(
            "installations",
            receipt,
            &super::bootstrap::Ownership {
                root: paths.root.canonicalize().map_err(|_| Error::UnsafePath)?,
                sha256: prepared.binary_sha256.clone(),
            },
        )?;
        super::release_probe::inspect(
            paths,
            home,
            &paths.root.join("bin/kedvio"),
            &prepared.version,
        )?;
        if file_hash(
            &mut private::file(&bin, "kedvio", OFlags::RDONLY)?,
            EXECUTABLE_LIMIT,
        )? != prepared.binary_sha256
        {
            return Err(Error::Recovery);
        }
        Ok(())
    })();
    let _ = fs::unlinkat(&bin, temporary.as_str(), AtFlags::empty());
    if outcome.is_err() && !published {
        let _ = fs::unlinkat(&backups, backup.as_str(), AtFlags::empty());
    }
    if outcome.is_err() && published {
        let current = file_hash(
            &mut private::file(&bin, "kedvio", OFlags::RDONLY)?,
            EXECUTABLE_LIMIT,
        )?;
        if current != prepared.binary_sha256 {
            return Err(Error::Recovery);
        }
        if let Some(previous) = previous {
            fs::renameat(&backups, backup.as_str(), &bin, "kedvio").map_err(|_| Error::Recovery)?;
            store
                .write("installations", receipt, &previous)
                .map_err(|_| Error::Recovery)?;
        } else {
            fs::unlinkat(&bin, "kedvio", AtFlags::empty()).map_err(|_| Error::Recovery)?;
            let receipts = private::child(&management, "installations", false)?;
            let _ = fs::unlinkat(
                &receipts,
                format!("{receipt}.json").as_str(),
                AtFlags::empty(),
            );
        }
        bin.sync_all().map_err(|_| Error::Recovery)?;
    }
    outcome
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use crate::management::plan;
    use crate::management::release_http::FixtureServer;

    #[test]
    fn native_pax_metadata_cannot_override_payload_paths_links_or_size() {
        assert!(validate_pax(b"11 mtime=1\n").is_ok());
        for record in [
            b"15 path=../../\n".as_slice(),
            b"10 size=9\n",
            b"14 linkpath=x\n",
            b"0 mtime=1\n",
            b"999999 mtime=1\n",
        ] {
            assert!(validate_pax(record).is_err());
        }
        assert!(validate_pax(b"11 mtime=1\n".repeat(33).as_slice()).is_err());
    }

    fn archive(content: &[u8], kind: tar::EntryType, duplicate: bool) -> Vec<u8> {
        let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut builder = tar::Builder::new(encoder);
        let mut header = tar::Header::new_gnu();
        header.set_mode(0o700);
        header.set_entry_type(kind);
        header.set_size(content.len() as u64);
        if kind.is_symlink() {
            header.set_link_name("/tmp/forbidden").unwrap();
        }
        header.set_cksum();
        builder.append_data(&mut header, "kedvio", content).unwrap();
        if duplicate {
            builder.append_data(&mut header, "kedvio", content).unwrap();
        }
        builder.into_inner().unwrap().finish().unwrap()
    }

    struct Fixture {
        _directory: tempfile::TempDir,
        server: FixtureServer,
        home: PathBuf,
        paths: KedvioPaths,
        preview: plan::PlanPreview,
        selection: releases::ReleaseSelection,
    }
    impl Fixture {
        fn new(bytes: Vec<u8>, wrong_checksum: bool) -> Self {
            let directory = tempfile::tempdir().unwrap();
            let home = directory.path().join("home");
            std::fs::create_dir(&home).unwrap();
            let paths = KedvioPaths::from_root(directory.path().join("state"));
            let metadata = serde_json::json!({"tag_name":concat!("v", env!("CARGO_PKG_VERSION")),"draft":false,"prerelease":false,
                "assets":[{"name":releases::ARCHIVE,"size":bytes.len()}, {"name":format!("{}.sha256",releases::ARCHIVE),"size":120}]}).to_string();
            let sum = if wrong_checksum {
                "ff".repeat(32)
            } else {
                hex::encode(Sha256::digest(&bytes))
            };
            let server = FixtureServer::new(vec![
                metadata.into_bytes(),
                format!("{sum}  {}\n", releases::ARCHIVE).into_bytes(),
                bytes,
            ]);
            let source = Source::fixture(&server.base).unwrap();
            let selection = releases::runtime()
                .unwrap()
                .block_on(releases::resolve_from(&paths, &home, &source))
                .unwrap();
            let preview = plan::plan(
                &paths,
                &home,
                ManagementRequest::InstallRelease {
                    selection_id: selection.id.clone(),
                },
            )
            .unwrap();
            Self {
                _directory: directory,
                server,
                home,
                paths,
                preview,
                selection,
            }
        }

        fn assert_clean_stage(&self) {
            assert!(
                !std::fs::read_dir(self.paths.root.join("management"))
                    .unwrap()
                    .any(|entry| entry
                        .unwrap()
                        .file_name()
                        .to_string_lossy()
                        .starts_with("release-download-"))
            );
        }
    }

    #[test]
    fn release_rejects_digest_symlinks_duplicate_files_and_invalid_executables() {
        let mut header = [0; 32];
        header[..4].copy_from_slice(&[0xcf, 0xfa, 0xed, 0xfe]);
        header[4..8].copy_from_slice(&0x0100000cu32.to_le_bytes());
        header[12..16].copy_from_slice(&2u32.to_le_bytes());
        for (payload, wrong_checksum) in [
            (archive(&header, tar::EntryType::Regular, false), true),
            (archive(b"", tar::EntryType::Symlink, false), false),
            (archive(&header, tar::EntryType::Regular, true), false),
            (
                archive(
                    b"not a valid native executable",
                    tar::EntryType::Regular,
                    false,
                ),
                false,
            ),
            (archive(&header, tar::EntryType::Regular, false), false),
        ] {
            let fixture = Fixture::new(payload, wrong_checksum);
            let result = prepare_with(&fixture.paths, &fixture.home, &fixture.preview.id, || {
                Source::fixture(&fixture.server.base)
            });
            assert!(result.is_err());
            assert!(!fixture.paths.root.join("bin/kedvio").exists());
            let operation =
                super::super::apply::operation(&fixture.paths, &fixture.home, &fixture.preview.id)
                    .unwrap();
            assert_eq!(operation.status, "partial");
            assert!(operation.committed.is_empty());
            fixture.assert_clean_stage();
        }
    }

    #[test]
    fn release_cancel_before_download_preserves_state_and_cleans_stage() {
        let fixture = Fixture::new(archive(&[0; 32], tar::EntryType::Regular, false), false);
        let store = Store::open(&fixture.paths).unwrap();
        store
            .write("cancellations", &fixture.preview.id, &true)
            .unwrap();
        let result = prepare_with(&fixture.paths, &fixture.home, &fixture.preview.id, || {
            Source::fixture(&fixture.server.base)
        })
        .unwrap();
        assert!(result.is_none());
        assert_eq!(
            super::super::apply::operation(&fixture.paths, &fixture.home, &fixture.preview.id)
                .unwrap()
                .status,
            "cancelled"
        );
        fixture.assert_clean_stage();
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    #[ignore = "requires KEDVIO_TEST_CLI pointing to a freshly installed matching native CLI"]
    fn release_install_and_failed_postcheck_preserve_the_previous_cli() {
        let source = std::env::var("KEDVIO_TEST_CLI").expect("fresh native CLI required");
        let source = PathBuf::from(source);
        let bytes = std::fs::read(&source).unwrap();
        let packaging = tempfile::tempdir().unwrap();
        let archive_path = packaging.path().join("release.tar.gz");
        assert!(
            std::process::Command::new("/usr/bin/tar")
                .args(["-czf"])
                .arg(&archive_path)
                .arg("-C")
                .arg(source.parent().unwrap())
                .arg("kedvio")
                .status()
                .unwrap()
                .success()
        );
        let archive_bytes = std::fs::read(archive_path).unwrap();
        let fixture = Fixture::new(archive_bytes.clone(), false);
        let prepared = prepare_with(&fixture.paths, &fixture.home, &fixture.preview.id, || {
            Source::fixture(&fixture.server.base)
        })
        .unwrap()
        .unwrap();
        let completed = super::super::apply::apply_prepared(
            &fixture.paths,
            &fixture.home,
            &fixture.preview.id,
            Some(&prepared),
        )
        .unwrap();
        assert_eq!(completed.status, "completed");
        assert_eq!(completed.committed, vec!["durable_core"]);
        let replay =
            super::super::apply::apply(&fixture.paths, &fixture.home, &fixture.preview.id).unwrap();
        assert_eq!(replay.status, "completed");
        let destination = fixture.paths.root.join("bin/kedvio");
        assert_eq!(std::fs::read(&destination).unwrap(), bytes);
        // A failed installed-path compatibility check must restore even a previously valid core.
        let mut prepared = prepared;
        prepared.version = "incompatible".into();
        let store = Store::open(&fixture.paths).unwrap();
        let _lock = store.lock().unwrap();
        let mut previous = bytes.clone();
        previous.extend_from_slice(b"retained previous installation");
        std::fs::write(&destination, &previous).unwrap();
        store
            .write(
                "installations",
                super::super::bootstrap::RECEIPT,
                &super::super::bootstrap::Ownership {
                    root: fixture.paths.root.canonicalize().unwrap(),
                    sha256: hex::encode(Sha256::digest(&previous)),
                },
            )
            .unwrap();
        assert!(
            commit(
                &fixture.paths,
                &fixture.home,
                &fixture.selection.id,
                &prepared
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&destination).unwrap(), previous);
        drop(prepared);
        fixture.assert_clean_stage();
        let cancelled = Fixture::new(archive_bytes, false);
        let prepared = prepare_with(
            &cancelled.paths,
            &cancelled.home,
            &cancelled.preview.id,
            || Source::fixture(&cancelled.server.base),
        )
        .unwrap()
        .unwrap();
        let request =
            super::super::apply::cancel(&cancelled.paths, &cancelled.home, &cancelled.preview.id)
                .unwrap();
        assert_eq!(request.status, "cancelled");
        let result = super::super::apply::apply_prepared(
            &cancelled.paths,
            &cancelled.home,
            &cancelled.preview.id,
            Some(&prepared),
        )
        .unwrap();
        assert_eq!(result.status, "cancelled");
        assert!(result.committed.is_empty());
        assert!(!cancelled.paths.root.join("bin/kedvio").exists());
        drop(prepared);
        cancelled.assert_clean_stage();
    }
}
