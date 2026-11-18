//! Source context retains expressions while screening supported literal credentials.
#![allow(clippy::unwrap_used)]
use std::{fs, process::Command};
#[test]
fn python_expressions_and_annotations_survive_default_pack_and_map() {
    let root = tempfile::tempdir().unwrap();
    let source = "def auth(password: bytes | str) -> str:\n    password = str(password)\n    username, password = get_auth_from_url(proxy)\n    return password.encode(\"latin1\")\n";
    assert_eq!(
        kedvio::commands::pack::redact_source_credentials(source).unwrap(),
        source
    );
    fs::write(root.path().join("auth.py"), source).unwrap();
    let packed = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("pack")
        .arg(root.path())
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(packed.status.success());
    let files: serde_json::Value = serde_json::from_slice(&packed.stdout).unwrap();
    assert_eq!(files[0]["content"], source);
    let mapped = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("map")
        .arg(root.path())
        .args(["--json", "--max-tokens", "2000"])
        .output()
        .unwrap();
    assert!(mapped.status.success());
    let digest = String::from_utf8(mapped.stdout).unwrap();
    for fact in ["auth", "password"] {
        assert!(digest.contains(fact));
    }
    assert!(!digest.contains("REDACTED_SECRET"));
}

#[test]
fn literal_and_configuration_credentials_still_mask() {
    use kedvio::commands::pack::{redact_credentials, redact_source_credentials};
    let source = "password = \"fixture-secret\"\npassword = str(password)\n";
    let masked = redact_source_credentials(source).unwrap();
    assert!(!masked.contains("fixture-secret"));
    assert!(masked.contains("password = str(password)"));
    assert_eq!(redact_source_credentials(&masked).unwrap(), masked);
    assert!(
        !redact_credentials("password=fixture-secret\n")
            .unwrap()
            .contains("fixture-secret")
    );
    let token = format!("sk-proj-{}", "x".repeat(40));
    assert!(
        !redact_source_credentials(&format!("value = \"{token}\"\n"))
            .unwrap()
            .contains(&token)
    );
}

#[test]
fn connection_string_literals_still_use_configuration_screening() {
    for source in [
        r#"dsn = "password=fixture-secret;api_key=second-secret""#,
        "dsn = 'password=fixture-secret;api_key=second-secret'",
        "const dsn = `password=fixture-secret;api_key=second-secret`",
    ] {
        let masked = kedvio::commands::pack::redact_source_credentials(source).unwrap();
        assert!(!masked.contains("fixture-secret"));
        assert!(!masked.contains("second-secret"));
    }
}

#[test]
fn contractions_and_comment_apostrophes_do_not_span_source_expressions() {
    for source in [
        r#"before = 'say "hi'; password = str(password); after = 'say "bye'"#,
        "before = \"don't\"\npassword = str(password)\nafter = \"can't\"\n",
        "# don't change this expression\npassword = str(password)\n# can't interpret comments as a multiline string\n",
    ] {
        assert_eq!(
            kedvio::commands::pack::redact_source_credentials(source).unwrap(),
            source
        );
    }
}

#[test]
fn embedded_quoted_configuration_cannot_capture_following_code() {
    let source = r#"before = 'password="foo'; password = str(password); after = '"'"#;
    let masked = kedvio::commands::pack::redact_source_credentials(source).unwrap();
    assert!(masked.contains("password = str(password)"));
}

#[test]
fn escaped_sensitive_source_keys_keep_decoded_key_screening() {
    let source = r#"const config = {"api\u005fkey": "fixture-secret"};"#;
    let masked = kedvio::commands::pack::redact_source_credentials(source).unwrap();
    assert!(!masked.contains("fixture-secret"));
    assert!(masked.contains("REDACTED_SECRET"));
}

#[test]
fn sensitive_quoted_source_keys_mask_json_scalars_without_partial_identifier_rewrites() {
    use kedvio::commands::pack::redact_source_credentials;
    for source in [
        r#"const c = {"api_key":123456};"#,
        "c = {'password':123456}",
        r#"const c = {"api_key":true};"#,
    ] {
        assert!(
            redact_source_credentials(source)
                .unwrap()
                .contains("REDACTED_SECRET")
        );
    }
    let source = r#"const c = {"api_key":trueValue};"#;
    assert_eq!(redact_source_credentials(source).unwrap(), source);
}
