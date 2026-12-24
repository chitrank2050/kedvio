//! Tests for error classification and actionable user diagnostic suggestions.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::io::{self, ErrorKind};
use std::path::PathBuf;

use kedvio::core::diagnostics::{ErrorClass, classify_error};
use kedvio::core::error::KedvioError;

#[test]
fn test_classify_network_errors() {
    let err = KedvioError::Other("Network timeout connecting to github.com".to_string());
    let diag = classify_error(&err);

    assert_eq!(diag.class, ErrorClass::Network);
    assert!(diag.suggestion.contains("internet connection"));
}

#[test]
fn test_classify_permission_errors() {
    // Structured variant
    let err = KedvioError::PermissionDenied {
        path: PathBuf::from("/etc/kedvio/config"),
    };
    let diag = classify_error(&err);
    assert_eq!(diag.class, ErrorClass::Permission);
    assert!(diag.user_message.contains("/etc/kedvio/config"));
    assert!(diag.suggestion.contains("permissions"));

    // IO ErrorKind
    let io_err = KedvioError::Io(io::Error::new(
        ErrorKind::PermissionDenied,
        "access forbidden",
    ));
    let diag_io = classify_error(&io_err);
    assert_eq!(diag_io.class, ErrorClass::Permission);
    assert!(
        diag_io.suggestion.contains("privileges") || diag_io.suggestion.contains("permissions")
    );
}

#[test]
fn test_classify_disk_full_errors() {
    let err = KedvioError::DiskFull;
    let diag = classify_error(&err);

    assert_eq!(diag.class, ErrorClass::DiskFull);
    assert!(diag.user_message.contains("disk space"));
    assert!(diag.suggestion.contains("Free up disk space"));

    // IO error with space in string
    let io_err = KedvioError::Io(io::Error::other("No space left on device"));
    let diag_io = classify_error(&io_err);
    assert_eq!(diag_io.class, ErrorClass::DiskFull);
    assert!(diag_io.suggestion.contains("Free up disk space"));
}

#[test]
fn test_classify_non_utf8_errors() {
    let err = KedvioError::NonUtf8 {
        path: PathBuf::from("~/.zshrc"),
    };
    let diag = classify_error(&err);

    assert_eq!(diag.class, ErrorClass::NonUtf8);
    assert!(diag.user_message.contains("~/.zshrc"));
    assert!(diag.user_message.contains("non-UTF-8"));
    assert!(diag.suggestion.contains("encoding"));
}

#[test]
fn test_classify_quarantine_errors() {
    let err = KedvioError::QuarantineFailed {
        path: PathBuf::from("/bin/rtk"),
    };
    let diag = classify_error(&err);

    assert_eq!(diag.class, ErrorClass::Quarantine);
    assert!(diag.user_message.contains("quarantine"));
    assert!(diag.suggestion.contains("xattr -d com.apple.quarantine"));
}

#[test]
fn test_classify_version_conflicts() {
    let err = KedvioError::ChecksumMismatch {
        expected: "sha256:111".to_string(),
        actual: "sha256:222".to_string(),
    };
    let diag = classify_error(&err);
    assert_eq!(diag.class, ErrorClass::VersionConflict);
    assert!(diag.suggestion.contains("again"));
    let archive = classify_error(&KedvioError::ArchiveUnsafe("fixture".into()));
    for text in [&diag.suggestion, &archive.suggestion] {
        // Failed downloads are already deleted, and neither of these exists.
        assert!(!text.contains("cache"), "{text}");
    }

    let race = KedvioError::ConfigRace {
        client: "codex".to_string(),
    };
    let diag_race = classify_error(&race);
    assert_eq!(diag_race.class, ErrorClass::VersionConflict);
    assert!(diag_race.suggestion.contains("Retry"));
}

#[test]
fn test_classify_client_missing() {
    let err = KedvioError::Other("Unknown client 'cursor'. Supported clients: codex".to_string());
    let diag = classify_error(&err);

    assert_eq!(diag.class, ErrorClass::ClientMissing);
    assert!(diag.suggestion.contains("Verify that the AI coding client"));
}

#[test]
fn test_diagnose_convenience_method_and_display() {
    let err = KedvioError::DiskFull;
    let diag = err.diagnose();

    assert_eq!(diag.class, ErrorClass::DiskFull);

    let display_str = format!("{diag}");
    assert!(display_str.starts_with("Error: Not enough disk space"));
    assert!(display_str.contains("\nSuggestion: Free up disk space"));
}

#[test]
fn test_classify_unsupported_operation() {
    let err = KedvioError::UnsupportedOperation {
        client: "Claude Desktop".to_string(),
        operation: "hooks".to_string(),
    };
    let diag = classify_error(&err);

    assert_eq!(diag.class, ErrorClass::Unknown);
    assert_eq!(diag.user_message, "Claude Desktop does not support hooks.");
    assert!(diag.suggestion.contains("alternative client"));
}

#[test]
fn test_classify_archive_unsafe() {
    let err = KedvioError::ArchiveUnsafe("entry contains '..' traversal".to_string());
    let diag = classify_error(&err);

    assert_eq!(diag.class, ErrorClass::Unknown);
    assert!(diag.user_message.contains("Archive security violation"));
    assert!(diag.suggestion.contains("again"));
}

#[test]
fn test_classify_runtime_setup() {
    let err = KedvioError::RuntimeSetup("Runtime stdout unavailable".to_string());
    let diag = classify_error(&err);

    assert_eq!(diag.class, ErrorClass::Unknown);
    assert!(diag.user_message.contains("Runtime setup failed"));
    assert!(diag.suggestion.contains("kedvio doctor"));
}
