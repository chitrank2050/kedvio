//! Secure download pipeline: HTTPS-only fetching, SHA-256 verification, staging,
//! archive extraction, and atomic installation.

pub mod archive;
pub mod checksum;
pub mod staging;

use std::io::Write;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use indicatif::{ProgressBar, ProgressStyle};
use reqwest::Client;
use sha2::digest::Digest;

use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::platform;

const MAX_DOWNLOAD_BYTES: u64 = 500 * 1024 * 1024;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);

/// Builds a `reqwest` client with timeout and redirect boundaries.
///
/// HTTPS redirects are allowed. Plain HTTP is limited to loopback fixtures and
/// cannot redirect to an external HTTP host.
pub fn http_client() -> Result<Client, KedvioError> {
    let redirects = reqwest::redirect::Policy::custom(|attempt| {
        let target = attempt.url();
        let previous = attempt.previous().last();
        if target.scheme() == "https"
            || (is_loopback_http(target) && previous.is_some_and(is_loopback_http))
        {
            attempt.follow()
        } else {
            attempt.stop()
        }
    });
    Ok(Client::builder()
        .timeout(DOWNLOAD_TIMEOUT)
        .redirect(redirects)
        .build()?)
}

fn is_loopback_http(url: &reqwest::Url) -> bool {
    url.scheme() == "http"
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str().is_some_and(|host| {
            host.eq_ignore_ascii_case("localhost")
                || host
                    .parse::<IpAddr>()
                    .is_ok_and(|address| address.is_loopback())
        })
}

/// Downloads an HTTPS or loopback HTTP `url` into a fresh staging directory under `paths`, verifies its
/// SHA-256 digest, and returns the path to the downloaded file. On any failure
/// the staging directory is removed and a `ChecksumMismatch` or `Network` error
/// is returned.
pub async fn download_and_verify(
    url: &str,
    sha256: &str,
    paths: &KedvioPaths,
) -> Result<PathBuf, KedvioError> {
    let url = url.trim();
    let parsed_url = reqwest::Url::parse(url)
        .map_err(|_| KedvioError::Other(format!("URL must use https: {url}")))?;
    if parsed_url.scheme() != "https" && !is_loopback_http(&parsed_url) {
        return Err(KedvioError::Other(format!("URL must use https: {url}")));
    }

    let client = http_client()?;
    let mut response = client.get(url).send().await?;

    if !response.status().is_success() {
        return Err(KedvioError::Other(format!(
            "HTTP {} from {}",
            response.status(),
            url
        )));
    }

    let content_length = response.content_length().unwrap_or(0);
    if content_length > MAX_DOWNLOAD_BYTES {
        return Err(KedvioError::Other(format!(
            "Download exceeds {MAX_DOWNLOAD_BYTES} byte limit"
        )));
    }

    let pb = ProgressBar::new(content_length);
    match ProgressStyle::with_template(
        "  {spinner:} {bar:40.cyan/blue} {bytes}/{total_bytes} ({eta})  {msg}",
    ) {
        Ok(style) => pb.set_style(style),
        Err(_) => {
            // Fallback to default style if template parsing fails (shouldn't happen)
        }
    }
    pb.set_message("downloading");

    let filename = url.rsplit('/').next().unwrap_or("download");
    let staging_dir = staging::create_staging_dir(paths, "download")?;
    let mut staging_guard = StagingGuard {
        path: staging_dir.clone(),
        keep: false,
    };
    let tmp_path = staging_dir.join(format!("{filename}.part"));

    let mut streamed = 0u64;
    let mut hasher = checksum::new_hasher();
    let mut file = std::fs::File::create(&tmp_path)?;

    loop {
        let Some(chunk) = response.chunk().await? else {
            break;
        };
        streamed += chunk.len() as u64;
        if streamed > MAX_DOWNLOAD_BYTES {
            pb.finish_and_clear();
            return Err(KedvioError::Other(format!(
                "Download exceeds {MAX_DOWNLOAD_BYTES} byte limit"
            )));
        }
        pb.inc(chunk.len() as u64);
        file.write_all(&chunk)?;
        Digest::update(&mut hasher, &chunk);
    }

    let actual = checksum::finalize_hex(hasher);
    pb.finish_and_clear();

    checksum::verify(sha256, &actual)?;

    let final_path = staging_dir.join(filename);
    atomic_rename(&tmp_path, &final_path)?;

    platform::clear_quarantine(&staging_dir).ok();
    staging_guard.keep = true;

    Ok(final_path)
}

struct StagingGuard {
    path: PathBuf,
    keep: bool,
}

impl Drop for StagingGuard {
    fn drop(&mut self) {
        if !self.keep {
            staging::remove_staging_dir(&self.path);
        }
    }
}

/// Extracts a tar or zip archive into `dest`, returning the destination root.
pub fn extract_archive(archive_path: &Path, dest: &Path) -> Result<(), KedvioError> {
    archive::extract_archive(archive_path, dest)?;
    platform::clear_quarantine(dest).ok();
    Ok(())
}

/// Atomically renames `src` to `dest`. Both must be on the same filesystem.
pub fn atomic_rename(src: &Path, dest: &Path) -> Result<(), KedvioError> {
    staging::atomic_rename(src, dest)
}
