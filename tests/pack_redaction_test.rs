//! Adversarial credential masking and data preservation regressions.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use kedvio::commands::pack::redact_credentials;

#[test]
fn multiple_assignments_escaped_quotes_and_short_passwords() {
    let input = r#"{"api_key":"first-secret", "password":"short", "token":"escaped\"secret", "other":"fine"}"#;
    let out = redact_credentials(input).unwrap();
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    for key in ["api_key", "password", "token"] {
        assert_eq!(json[key], "[REDACTED_SECRET]");
    }
    assert_eq!(json["other"], "fine");
}

#[test]
fn provider_tokens_json_escapes_and_unicode_do_not_panic() {
    let input = format!(
        r#"{{"value":"\u0073k-proj-{}", "comment":"héllo sk-{}界"}}"#,
        "a".repeat(40),
        "b".repeat(30)
    );
    let out = redact_credentials(&input).unwrap();
    assert!(!out.contains(&"a".repeat(40)));
    assert!(!out.contains(&"b".repeat(30)));
    assert!(out.contains("界"));
    serde_json::from_str::<serde_json::Value>(&out).unwrap();
}

#[test]
fn pem_blocks_complete_incomplete_and_public_keys() {
    let input = "before\n-----BEGIN PUBLIC KEY-----\npublic\n-----END PUBLIC KEY-----\n-----BEGIN RSA PRIVATE KEY-----\nprivate\n-----END RSA PRIVATE KEY-----\nafter\n";
    let out = redact_credentials(input).unwrap();
    assert!(out.contains("public"));
    assert!(!out.contains("\nprivate\n"));
    assert!(out.ends_with("after\n"));
    assert_eq!(
        redact_credentials("a\n-----BEGIN PRIVATE KEY-----\nsecret").unwrap(),
        "a\n[REDACTED_SECRET]"
    );
}

#[test]
fn aws_pair_unquoted_and_bearer() {
    let out = redact_credentials("AWS_ACCESS_KEY_ID=AKIAIOSFODNN7EXAMPLE\nAWS_SECRET_ACCESS_KEY=secret-access-123\nAuthorization: Bearer abcdefghijklmnop\n").unwrap();
    for secret in [
        "AKIAIOSFODNN7EXAMPLE",
        "secret-access-123",
        "abcdefghijklmnop",
    ] {
        assert!(!out.contains(secret));
    }
}

#[test]
fn unrelated_data_keeps_exact_bytes_and_types() {
    let input = "[\r\n{\"value\":null,\"text\":\"true\\nfalse\",\"enabled\":true},\r\n{\"value\":\"\",\"text\":\"normal\",\"enabled\":false}\r\n]\r\n";
    assert_eq!(redact_credentials(input).unwrap(), input);
}

#[test]
fn harmless_key_names_and_prefix_boundaries_are_preserved() {
    let input = format!(
        r#"{{"password_hint":"visible", "secret_count":4, "value":"prefixsk-{}"}}"#,
        "a".repeat(30)
    );
    assert_eq!(redact_credentials(&input).unwrap(), input);
}

#[test]
fn unicode_escaped_keys_and_adjacent_aws_ids_are_masked() {
    let input = r#"{"api_\u006bey":"hidden", "token":"AKIAIOSFODNN7EXAMPLE,ASIAIOSFODNN7EXAMPLE"}"#;
    let out = redact_credentials(input).unwrap();
    assert!(!out.contains("hidden"));
    assert!(!out.contains("AKIAIOSFODNN7EXAMPLE"));
    assert!(!out.contains("ASIAIOSFODNN7EXAMPLE"));
}

#[test]
fn redaction_is_idempotent_for_all_assignment_forms() {
    let input = "password=abc\ntoken='abc'\nsecret=\"abc\"\n";
    let once = redact_credentials(input).unwrap();
    assert_eq!(redact_credentials(&once).unwrap(), once);
}

#[test]
fn structural_sensitive_values_preserve_valid_json() {
    let input =
        r#"{"password":["abc","def"],"token":{"secret":"nested-secret","ok":true},"ok":true}"#;
    let out = redact_credentials(input).unwrap();
    let value: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(value["password"], serde_json::json!(["abc", "def"]));
    assert_eq!(value["token"]["secret"], "[REDACTED_SECRET]");
    assert_eq!(value["ok"], true);
}

#[test]
fn escaped_sensitive_keys_mask_all_json_scalars_consistently() {
    for scalar in ["123456", "true", "null", "\"secret-value\""] {
        let input = format!(r#"{{"api_\u006bey":{scalar},"ok":1}}"#);
        let out = redact_credentials(&input).unwrap();
        let value: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(value["api_key"], "[REDACTED_SECRET]");
        assert_eq!(value["ok"], 1);
    }
}

#[test]
fn yaml_doubled_quotes_blocks_and_toml_triple_quotes_are_masked() {
    for input in [
        "password: 'it''s-a-secret'\nvisible: true\n",
        "password: |\n  first-secret\n  second-secret\nvisible: true\n",
        "password: >-\n  first-secret\n  second-secret\nvisible: true\n",
        "password = \"\"\"first-secret\nsecond-secret\"\"\"\nvisible = true\n",
        "password = '''first-secret\nsecond-secret'''\nvisible = true\n",
    ] {
        let out = redact_credentials(input).unwrap();
        assert!(!out.contains("secret'"), "{out}");
        assert!(!out.contains("first-secret"), "{out}");
        assert!(!out.contains("second-secret"), "{out}");
        assert!(out.contains("visible"), "{out}");
        assert_eq!(redact_credentials(&out).unwrap(), out);
    }
}

#[test]
fn yaml_sequence_blocks_and_toml_closing_quote_runs() {
    let yaml = "list:\n  - password: |\n      secret-body\n    other: okay\n";
    let masked = redact_credentials(yaml).unwrap();
    assert!(!masked.contains("secret-body"));
    assert!(masked.contains("other: okay"));
    for (delimiter, extra) in [
        ("\"\"\"", "\""),
        ("\"\"\"", "\"\""),
        ("'''", "'"),
        ("'''", "''"),
    ] {
        let toml = format!("password = {delimiter}abc{delimiter}{extra}\nok = true\n");
        assert!(toml::from_str::<toml::Value>(&toml).is_ok());
        let masked = redact_credentials(&toml).unwrap();
        let parsed: toml::Value = toml::from_str(&masked).unwrap();
        assert_eq!(parsed["password"].as_str().unwrap(), "[REDACTED_SECRET]");
        assert_eq!(parsed["ok"].as_bool(), Some(true));
    }
}

#[test]
fn common_service_keys_are_hidden() {
    let tail = "a1B2".repeat(12);
    for start in [
        "gho_", "ghu_", "ghs_", "ghr_", "xoxb-", "xoxp-", "glpat-", "sk_live_", "rk_live_",
    ] {
        let key = format!("{start}{tail}");
        let out = redact_credentials(&format!("send({key})\n")).unwrap();
        assert!(!out.contains(&tail), "{start} stays visible");
    }
    for (start, length) in [("AIza", 35), ("npm_", 36)] {
        let key = format!("{start}{}", &tail[..length]);
        let out = redact_credentials(&format!("send({key})\n")).unwrap();
        assert!(!out.contains(&key), "{start} stays visible");
    }
    let code = "npm_config_registry sk_live_mode xoxo-hugs AIzawl\n";
    assert_eq!(redact_credentials(code).unwrap(), code);
}

#[test]
fn basic_authorization_and_netrc_passwords_are_masked() {
    use kedvio::commands::pack::{redact_credentials, redact_source_credentials};
    let secret = "dXNlcjpodW50ZXIyLXNlY3JldA==";
    for text in [
        format!("Authorization: Basic {secret}\n"),
        format!("curl -H 'authorization: basic {secret}' https://example.com\n"),
        format!("{{\"Proxy-Authorization\": \"Basic {secret}\"}}\n"),
        format!("headers[\"Authorization\"] = \"Basic {secret}\"\n"),
    ] {
        for masked in [
            redact_credentials(&text).unwrap(),
            redact_source_credentials(&text).unwrap(),
        ] {
            assert!(!masked.contains(secret), "{masked}");
            assert!(masked.contains("REDACTED_SECRET"), "{masked}");
        }
    }
    let netrc = "machine example.com\n  login ada\n  password hunter2-x\ndefault login ada password \"two words\"\n";
    let masked = redact_credentials(netrc).unwrap();
    assert!(
        !masked.contains("hunter2") && !masked.contains("two words"),
        "{masked}"
    );
    assert!(
        masked.contains("example.com") && masked.contains("login ada"),
        "{masked}"
    );
    assert_eq!(redact_credentials(&masked).unwrap(), masked);

    let short = redact_credentials("Authorization: Basic YTpi\n").unwrap();
    assert!(!short.contains("YTpi"), "{short}");
    let prose = "Basic authentication sends the default password with each request.\n";
    assert_eq!(redact_credentials(prose).unwrap(), prose);
}
