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

fn assert_masks(source: &str, expected: &str) {
    use kedvio::commands::pack::redact_source_credentials;
    let masked = redact_source_credentials(source).unwrap();
    assert_eq!(masked, expected, "{source}");
    assert_eq!(redact_source_credentials(&masked).unwrap(), masked);
}

#[test]
fn literals_assigned_through_a_type_annotation_are_masked() {
    for declaration in [
        "const password: string = ",
        "const password: string | undefined = ",
        "const token: Array<Record<string, () => string>> = ",
        "class A { private password?: string = ",
        "class A { @Input() secret!: string = ",
        "function f(name: string, token: { raw: string } = ",
        "const PASSWORD: &str = ",
        "pub const PASSWORD: &'static str = ",
        "static TOKEN: std::borrow::Cow<'static, str> = ",
        "let mut secret: [&str; 1] = ",
        "api_key: Optional[str] = ",
        "def f(user, *, password: str | None=",
        "token: dict[\n    str, str\n] = ",
        "let password: String = ",
        "if let token: String? = ",
    ] {
        assert_masks(
            &format!("{declaration}\"typed-fixture\";\n"),
            &format!("{declaration}\"[REDACTED_SECRET]\";\n"),
        );
    }
}

#[test]
fn an_apostrophe_after_a_lifetime_does_not_hide_the_literal() {
    assert_masks(
        "const PASSWORD: &'static str = \"don't-fixture\";\n",
        "const PASSWORD: &'static str = \"[REDACTED_SECRET]\";\n",
    );
}

#[test]
fn prefixed_and_raw_literals_are_masked_to_their_own_closing_delimiter() {
    for (source, expected) in [
        (
            "const PASSWORD: &str = r\"typed-fixture\";",
            "const PASSWORD: &str = r\"[REDACTED_SECRET]\";",
        ),
        (
            "const TOKEN: &[u8] = br##\"one\"# two\n\\\"##; let a = \"kept\";",
            "const TOKEN: &[u8] = br##\"[REDACTED_SECRET]\"##; let a = \"kept\";",
        ),
        (
            "let secret = r#\"\"\"#; let a = \"kept\";",
            "let secret = r#\"[REDACTED_SECRET]\"#; let a = \"kept\";",
        ),
    ] {
        assert_masks(source, expected);
    }
}

#[test]
fn colons_that_are_not_annotations_of_a_sensitive_name_leave_literals_alone() {
    for source in [
        "switch kind {\ncase .password: title = \"Password\"\ncase .name, .token: title = \"Token\"\n}\n",
        "switch (kind) { case password: title = \"Password\"; case 'token': title = \"Token\"; }\n",
        "if token: name = \"x\"\nwhile not token: name = \"x\"\nif user.token: name = \"x\"\n",
        "const c = { token: kind == \"x\", secret: kind === \"y\", password: kind >= \"z\" };\n",
        "const c = ready ? token : name = \"x\";\n",
        "f(token: value, name = \"x\")\n",
        "func f(token: Token) { name = \"x\" }\n",
        "let password: String\nname = \"x\"\n",
        "run(|token: Token| name = \"x\");\n",
        "let previous_token: String = \"x\"\n",
        "let names: [password: String] = \"x\"\n",
        "const password: string = load(\"name\");\nlet token: Option<String> = None;\n",
        "#\"note\" about names\npassword = str(password)\nname = \"a\"# end\n",
    ] {
        assert_masks(source, source);
    }
}

#[test]
fn long_unbalanced_annotations_stay_bounded() {
    let source = ")>: token = \"a\" ".repeat(60_000);
    let started = std::time::Instant::now();
    kedvio::commands::pack::redact_source_credentials(&source).unwrap();
    let source = ")>= \"a\"".repeat(120_000);
    kedvio::commands::pack::redact_source_credentials(&source).unwrap();
    assert!(started.elapsed().as_secs() < 30);
}

fn assert_stable(source: &str, expected: &str) {
    use kedvio::commands::pack::redact_source_credentials;
    let masked = redact_source_credentials(source).unwrap();
    assert_eq!(masked, expected);
    assert_eq!(redact_source_credentials(&masked).unwrap(), masked);
}

#[test]
fn rust_paths_in_documentation_are_not_configuration_values() {
    for source in [
        "/// `input.peek(token::Brace)`\n",
        "/// see [`winnow::token::one_of`][crate::token::one_of]\n",
        "/// [`token::Brace`]: struct@token::Brace\n",
        "/// - `input.peek(token::Brace)`\npub fn peek<T: Peek>(&self, token: T) -> bool {\n    peek_impl(self, T::Token::peek)\n}\n/// Uses `peek`.\n",
    ] {
        assert_stable(source, source);
    }
}

#[test]
fn a_path_does_not_hide_a_credential_that_follows_it() {
    assert_stable(
        "const dsn = `token::password=fixture-secret`;\n",
        "const dsn = `token::password=[REDACTED_SECRET]`;\n",
    );
}

#[test]
fn masking_a_literal_keeps_its_closing_delimiter() {
    let code = "function f(token: T) { return token; }\nconst after = `x`;\n";
    for (literal, expected) in [
        ("`password=fixture-secret`", "`password=[REDACTED_SECRET]`"),
        ("`token: fixture-secret`", "`token: \"[REDACTED_SECRET]\"`"),
        (
            "`password: |\n  fixture-secret`",
            "`password: \"[REDACTED_SECRET]\"\n`",
        ),
        (
            "`-----BEGIN PRIVATE KEY-----\nfixture-secret`",
            "`[REDACTED_SECRET]`",
        ),
        (
            "'-----BEGIN PRIVATE KEY-----fixture-secret'",
            "'[REDACTED_SECRET]'",
        ),
        (
            "\"\"\"\npassword: |\n  fixture-secret\"\"\"",
            "\"\"\"\npassword: \"[REDACTED_SECRET]\"\n\"\"\"",
        ),
    ] {
        assert_stable(
            &format!("const dsn = {literal};\n{code}"),
            &format!("const dsn = {expected};\n{code}"),
        );
    }
}

#[test]
fn escaped_quotes_around_a_value_survive_masking() {
    let code = "f(token: T); after = \"x\";\n";
    for (literal, expected) in [
        (
            r"'password=\'fixture-secret\''",
            r"'password=\'[REDACTED_SECRET]\''",
        ),
        (
            r"'dsn=\'password=fixture-secret\''",
            r"'dsn=\'password=[REDACTED_SECRET]\''",
        ),
        (
            r#""\x41 password=\"fixture \\\"secret\" z""#,
            r#""\x41 password=\"[REDACTED_SECRET]\" z""#,
        ),
        (
            r#""\x41 password=\"fixture-secret""#,
            r#""\x41 password=\"[REDACTED_SECRET]""#,
        ),
        (
            r#""\x41 token: fixture-secret""#,
            r#""\x41 token: [REDACTED_SECRET]""#,
        ),
        (
            r#""token: fixture-secret""#,
            r#""token: \"[REDACTED_SECRET]\"""#,
        ),
        ("'password: |'", "'password: \"[REDACTED_SECRET]\"'"),
    ] {
        assert_stable(
            &format!("a = {literal}; {code}"),
            &format!("a = {expected}; {code}"),
        );
    }
}

#[test]
fn masking_inside_a_json_string_keeps_the_document_valid() {
    use kedvio::commands::pack::redact_credentials;
    let source = r#"{"a":"token: fixture-secret","b":"password=\"fixture-secret\"","c":1}"#;
    let masked = redact_credentials(source).unwrap();
    let value: serde_json::Value = serde_json::from_str(&masked).unwrap();
    assert_eq!(value["a"], "token: \"[REDACTED_SECRET]\"");
    assert_eq!(value["b"], "password=\"[REDACTED_SECRET]\"");
    assert_eq!(value["c"], 1);
    assert_eq!(redact_credentials(&masked).unwrap(), masked);
}

#[test]
fn keys_closed_by_an_escaped_quote_are_masked() {
    use kedvio::commands::pack::redact_credentials;
    for (source, expected) in [
        (
            r#"log: {\"password\": \"fixture secret\", \"user\": \"bob\"}"#,
            r#"log: {\"password\": \"[REDACTED_SECRET]\", \"user\": \"bob\"}"#,
        ),
        (
            r#"{\"token\":\"fixture \\\"secret\",\"port\":80}"#,
            r#"{\"token\":\"[REDACTED_SECRET]\",\"port\":80}"#,
        ),
        (
            r#"{\\\"api_key\\\": \\\"fixture-secret\\\", \\\"a\\\": 1}"#,
            r#"{\\\"api_key\\\": \\\"[REDACTED_SECRET]\\\", \\\"a\\\": 1}"#,
        ),
        (
            r#"{\\"secret\\": \\"fixture-secret\\", \\"a\\": 1}"#,
            r#"{\\"secret\\": \\"[REDACTED_SECRET]\\", \\"a\\": 1}"#,
        ),
        (
            r#"{\"password\": 123456, \"port\": 80}"#,
            r#"{\"password\": \"[REDACTED_SECRET]\", \"port\": 80}"#,
        ),
        (
            r"{\'password\': \'fixture-secret\', \'a\': 1}",
            r"{\'password\': \'[REDACTED_SECRET]\', \'a\': 1}",
        ),
        (
            r#"{\"password\": \"fixture-secret\"} level="info""#,
            r#"{\"password\": \"[REDACTED_SECRET]\"} level="info""#,
        ),
        (
            "{\\\"password\\\": \\\"fixture-secret\nnext: \"kept\"\n",
            "{\\\"password\\\": \\\"[REDACTED_SECRET]\nnext: \"kept\"\n",
        ),
        (
            r#"{\"passwords\": \"kept\", \"token_count\": 3}"#,
            r#"{\"passwords\": \"kept\", \"token_count\": 3}"#,
        ),
    ] {
        let masked = redact_credentials(source).unwrap();
        assert_eq!(masked, expected);
        assert_eq!(redact_credentials(&masked).unwrap(), masked);
    }
    assert_stable(
        "const body = `{\\\"password\\\": \\\"fixture-secret\\\"}`; f(token: T);\n",
        "const body = `{\\\"password\\\": \\\"[REDACTED_SECRET]\\\"}`; f(token: T);\n",
    );
}
