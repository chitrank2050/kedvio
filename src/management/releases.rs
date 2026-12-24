//! Explicit release resolution creates an authenticated, expiring download selection.

use super::{
    error::Error,
    plan,
    release_http::Source,
    storage::{Store, random_id},
};
use crate::core::{error::KedvioError, paths::KedvioPaths};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub(super) const TARGET: &str = "aarch64-apple-darwin";
pub(super) const ARCHIVE: &str = "kedvio-aarch64-apple-darwin.tar.gz";

/// A pinned official release, not permission to install or change clients.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReleaseSelection {
    /// Version of this release-selection contract.
    pub schema: u32,
    /// Authenticated selection identifier accepted by reviewed installation.
    pub id: String,
    /// Stable semantic version without a tag prefix.
    pub version: String,
    /// Exact supported release target.
    pub target: String,
    /// SHA-256 of the selected archive from official checksum metadata.
    pub archive_sha256: String,
    /// Advertised archive size, when known.
    pub archive_bytes: Option<u64>,
    /// Explicit durable destination, outside the application bundle.
    pub destination: PathBuf,
    /// Unix expiration time; a new selection is required afterward.
    pub expires_at: u64,
}

#[derive(Serialize, Deserialize)]
pub(super) struct SelectionRecord {
    pub selection: ReleaseSelection,
    pub tag: String,
    pub home: PathBuf,
    pub root: PathBuf,
    pub issued: u64,
}

#[derive(Deserialize)]
struct Metadata {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    size: Option<u64>,
}

/// Resolves official release metadata only on explicit request.
///
/// # Errors
/// Rejects unavailable, oversized or incompatible release metadata and unsafe state roots.
pub fn resolve(paths: &KedvioPaths, home: &Path) -> Result<ReleaseSelection, KedvioError> {
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return Err(Error::Unsupported.into());
    }
    super::bootstrap::validate_root(&paths.root)?;
    let source = Source::official()?;
    runtime()?
        .block_on(resolve_from(paths, home, &source))
        .map_err(Into::into)
}

pub(super) fn runtime() -> Result<tokio::runtime::Runtime, Error> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| Error::Storage)
}

pub(super) async fn resolve_from(
    paths: &KedvioPaths,
    home: &Path,
    source: &Source,
) -> Result<ReleaseSelection, Error> {
    let bytes = source.bytes(&source.metadata, 1024 * 1024).await?;
    let metadata: Metadata = serde_json::from_slice(&bytes).map_err(|_| Error::InvalidRelease)?;
    let (version, size) = metadata_selection(&metadata)?;
    let checksum = source
        .bytes(
            &format!(
                "{}/{}/{}.sha256",
                source.downloads, metadata.tag_name, ARCHIVE
            ),
            64 * 1024,
        )
        .await?;
    let sha256 = checksum_value(&checksum)?;
    let issued = plan::now()?;
    let selection = ReleaseSelection {
        schema: 1,
        id: random_id()?,
        version,
        target: TARGET.into(),
        archive_sha256: sha256,
        archive_bytes: size,
        destination: paths.root.join("bin/kedvio"),
        expires_at: issued + 900,
    };
    let store = Store::open(paths)?;
    let _lock = store.lock()?;
    store.write(
        "releases",
        &selection.id,
        &SelectionRecord {
            selection: selection.clone(),
            tag: metadata.tag_name,
            home: home.canonicalize().map_err(|_| Error::UnsafePath)?,
            root: paths.root.canonicalize().map_err(|_| Error::UnsafePath)?,
            issued,
        },
    )?;
    Ok(selection)
}

fn metadata_selection(metadata: &Metadata) -> Result<(String, Option<u64>), Error> {
    if metadata.tag_name.len() > 128 {
        return Err(Error::InvalidRelease);
    }
    let version = metadata
        .tag_name
        .strip_prefix('v')
        .unwrap_or(&metadata.tag_name);
    let version = semver::Version::parse(version).map_err(|_| Error::InvalidRelease)?;
    if metadata.draft
        || metadata.prerelease
        || !version.pre.is_empty()
        || metadata.assets.len() > 128
    {
        return Err(Error::InvalidRelease);
    }
    // A genuine older release passes every checksum, so its version has to be checked too.
    let running =
        semver::Version::parse(env!("CARGO_PKG_VERSION")).map_err(|_| Error::InvalidRelease)?;
    if version.cmp_precedence(&running).is_lt() {
        return Err(Error::OlderRelease);
    }
    let archives: Vec<_> = metadata
        .assets
        .iter()
        .filter(|a| a.name == ARCHIVE)
        .collect();
    let sums = metadata
        .assets
        .iter()
        .filter(|a| a.name == format!("{ARCHIVE}.sha256"))
        .count();
    if archives.len() != 1 || sums != 1 {
        return Err(Error::InvalidRelease);
    }
    let size = archives[0].size;
    if size.is_some_and(|n| n == 0 || n > super::release_http::ARCHIVE_LIMIT) {
        return Err(Error::InvalidRelease);
    }
    Ok((version.to_string(), size))
}

fn checksum_value(bytes: &[u8]) -> Result<String, Error> {
    let text = std::str::from_utf8(bytes).map_err(|_| Error::InvalidRelease)?;
    let lines: Vec<_> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    if lines.len() != 1 {
        return Err(Error::InvalidRelease);
    }
    let fields: Vec<_> = lines[0].split_whitespace().collect();
    if fields.len() != 2
        || fields[1].strip_prefix('*').unwrap_or(fields[1]) != ARCHIVE
        || fields[0].len() != 64
        || !fields[0].bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(Error::InvalidRelease);
    }
    Ok(fields[0].to_ascii_lowercase())
}

pub(super) fn load(paths: &KedvioPaths, home: &Path, id: &str) -> Result<SelectionRecord, Error> {
    let record: SelectionRecord = Store::open(paths)?
        .read("releases", id)?
        .ok_or(Error::InvalidPlan)?;
    let now = plan::now()?;
    if record.selection.schema != 1
        || record.selection.id != id
        || record.selection.target != TARGET
        || record.home != home.canonicalize().map_err(|_| Error::UnsafePath)?
        || record.root != paths.root.canonicalize().map_err(|_| Error::UnsafePath)?
        || record.selection.destination != paths.root.join("bin/kedvio")
    {
        return Err(Error::InvalidPlan);
    }
    if record.issued.checked_add(900) != Some(record.selection.expires_at)
        || now < record.issued
        || now >= record.selection.expires_at
    {
        return Err(Error::ExpiredPlan);
    }
    Ok(record)
}

pub(super) fn preflight(
    paths: &KedvioPaths,
    home: &Path,
    id: &str,
) -> Result<Vec<plan::Fingerprint>, Error> {
    use sha2::{Digest, Sha256};
    let _ = load(paths, home, id)?;
    let mut fingerprints = super::bootstrap::destination_preflight(paths)?;
    let relative = PathBuf::from(format!("management/releases/{id}.json"));
    let bytes = super::read::bounded(&paths.root, &relative)
        .map_err(|_| Error::Storage)?
        .ok_or(Error::InvalidPlan)?;
    fingerprints.push(plan::Fingerprint {
        root: true,
        path: relative,
        sha256: Some(hex::encode(Sha256::digest(bytes))),
    });
    Ok(fingerprints)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn release_resolution_pins_metadata_and_binds_root_and_home() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let sum = "ab".repeat(32);
        let checksum = format!("{sum}  {ARCHIVE}\n");
        let metadata = serde_json::json!({"tag_name":"v99.3.2", "draft":false, "prerelease":false,
            "assets":[{"name":ARCHIVE,"size":42},{"name":format!("{ARCHIVE}.sha256"),"size":100}]})
        .to_string();
        let worker = std::thread::spawn(move || {
            for payload in [metadata, checksum] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = [0; 8192];
                let _ = stream.read(&mut request).unwrap();
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    payload.len(),
                    payload
                )
                .unwrap();
            }
        });
        let fixture = tempfile::tempdir().unwrap();
        let home = fixture.path().join("home");
        std::fs::create_dir(&home).unwrap();
        let paths = KedvioPaths::from_root(fixture.path().join("state"));
        let selection = runtime()
            .unwrap()
            .block_on(resolve_from(
                &paths,
                &home,
                &Source::fixture(&base).unwrap(),
            ))
            .unwrap();
        worker.join().unwrap();
        assert_eq!(selection.archive_sha256, sum);
        assert_eq!(selection.version, "99.3.2");
        assert_eq!(selection.destination, paths.root.join("bin/kedvio"));
        let record = load(&paths, &home, &selection.id).unwrap();
        assert_eq!(record.tag, "v99.3.2");
        assert_eq!(record.selection.expires_at, record.issued + 900);
        assert!(!home.join(".codex").exists());
        let foreign = fixture.path().join("foreign");
        std::fs::create_dir(&foreign).unwrap();
        assert!(load(&paths, &foreign, &selection.id).is_err());
        let location = paths
            .root
            .join("management/releases")
            .join(format!("{}.json", selection.id));
        let mut envelope: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&location).unwrap()).unwrap();
        envelope["data"] = serde_json::Value::String("{}".into());
        std::fs::write(&location, serde_json::to_vec(&envelope).unwrap()).unwrap();
        assert!(load(&paths, &home, &selection.id).is_err());
    }

    #[test]
    fn release_metadata_and_checksums_reject_ambiguity() {
        let mut metadata = Metadata {
            tag_name: "v99.3.2".into(),
            draft: false,
            prerelease: false,
            assets: vec![
                Asset {
                    name: ARCHIVE.into(),
                    size: Some(42),
                },
                Asset {
                    name: format!("{ARCHIVE}.sha256"),
                    size: Some(100),
                },
            ],
        };
        assert_eq!(
            metadata_selection(&metadata).unwrap(),
            ("99.3.2".into(), Some(42))
        );
        metadata.tag_name = format!("v99.3.2+{}", "a".repeat(129));
        assert!(metadata_selection(&metadata).is_err());
        // An older genuine release marked as latest must not replace this one; the same may.
        metadata.tag_name = "v0.0.1".into();
        assert!(matches!(
            metadata_selection(&metadata),
            Err(Error::OlderRelease)
        ));
        metadata.tag_name = format!("v{}", env!("CARGO_PKG_VERSION"));
        assert!(metadata_selection(&metadata).is_ok());
        metadata.tag_name = "v99.3.2".into();
        metadata.assets.push(Asset {
            name: ARCHIVE.into(),
            size: Some(42),
        });
        assert!(metadata_selection(&metadata).is_err());
        let line = format!("{}  {ARCHIVE}\n", "ab".repeat(32));
        assert_eq!(checksum_value(line.as_bytes()).unwrap(), "ab".repeat(32));
        assert!(checksum_value(format!("{line}{line}").as_bytes()).is_err());
        assert!(checksum_value(line.replace(ARCHIVE, "other.tar.gz").as_bytes()).is_err());
    }
}
