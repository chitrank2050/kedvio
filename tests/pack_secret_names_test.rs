//! Credentials are found by the words of a name, whatever its case style or affixes.

#![allow(clippy::unwrap_used)]
use kedvio::commands::pack::{redact_credentials, redact_file_content, redact_source_credentials};

const MASK: &str = "[REDACTED_SECRET]";

const SENSITIVE: &[&str] = &[
    "password",
    "PASSWORD",
    "PassWord",
    "DB_PASSWORD",
    "dbPassword",
    "DBPassword",
    "db-password",
    "PGPASSWORD",
    "password2",
    "PASSWORD_PROD",
    "clientSecret",
    "client_secret",
    "client-secret",
    "ClientSecret",
    "SECRET_KEY_BASE",
    "jwtSecret",
    "secret_value",
    "authToken",
    "auth-token",
    "_authToken",
    "authtoken",
    "GITHUB_TOKEN",
    "refreshToken",
    "API_TOKEN_V2",
    "password_reset_token",
    "apiKey",
    "APIKey",
    "OPENAI_API_KEY",
    "x-api-key",
    "api_key_prod",
    "stripeApiKey",
    "sshPrivateKey",
    "SIGNING_PRIVATE_KEY",
    "awsSecretAccessKey",
    "passwd",
    "DB_PASSWD",
    "dbPasswd",
    "passphrase",
    "SSH_PASSPHRASE",
    "keyPassphrase",
    "sshPassPhrase",
    "MYSQL_PWD",
    "dbPwd",
    "SMTP_PASS",
    "DB_PASS",
    "smtpPass",
    "db-pass",
    "dbpass",
    "ADMIN_PASS_PROD",
    "encryption_key",
    "ENCRYPTION_KEY",
    "encryptionKey",
    "signing_key",
    "jwtSigningKey",
    "RAILS_MASTER_KEY",
    "service_role_key",
    "SUPABASE_SERVICE_ROLE_KEY",
];

const HARMLESS: &[&str] = &[
    "token_count",
    "tokenCount",
    "max_tokens",
    "maxTokens",
    "MAX_TOKENS",
    "tokenizer",
    "tokenize",
    "tokens",
    "TokenStream",
    "token_ratio",
    "last_token_pos",
    "charsPerToken",
    "token_type",
    "TOKEN_LIMIT",
    "token-budget",
    "token_expiry",
    "eos_token",
    "password_policy",
    "passwordPolicy",
    "password_min_length",
    "PASSWORD_FILE",
    "has_password",
    "HAVE_PASSWD",
    "requirePassword",
    "forgotPassword",
    "secret_name",
    "secretName",
    "SECRET_NAME",
    "secretary",
    "api_key_id",
    "apiKeyHeader",
    "private_key_path",
    "keyboard",
    "id-token",
    "author",
    "PWD",
    "pwd",
    "OLDPWD",
    "INIT_PWD",
    "passwd_file",
    "passphrase_hint",
    "pass",
    "pass_count",
    "db_pass_count",
    "bypass",
    "passthrough",
    "passed",
    "compass",
    "first_pass",
    "renderPass",
    "proxy_pass",
    "primary_key",
    "sort_key",
    "cacheKey",
    "publicKey",
    "publicKeyId",
    "role_key",
    "signing_key_id",
    "encryptionKeyArn",
    "encryption",
];

#[test]
fn configuration_names_are_matched_by_their_words() {
    for name in SENSITIVE {
        for (source, expected) in [
            (
                format!("{name}=fixture-value\nnext=kept\n"),
                format!("{name}={MASK}\nnext=kept\n"),
            ),
            (
                format!("{name}: fixture-value\nnext: kept\n"),
                format!("{name}: \"{MASK}\"\nnext: kept\n"),
            ),
            (
                format!("{{\"{name}\": \"fixture-value\", \"next\": 1}}"),
                format!("{{\"{name}\": \"{MASK}\", \"next\": 1}}"),
            ),
            (
                format!("{name}: |\n  fixture\n  value\nnext: kept\n"),
                format!("{name}: \"{MASK}\"\nnext: kept\n"),
            ),
            (
                format!("{name}:\n  fixture-value\nnext: kept\n"),
                format!("{name}:\n  \"{MASK}\"\nnext: kept\n"),
            ),
            (
                format!("{name} = \"\"\"\nfixture\n\"\"\"\nnext = 1\n"),
                format!("{name} = \"{MASK}\"\nnext = 1\n"),
            ),
        ] {
            let masked = redact_credentials(&source).unwrap();
            assert_eq!(masked, expected);
            assert_eq!(redact_credentials(&masked).unwrap(), masked, "{source}");
        }
    }
}

#[test]
fn harmless_configuration_names_are_kept() {
    for name in HARMLESS {
        for source in [
            format!("{name}=visible\n"),
            format!("{name}: visible\n"),
            format!("{{\"{name}\": \"visible\"}}"),
            format!("{{\"{name}\": 4096}}"),
            format!("{name}: |\n  visible\n  text\n"),
            format!("{name}:\n  visible\n"),
            format!("{name} = \"\"\"\nvisible\n\"\"\"\n"),
        ] {
            assert_eq!(redact_credentials(&source).unwrap(), source);
        }
    }
}

#[test]
fn source_names_are_matched_by_their_words() {
    for name in SENSITIVE {
        let mut cases = vec![(
            format!("x = {{\"{name}\": \"fixture-value\"}}"),
            format!("x = {{\"{name}\": \"{MASK}\"}}"),
        )];
        if !name.contains('-') {
            for (before, after) in [
                ("let ", " = \"@\";"),
                ("const ", ": &str = \"@\";"),
                ("let ", ": String? = \"@\""),
                ("let ", " = Some(\"@\");"),
                ("const ", " =\n  \"@\";"),
                ("this.", " = '@';"),
                ("connect(", "=\"@\")"),
            ] {
                let source = format!("{before}{name}{after}");
                cases.push((
                    source.replace('@', "fixture-value"),
                    source.replace('@', MASK),
                ));
            }
        }
        for (source, expected) in cases {
            let masked = redact_source_credentials(&source).unwrap();
            assert_eq!(masked, expected);
            assert_eq!(redact_source_credentials(&masked).unwrap(), masked);
        }
    }
}

#[test]
fn harmless_source_names_and_expressions_are_kept() {
    for name in HARMLESS {
        let mut sources = vec![format!("x = {{\"{name}\": \"visible\"}}")];
        if !name.contains('-') {
            sources.push(format!("let {name} = \"visible\";"));
            sources.push(format!("const {name}: &str = \"visible\";"));
            sources.push(format!("let {name} = Some(\"visible\");"));
        }
        for source in sources {
            assert_eq!(redact_source_credentials(&source).unwrap(), source);
        }
    }
    for source in [
        "let access_token = AuthToken::parse(input)?;",
        "fn login(db_password: &str, apiKey: Option<String>) -> AuthToken {}",
        "use crate::api_token::{self, AccessToken};",
        "let path = \"kedvio::auth_token::parse\";",
        "let api_token = std::env::var(\"API_TOKEN\")?;",
        "println!(\"{db_password:?} {password:?} {token:>8} {api_key:#?} {token:.1}\");",
        "let label = \"Enter your client secret\";",
    ] {
        assert_eq!(redact_source_credentials(source).unwrap(), source);
    }
}

#[test]
fn a_value_that_reads_like_a_name_is_still_a_value() {
    assert_eq!(
        redact_source_credentials("let password = Some(\"prod-db-password\");").unwrap(),
        format!("let password = Some(\"{MASK}\");")
    );
}

#[test]
fn paths_through_a_named_module_are_kept_in_text() {
    for source in [
        "Call AuthToken::parse or api_token::load.\n",
        "- `InitToken::{init, get}` and `AuthToken::<u8>::new`\n",
        "test auth::access_token::expires ... ok\n",
        "test session_token::expires ... ok\n",
    ] {
        assert_eq!(redact_credentials(source).unwrap(), source);
    }
}

#[test]
fn references_to_a_secret_are_kept_but_their_defaults_are_masked() {
    for source in [
        "GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n",
        "DB_PASSWORD=${DB_PASSWORD}\n",
        "password: ${DB_PASSWORD}\n",
        "DB_PASSWORD: ${DB_PASSWORD:?missing}\n",
        "GH_TOKEN=\"$RELEASE_TOKEN\" gh auth\n",
        "GH_TOKEN=$RELEASE_TOKEN gh auth\n",
        "GH_TOKEN=\"${RELEASE_TOKEN:-${GH_TOKEN:-}}\" git\n",
        "GH_TOKEN: \"${{ secrets.GH_TOKEN }}\"\n",
        "{\"apiKey\": \"${API_KEY}\"}",
        "test -n \"${API_TOKEN:-}\" && echo ${API_TOKEN:?not set}\n",
        "url: https://x:$GH_TOKEN@example.com/a.git\n",
        "git clone https://x-access-token:${TOKEN}@example.com/${REPO}\n",
    ] {
        assert_eq!(redact_credentials(source).unwrap(), source);
    }
    for (source, expected) in [
        (
            "DB_PASSWORD: ${PASS:-fixture-value}\nnext: kept\n",
            format!("DB_PASSWORD: \"{MASK}\"\nnext: kept\n"),
        ),
        (
            "echo ${API_TOKEN:-fixture-value} kept\n",
            format!("echo ${{API_TOKEN:-{MASK}}} kept\n"),
        ),
        (
            "DB_PASSWORD=\"${PASS:-fixture-value}\"\n",
            format!("DB_PASSWORD=\"{MASK}\"\n"),
        ),
        (
            "echo ${API_TOKEN:-${OTHER:-fixture-value}} kept\n",
            format!("echo ${{API_TOKEN:-{MASK}}} kept\n"),
        ),
        (
            "DB_PASSWORD=${token:-fixture value\nnext=kept\n",
            format!("DB_PASSWORD={MASK}\nnext=kept\n"),
        ),
        (
            "https://${API_TOKEN:-fixture-value}@example.com/a.git\n",
            format!("https://${{API_TOKEN:-{MASK}}}@example.com/a.git\n"),
        ),
        (
            "DB_PASSWORD=$ecret-value\n",
            format!("DB_PASSWORD={MASK}\n"),
        ),
        (
            "DB_PASSWORD=${PASS:-fixture value}\nnext=kept\n",
            format!("DB_PASSWORD={MASK}\nnext=kept\n"),
        ),
        (
            "TOKEN: ${{ secrets.T || 'fixture-value' }}\nnext: kept\n",
            format!("TOKEN: \"{MASK}\"\nnext: kept\n"),
        ),
        (
            "DB_PASSWORD=${PASS}fixture-value\nnext=kept\n",
            format!("DB_PASSWORD={MASK}\nnext=kept\n"),
        ),
    ] {
        let masked = redact_credentials(source).unwrap();
        assert_eq!(masked, expected);
        assert_eq!(redact_credentials(&masked).unwrap(), masked);
    }
}

#[test]
fn packed_environment_files_mask_prefixed_names() {
    let masked = redact_file_content(
        ".env",
        "export DB_PASSWORD=fixture-one\nCLIENT_SECRET='fixture-two'\nMAX_TOKENS=4096\n",
    )
    .unwrap();
    assert_eq!(
        masked,
        format!("export DB_PASSWORD={MASK}\nCLIENT_SECRET='{MASK}'\nMAX_TOKENS=4096\n")
    );
}

#[test]
fn long_names_and_rejected_names_stay_linear() {
    let started = std::time::Instant::now();
    for unit in [
        "token-",
        "token_count=",
        "max_token_count: |\n",
        "api_key_id:\n  ",
        "://a:",
        "a://b:c@",
    ] {
        redact_credentials(&unit.repeat(20_000)).unwrap();
        redact_source_credentials(&unit.repeat(20_000)).unwrap();
    }
    assert!(started.elapsed().as_secs() < 30, "{:?}", started.elapsed());
}

#[test]
fn passwords_in_addresses_are_masked_whatever_the_name() {
    for (address, expected) in [
        ("postgres://app:pw-1x@host/db", "postgres://app:@/db"),
        (
            "postgres://app:pw-1x@host:5432/db?a=b",
            "postgres://app:@:5432/db?a=b",
        ),
        ("redis://:pw-1x@host", "redis://:@"),
        ("mongodb+srv://app:p%40ss@host/", "mongodb+srv://app:@/"),
        ("postgres://app:p@ss#1?@host/db", "postgres://app:@/db"),
        (
            "https://x-access-token:pw-1x@host/a.git",
            "https://x-access-token:@/a.git",
        ),
        (
            "postgres://${USER}:pw-1x@host/db",
            "postgres://${USER}:@/db",
        ),
        (
            "postgres://app:${PASS:-pw-1x}@host/db",
            "postgres://app:@/db",
        ),
        (
            "amqp://a:pw-1x@host,amqp://b:pw-2x@host",
            "amqp://a:@,amqp://b:@",
        ),
    ] {
        // `@` stands for the masked password and the host after it.
        let expected = expected.replace('@', &format!("{MASK}@host"));
        for wrapper in [
            "DATABASE_URL=~\n",
            "url: ~\n",
            "url: \"~\"\n",
            "{\"url\": \"~\"}",
            "See <~> or `~`.\n",
        ] {
            let source = wrapper.replace('~', address);
            let masked = redact_credentials(&source).unwrap();
            assert_eq!(masked, wrapper.replace('~', &expected));
            assert_eq!(redact_credentials(&masked).unwrap(), masked);
        }
        for wrapper in [
            "let url = \"~\";",
            "connect('~')",
            "// ~\n",
            "x = \"\"\"\n~\n\"\"\"\n",
        ] {
            let source = wrapper.replace('~', address);
            let masked = redact_source_credentials(&source).unwrap();
            assert_eq!(masked, wrapper.replace('~', &expected));
            assert_eq!(redact_source_credentials(&masked).unwrap(), masked);
        }
    }
}

#[test]
fn addresses_without_a_password_are_kept() {
    for address in [
        "ssh://git@host/a.git",
        "git@host:org/a.git",
        "http://host:8080/@scope/pkg",
        "http://host:8080",
        "http://host:8080?mail=a@b.example",
        "http://host:8080#a@b",
        "https://host/a:b@c",
        "docker://alpine:3.20@sha256:0123abcd",
        "postgres://app:${DB_PASSWORD}@host/db",
        "postgres://${USER}:${PASS}@${HOST}/db",
        "postgres://app:${encodeURIComponent(value)}@host/db",
        "postgres://{user}:{pw}@{host}/db",
        "postgres://{}:{}@{}/db",
        "postgres://%s:%s@%s/db",
        "postgres://<user>:<password>@<host>/db",
    ] {
        for source in [
            format!("ADDRESS={address}\n"),
            format!("url: \"{address}\"\n"),
        ] {
            assert_eq!(redact_credentials(&source).unwrap(), source);
        }
        let source = format!("let url = `{address}`; // {address}\n");
        assert_eq!(redact_source_credentials(&source).unwrap(), source);
    }
}
