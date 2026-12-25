//! SHA-256 digest computation and verification.

use sha2::Sha256;

use sha2::digest::Digest;

use crate::core::error::KedvioError;

/// Computes the SHA-256 hex digest of `data`.
pub fn sha256_bytes(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    Digest::update(&mut hasher, data);
    hex::encode(hasher.finalize())
}

/// Returns a fresh `Sha256` hasher for streaming use.
pub fn new_hasher() -> Sha256 {
    Sha256::new()
}

/// Finalizes a hasher into its hex-encoded digest.
pub fn finalize_hex(hasher: Sha256) -> String {
    let out = hasher.finalize();
    hex::encode(out)
}

/// Normalizes a checksum: trims whitespace, removes an optional `sha256:`
/// prefix, and lowercases the hexadecimal digest.
pub fn normalize(sum: &str) -> String {
    sum.trim()
        .strip_prefix("sha256:")
        .unwrap_or(sum.trim())
        .to_lowercase()
}

/// Verifies that `actual` matches the expected checksum `expected`.
/// Comparison is case-insensitive. Returns a [`KedvioError::ChecksumMismatch`]
/// on failure.
pub fn verify(expected: &str, actual: &str) -> Result<(), KedvioError> {
    let expected = normalize(expected);
    let actual = normalize(actual);
    if expected == actual {
        Ok(())
    } else {
        Err(KedvioError::ChecksumMismatch { expected, actual })
    }
}
