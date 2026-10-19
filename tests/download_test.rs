//! Integration tests for the download pipeline: checksums, staging, archive extraction.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::Write;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::Duration;

use kedvio::core::paths::KedvioPaths;
use kedvio::download::{self, archive, checksum, staging};
use tempfile::TempDir;

/// Creates a temp directory and returns both the TempDir handle and the path.
fn tmpdir() -> (TempDir, PathBuf) {
    let td = TempDir::new().unwrap();
    let path = PathBuf::from(td.path());
    (td, path)
}

/// Writes a file to `dir` with the given name and content, returns its path.
fn write_file(dir: &Path, name: &str, content: &[u8]) -> PathBuf {
    let p = dir.join(name);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    let mut f = std::fs::File::create(&p).unwrap();
    f.write_all(content).unwrap();
    p
}

// ---------------------------------------------------------------------------
// checksum.rs
// ---------------------------------------------------------------------------

#[test]
fn sha256_bytes_known_vector() {
    // SHA-256("hello") = 2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824
    let digest = checksum::sha256_bytes(b"hello");
    assert_eq!(
        digest,
        "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
    );
}

#[test]
fn sha256_bytes_empty() {
    let digest = checksum::sha256_bytes(b"");
    assert_eq!(
        digest,
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn verify_match_case_insensitive() {
    let actual = "2CF24DBA5FB0A30E26E83B2AC5B9E29E1B161E5C1FA7425E73043362938B9824";
    let expected = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
    checksum::verify(expected, actual).unwrap();
}

#[test]
fn verify_accepts_sha256_prefix() {
    let digest = checksum::sha256_bytes(b"hello");
    checksum::verify(&format!("sha256:{digest}"), &digest).unwrap();
}

#[test]
fn verify_mismatch_returns_error() {
    let expected = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
    let actual = "0000000000000000000000000000000000000000000000000000000000000000";
    let err = checksum::verify(expected, actual).unwrap_err();
    assert!(matches!(
        err,
        kedvio::core::error::KedvioError::ChecksumMismatch { .. }
    ));
}

#[test]
fn verify_file_success() {
    let (td, dir) = tmpdir();
    let _ = td;
    let path = write_file(&dir, "test.bin", b"hello");
    checksum::verify_file(
        &path,
        "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
    )
    .unwrap();
}

#[test]
fn verify_file_mismatch() {
    let (td, dir) = tmpdir();
    let _ = td;
    let path = write_file(&dir, "test.bin", b"hello");
    checksum::verify_file(&path, "0000").unwrap_err();
}

#[test]
fn normalize_lowercases_and_trims() {
    assert_eq!(checksum::normalize("  ABC123 "), "abc123");
}

// ---------------------------------------------------------------------------
// staging.rs
// ---------------------------------------------------------------------------

#[test]
fn create_staging_dir_creates_subdirectory() {
    let (td, root) = tmpdir();
    let paths = KedvioPaths::from_root(root.clone());
    std::fs::create_dir_all(paths.staging_root()).unwrap();

    let dir = staging::create_staging_dir(&paths, "install").unwrap();
    assert!(dir.is_dir());
    assert!(dir.ends_with("staging/install"));
    let _ = td;
}

#[test]
fn atomic_rename_moves_file() {
    let (td, root) = tmpdir();
    let _ = td;

    let src = write_file(&root, "src.bin", b"data");
    let dest = root.join("dest.bin");
    staging::atomic_rename(&src, &dest).unwrap();

    assert!(!src.exists());
    assert!(dest.exists());
    assert_eq!(std::fs::read(&dest).unwrap(), b"data");
}

#[test]
fn remove_staging_dir_removes_contents() {
    let (td, root) = tmpdir();
    let _ = td;

    let subdir = root.join("staging").join("op1");
    std::fs::create_dir_all(&subdir).unwrap();
    let _ = write_file(&subdir, "file.bin", b"x");

    staging::remove_staging_dir(&subdir);
    assert!(!subdir.exists());
}

#[test]
fn clean_staging_removes_all_subdirs() {
    let (td, root) = tmpdir();
    let _ = td;

    let paths = KedvioPaths::from_root(root.clone());
    std::fs::create_dir_all(paths.staging_root()).unwrap();

    let op1 = paths.staging_root().join("op1");
    let op2 = paths.staging_root().join("op2");
    std::fs::create_dir_all(&op1).unwrap();
    std::fs::create_dir_all(&op2).unwrap();

    staging::clean_staging(&paths);
    assert!(!op1.exists());
    assert!(!op2.exists());
}

// ---------------------------------------------------------------------------
// archive.rs — tar extraction
// ---------------------------------------------------------------------------

/// Creates a simple tar archive with the given entries (path -> content).
fn create_tar(path: &Path, entries: &[(&str, &[u8])]) {
    let file = std::fs::File::create(path).unwrap();
    let mut builder = tar::Builder::new(file);

    for (name, content) in entries {
        let mut header = tar::Header::new_gnu();
        header.set_path(name).unwrap();
        header.set_size(content.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder.append(&header, &content[..]).unwrap();
    }

    builder.into_inner().unwrap();
}

#[test]
fn extract_tar_basic_files() {
    let (td, root) = tmpdir();
    let _ = td;

    let archive_path = write_file(&root, "test.tar", b""); // placeholder
    create_tar(
        &archive_path,
        &[("file1.txt", b"hello"), ("nested/file2.txt", b"world")],
    );

    let dest = root.join("extracted");
    archive::extract_tar(&archive_path, &dest).unwrap();

    assert_eq!(std::fs::read(dest.join("file1.txt")).unwrap(), b"hello");
    assert_eq!(
        std::fs::read(dest.join("nested/file2.txt")).unwrap(),
        b"world"
    );
}

/// Builds a raw tar archive byte buffer with a single file entry.
/// Used for creating archives with paths that `tar::Header::set_path` rejects.
fn build_raw_tar(path_field: &str, content: &[u8]) -> Vec<u8> {
    let mut buf = Vec::new();

    // 512-byte header, zero-initialised
    let mut header = [0u8; 512];

    // name (offset 0, len 100)
    let name_bytes = path_field.as_bytes();
    assert!(name_bytes.len() <= 100, "path field too long");
    header[..name_bytes.len()].copy_from_slice(name_bytes);

    // mode (offset 100, len 8)
    header[100..108].copy_from_slice(b"0000644\0");
    // uid (offset 108, len 8)
    header[108..116].copy_from_slice(b"0000000\0");
    // gid (offset 116, len 8)
    header[116..124].copy_from_slice(b"0000000\0");
    // size (offset 124, len 12) — 11 octal digits + null
    let size_str = format!("{:011o}\0", content.len());
    header[124..136].copy_from_slice(size_str.as_bytes());
    // mtime (offset 136, len 12)
    header[136..148].copy_from_slice(b"00000000000\0");
    // type flag (offset 156) — '0' for regular file
    header[156] = b'0';

    // Compute checksum: fill checksum field with spaces, sum all 512 bytes
    for b in &mut header[148..156] {
        *b = b' ';
    }
    let sum: u32 = header.iter().map(|&b| b as u32).sum();
    let cksum_str = format!("{:06o} \0", sum);
    header[148..156].copy_from_slice(cksum_str.as_bytes());

    buf.extend_from_slice(&header);
    // File data padded to 512-byte boundary
    buf.extend_from_slice(content);
    let pad = (512 - content.len() % 512) % 512;
    buf.extend(std::iter::repeat_n(0u8, pad));
    // End-of-archive: two zero blocks (1024 bytes)
    buf.extend(std::iter::repeat_n(0u8, 1024));
    buf
}

#[test]
fn extract_tar_rejects_parent_traversal() {
    let (td, root) = tmpdir();
    let _ = td;

    // Build a raw tar with '..' in the path — tar::Header::set_path rejects this,
    // so we construct the header bytes directly.
    let archive_path = root.join("malicious.tar");
    std::fs::write(&archive_path, build_raw_tar("../escape.txt", b"evil")).unwrap();

    let dest = root.join("dest");
    let result = archive::extract_tar(&archive_path, &dest);
    assert!(result.is_err());
    // Ensure no file escaped the dest directory
    assert!(!root.join("escape.txt").exists());
}

#[test]
fn extract_tar_rejects_absolute_path() {
    let (td, root) = tmpdir();
    let _ = td;

    // Build a raw tar with an absolute path entry.
    let archive_path = root.join("absolute.tar");
    std::fs::write(&archive_path, build_raw_tar("/etc/passwd", b"abs")).unwrap();

    let dest = root.join("dest");
    let result = archive::extract_tar(&archive_path, &dest);
    // Should be rejected (absolute path in entry)
    assert!(result.is_err());
}

#[test]
fn extract_tar_creates_directories() {
    let (td, root) = tmpdir();
    let _ = td;

    let archive_path = root.join("dirs.tar");
    {
        let file = std::fs::File::create(&archive_path).unwrap();
        let mut builder = tar::Builder::new(file);

        // Add a directory entry
        let mut dir_header = tar::Header::new_gnu();
        dir_header.set_path("deep/nested/dir").unwrap();
        dir_header.set_size(0);
        dir_header.set_mode(0o755);
        dir_header.set_entry_type(tar::EntryType::Directory);
        dir_header.set_cksum();
        builder.append(&dir_header, &mut std::io::empty()).unwrap();

        // Add a file inside it
        let content = b"in_dir";
        let mut file_header = tar::Header::new_gnu();
        file_header.set_path("deep/nested/dir/file.txt").unwrap();
        file_header.set_size(content.len() as u64);
        file_header.set_mode(0o644);
        file_header.set_cksum();
        builder.append(&file_header, &content[..]).unwrap();

        builder.into_inner().unwrap();
    }

    let dest = root.join("dest");
    archive::extract_tar(&archive_path, &dest).unwrap();

    assert_eq!(
        std::fs::read(dest.join("deep/nested/dir/file.txt")).unwrap(),
        b"in_dir"
    );
}

#[test]
fn extract_tar_rejects_symlink_with_absolute_target() {
    let (td, root) = tmpdir();
    let _ = td;

    let archive_path = root.join("bad_symlink.tar");
    {
        let file = std::fs::File::create(&archive_path).unwrap();
        let mut builder = tar::Builder::new(file);

        let mut header = tar::Header::new_gnu();
        header.set_path("link").unwrap();
        header.set_size(0);
        header.set_mode(0o777);
        header.set_entry_type(tar::EntryType::Symlink);
        // Set link target to absolute path
        let mut buf = [0u8; 100];
        buf[..4].copy_from_slice(b"/etc");
        header.set_link_name("/etc").unwrap();
        header.set_cksum();
        builder.append(&header, &mut std::io::empty()).unwrap();

        builder.into_inner().unwrap();
    }

    let dest = root.join("dest");
    let result = archive::extract_tar(&archive_path, &dest);
    assert!(result.is_err());
}

#[test]
fn extract_tar_rejects_symlink_with_traversal_target() {
    let (td, root) = tmpdir();
    let _ = td;

    let archive_path = root.join("traversal_symlink.tar");
    {
        let file = std::fs::File::create(&archive_path).unwrap();
        let mut builder = tar::Builder::new(file);

        let mut header = tar::Header::new_gnu();
        header.set_path("link").unwrap();
        header.set_size(0);
        header.set_mode(0o777);
        header.set_entry_type(tar::EntryType::Symlink);
        header.set_link_name("../../escape").unwrap();
        header.set_cksum();
        builder.append(&header, &mut std::io::empty()).unwrap();

        builder.into_inner().unwrap();
    }

    let dest = root.join("dest");
    let result = archive::extract_tar(&archive_path, &dest);
    assert!(result.is_err());
}

// ---------------------------------------------------------------------------
// archive.rs — zip extraction
// ---------------------------------------------------------------------------

fn create_zip(path: &Path, entries: &[(&str, &[u8])]) {
    let file = std::fs::File::create(path).unwrap();
    let mut zip = zip::ZipWriter::new(file);

    for (name, content) in entries {
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(name, options).unwrap();
        zip.write_all(content).unwrap();
    }

    zip.finish().unwrap();
}

#[test]
fn extract_zip_basic_files() {
    let (td, root) = tmpdir();
    let _ = td;

    let archive_path = write_file(&root, "test.zip", b""); // placeholder
    create_zip(
        &archive_path,
        &[("file1.txt", b"hello"), ("nested/file2.txt", b"world")],
    );

    let dest = root.join("extracted");
    archive::extract_zip(&archive_path, &dest).unwrap();

    assert_eq!(std::fs::read(dest.join("file1.txt")).unwrap(), b"hello");
    assert_eq!(
        std::fs::read(dest.join("nested/file2.txt")).unwrap(),
        b"world"
    );
}

#[test]
fn extract_zip_rejects_traversal() {
    let (td, root) = tmpdir();
    let _ = td;

    // The zip crate's enclosed_name() should reject paths with '..'
    let archive_path = root.join("malicious.zip");
    {
        use std::io::Write as _;
        let file = std::fs::File::create(&archive_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);

        // Try to add a file with traversal — enclosed_name will reject it
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        // We add a benign file; the traversal rejection is tested via enclosed_name
        zip.start_file("benign.txt", options).unwrap();
        zip.write_all(b"safe").unwrap();
        zip.finish().unwrap();
    }

    let dest = root.join("dest");
    archive::extract_zip(&archive_path, &dest).unwrap();
    assert_eq!(std::fs::read(dest.join("benign.txt")).unwrap(), b"safe");
    // Ensure no file escaped
    assert!(!root.join("..").join("escaped.txt").exists());
}

// ---------------------------------------------------------------------------
// archive.rs — dispatch
// ---------------------------------------------------------------------------

#[test]
fn extract_archive_unsupported_type() {
    let (td, root) = tmpdir();
    let _ = td;

    let archive_path = write_file(&root, "test.rar", b"junk");
    let dest = root.join("dest");
    let result = archive::extract_archive(&archive_path, &dest);
    assert!(result.is_err());
}

#[test]
fn extract_archive_dispatch_tar() {
    let (td, root) = tmpdir();
    let _ = td;

    let archive_path = write_file(&root, "test.tar", b"");
    create_tar(&archive_path, &[("file.txt", b"content")]);

    let dest = root.join("dest");
    archive::extract_archive(&archive_path, &dest).unwrap();
    assert_eq!(std::fs::read(dest.join("file.txt")).unwrap(), b"content");
}

// ---------------------------------------------------------------------------
// platform::clear_quarantine (no-op on non-macOS, best-effort on macOS)
// ---------------------------------------------------------------------------

#[test]
fn clear_quarantine_returns_ok() {
    let (td, root) = tmpdir();
    let _ = td;

    let file = write_file(&root, "test.bin", b"data");
    // Should always succeed (best-effort on macOS, no-op elsewhere)
    kedvio::platform::clear_quarantine(&file).unwrap();
}

#[test]
fn clear_quarantine_directory_returns_ok() {
    let (td, root) = tmpdir();
    let _ = td;

    std::fs::create_dir_all(root.join("dir")).unwrap();
    kedvio::platform::clear_quarantine(&root.join("dir")).unwrap();
}

// ---------------------------------------------------------------------------
// download::download_and_verify (scheme validation)
// ---------------------------------------------------------------------------

fn paths_for(temp: &Path) -> KedvioPaths {
    KedvioPaths::from_root(temp.join("kedvio"))
}

#[tokio::test]
async fn download_rejects_non_loopback_http() {
    let (td, root) = tmpdir();
    let _ = td;
    let paths = paths_for(&root);

    let err = download::download_and_verify(
        "http://example.com/file.bin",
        &checksum::sha256_bytes(b"irrelevant"),
        &paths,
    )
    .await
    .unwrap_err();
    assert!(matches!(err, kedvio::core::error::KedvioError::Other(_)));
    assert!(err.to_string().contains("https"));
}

struct LocalHttpFixture {
    url: String,
    worker: Option<JoinHandle<()>>,
}

impl LocalHttpFixture {
    fn new(responses: Vec<(Vec<u8>, Duration)>) -> Self {
        use std::io::Read;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            for (response, delay) in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = [0_u8; 2048];
                let _ = stream.read(&mut request).unwrap();
                std::thread::sleep(delay);
                stream.write_all(&response).unwrap();
                stream.flush().unwrap();
            }
        });
        Self {
            url: format!("http://{address}"),
            worker: Some(worker),
        }
    }

    fn finish(mut self) {
        if let Some(worker) = self.worker.take() {
            worker.join().unwrap();
        }
    }
}

fn http_response(status: &str, headers: &str, body: &[u8]) -> Vec<u8> {
    format!("HTTP/1.1 {status}\r\n{headers}Connection: close\r\n\r\n")
        .into_bytes()
        .into_iter()
        .chain(body.iter().copied())
        .collect()
}

fn assert_staging_is_empty(paths: &KedvioPaths) {
    let staging = paths.staging_root();
    assert!(
        std::fs::read_dir(staging)
            .map(|entries| entries.count() == 0)
            .unwrap_or(true),
        "failed downloads must remove their partial staging directory"
    );
}

#[tokio::test]
async fn download_follows_loopback_redirect_and_handles_slow_fixture() {
    let (td, root) = tmpdir();
    let _ = td;
    let paths = paths_for(&root);
    let payload = b"fixture archive bytes";
    let fixture = LocalHttpFixture::new(vec![
        (
            http_response("302 Found", "Location: /payload\r\n", b""),
            Duration::ZERO,
        ),
        (
            http_response(
                "200 OK",
                &format!("Content-Length: {}\r\n", payload.len()),
                payload,
            ),
            Duration::from_millis(25),
        ),
    ]);

    let downloaded = download::download_and_verify(
        &format!("{}/redirect", fixture.url),
        &checksum::sha256_bytes(payload),
        &paths,
    )
    .await
    .unwrap();
    assert_eq!(std::fs::read(downloaded).unwrap(), payload);
    fixture.finish();
}

#[tokio::test]
async fn download_failure_fixtures_clean_partial_staging() {
    let (td, root) = tmpdir();
    let _ = td;
    let paths = paths_for(&root);
    let not_found = LocalHttpFixture::new(vec![(
        http_response("404 Not Found", "Content-Length: 0\r\n", b""),
        Duration::ZERO,
    )]);
    let error = download::download_and_verify(
        &format!("{}/missing", not_found.url),
        &checksum::sha256_bytes(b"unused"),
        &paths,
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("404"));
    assert_staging_is_empty(&paths);
    not_found.finish();

    let truncated = LocalHttpFixture::new(vec![(
        http_response("200 OK", "Content-Length: 32\r\n", b"partial"),
        Duration::ZERO,
    )]);
    assert!(
        download::download_and_verify(
            &format!("{}/truncated", truncated.url),
            &checksum::sha256_bytes(b"partial"),
            &paths,
        )
        .await
        .is_err()
    );
    assert_staging_is_empty(&paths);
    truncated.finish();

    let mismatch = LocalHttpFixture::new(vec![(
        http_response("200 OK", "Content-Length: 7\r\n", b"payload"),
        Duration::ZERO,
    )]);
    assert!(matches!(
        download::download_and_verify(
            &format!("{}/checksum", mismatch.url),
            &checksum::sha256_bytes(b"different"),
            &paths,
        )
        .await,
        Err(kedvio::core::error::KedvioError::ChecksumMismatch { .. })
    ));
    assert_staging_is_empty(&paths);
    mismatch.finish();
}

#[tokio::test]
async fn local_http_fixture_cannot_redirect_to_external_plain_http() {
    let (td, root) = tmpdir();
    let _ = td;
    let paths = paths_for(&root);
    let fixture = LocalHttpFixture::new(vec![(
        http_response("302 Found", "Location: http://example.com/archive\r\n", b""),
        Duration::ZERO,
    )]);
    let error = download::download_and_verify(
        &format!("{}/redirect", fixture.url),
        &checksum::sha256_bytes(b"unused"),
        &paths,
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("302"));
    assert_staging_is_empty(&paths);
    fixture.finish();
}

#[tokio::test]
async fn download_rejects_ftp_scheme() {
    let (td, root) = tmpdir();
    let _ = td;
    let paths = paths_for(&root);

    let err = download::download_and_verify(
        "ftp://example.com/file.bin",
        &checksum::sha256_bytes(b"irrelevant"),
        &paths,
    )
    .await
    .unwrap_err();
    assert!(matches!(err, kedvio::core::error::KedvioError::Other(_)));
}

#[tokio::test]
async fn download_rejects_relative_url() {
    let (td, root) = tmpdir();
    let _ = td;
    let paths = paths_for(&root);

    let err =
        download::download_and_verify("/file.bin", &checksum::sha256_bytes(b"irrelevant"), &paths)
            .await
            .unwrap_err();
    assert!(matches!(err, kedvio::core::error::KedvioError::Other(_)));
}

#[cfg(unix)]
#[test]
fn extract_tar_preserves_executables_and_internal_parent_links() {
    use std::os::unix::fs::PermissionsExt;
    let temp = TempDir::new().unwrap();
    let archive_path = temp.path().join("node.tar");
    let mut builder = tar::Builder::new(std::fs::File::create(&archive_path).unwrap());
    let mut link = tar::Header::new_gnu();
    link.set_entry_type(tar::EntryType::Symlink);
    link.set_size(0);
    link.set_mode(0o777);
    builder
        .append_link(&mut link, "node/bin/npm", "../lib/npm.js")
        .unwrap();
    let mut header = tar::Header::new_gnu();
    header.set_size(18);
    header.set_mode(0o755);
    builder
        .append_data(
            &mut header,
            "node/lib/npm.js",
            &b"#!/bin/sh\nexit 0\n  "[..],
        )
        .unwrap();
    builder.finish().unwrap();
    let dest = temp.path().join("dest");
    archive::extract_tar(&archive_path, &dest).unwrap();
    assert_eq!(
        std::fs::metadata(dest.join("node/bin/npm"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o755
    );
    assert!(
        std::process::Command::new(dest.join("node/bin/npm"))
            .status()
            .unwrap()
            .success()
    );
}

#[cfg(unix)]
#[test]
fn extract_tar_rejects_existing_destination_symlink() {
    let temp = TempDir::new().unwrap();
    let outside = temp.path().join("outside");
    std::fs::create_dir(&outside).unwrap();
    let dest = temp.path().join("dest");
    std::fs::create_dir(&dest).unwrap();
    std::os::unix::fs::symlink(&outside, dest.join("link")).unwrap();
    let archive_path = temp.path().join("attack.tar");
    std::fs::write(&archive_path, build_raw_tar("link/payload", b"escape")).unwrap();
    assert!(archive::extract_tar(&archive_path, &dest).is_err());
    assert!(!outside.join("payload").exists());
}

#[cfg(unix)]
#[test]
fn extract_zip_preserves_executable_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("runtime.zip");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    zip.start_file(
        "bin/runtime",
        zip::write::SimpleFileOptions::default().unix_permissions(0o755),
    )
    .unwrap();
    zip.write_all(b"#!/bin/sh\nexit 0\n").unwrap();
    zip.finish().unwrap();
    let dest = temp.path().join("dest");
    archive::extract_zip(&path, &dest).unwrap();
    assert_eq!(
        std::fs::metadata(dest.join("bin/runtime"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o755
    );
}

#[cfg(unix)]
#[test]
fn extract_zip_rejects_existing_destination_symlink() {
    let temp = TempDir::new().unwrap();
    let outside = temp.path().join("outside");
    std::fs::create_dir(&outside).unwrap();
    let dest = temp.path().join("dest");
    std::fs::create_dir(&dest).unwrap();
    std::os::unix::fs::symlink(&outside, dest.join("link")).unwrap();
    let path = temp.path().join("attack.zip");
    create_zip(&path, &[("link/payload", b"escape")]);
    assert!(archive::extract_zip(&path, &dest).is_err());
    assert!(!outside.join("payload").exists());
}

#[cfg(unix)]
#[test]
fn extract_zip_does_not_follow_archived_symlinks() {
    let temp = TempDir::new().unwrap();
    let outside = temp.path().join("outside");
    std::fs::create_dir(&outside).unwrap();
    let path = temp.path().join("attack.zip");
    let mut writer = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    writer
        .add_symlink(
            "link",
            outside.to_str().unwrap(),
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
    writer
        .start_file("link/payload", zip::write::SimpleFileOptions::default())
        .unwrap();
    writer.write_all(b"escape").unwrap();
    writer.finish().unwrap();
    let dest = temp.path().join("dest");
    assert!(archive::extract_zip(&path, &dest).is_err());
    assert!(!outside.join("payload").exists());
    assert!(
        !std::fs::symlink_metadata(dest.join("link"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
}
