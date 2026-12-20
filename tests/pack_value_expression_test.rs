//! Credentials anywhere in the value of a sensitive name are masked; ordinary code is not.
#![allow(clippy::unwrap_used)]
use kedvio::commands::pack::{redact_credentials, redact_source_credentials};

const MASK: &str = "[REDACTED_SECRET]";

/// Masks `source`, whose made-up credentials are written `@name@`, and expects only those gone.
fn assert_source(source: &str) {
    assert_masked(source, redact_source_credentials);
}

fn assert_configuration(source: &str) {
    assert_masked(source, redact_credentials);
}

fn assert_masked(
    template: &str,
    redact: fn(&str) -> Result<String, kedvio::core::error::KedvioError>,
) {
    let mut expected = String::new();
    for (index, part) in template.split('@').enumerate() {
        expected.push_str(if index % 2 == 1 { MASK } else { part });
    }
    let masked = redact(&template.replace('@', "")).unwrap();
    assert_eq!(masked, expected, "{template}");
    assert_eq!(redact(&masked).unwrap(), masked, "not idempotent");
}

#[test]
fn values_wrapped_in_calls_are_masked() {
    for source in [
        "let password = Some(\"@fixture@\");\n",
        "let token = String::from(\"@fixture@\");\n",
        "let token = Some(String::from(\"@fixture@\"));\n",
        "const API_KEY: Option<&str> = Some(\"@fixture@\");\n",
        "let c = Config { password: Some(\"@one@\".into()), name: \"kept\", token: Some(\"@two@\") };\n",
        "self.password = Some(\"@fixture@\");\n",
        "let token = SecretString::new(\n    \"@fixture@\".to_owned(),\n);\n",
        "let secret = Some::<&str>(\"@fixture@\");\n",
        "let secret = Zeroizing::new(b\"@fixture@\");\n",
        "let secret = Some(r#\"@fixture@\"#);\n",
        "let password = env(\"DB_PASSWORD\").unwrap_or(\"@fixture@\");\n",
        "let password = env(\"DB_PASSWORD\").unwrap_or_else(|_| \"@fixture@\".into());\n",
        "password = os.getenv(\"DB_PASSWORD\", \"@fixture@\")\n",
        "password = os.environ.get('DB_PASSWORD', '@fixture@')\n",
        "connect(user=\"kept\", token=SecretStr(\"@fixture@\"))\n",
        "const o = { \"token\": new Secret(\"@one@\"), 'password': String('@two@'), a: \"kept\" };\n",
        "let secret = Data(\"@fixture@\".utf8)\n",
        "password := aws.String(\"@fixture@\")\n",
    ] {
        assert_source(source);
    }
}

#[test]
fn values_after_a_line_break_are_masked() {
    for source in [
        "let password =\n    \"@fixture@\";\nlet name = \"kept\";\n",
        "let secret: &str =\r\n    \"@fixture@\";\r\n",
        "password = \\\n    \"@fixture@\"\nname = \"kept\"\n",
        "password = (\n    \"@one@\"\n    \"@two@\"\n)\nname = \"kept\"\n",
        "let c = C {\n    password:\n        \"@fixture@\",\n    name: \"kept\",\n};\n",
        "let token =\n    Some(\n        \"@fixture@\"\n    )\nlet name = \"kept\"\n",
        "const token = // the \"staging\" one\n  \"@fixture@\";\n",
        "const token = /* note\n */ \"@fixture@\";\n",
    ] {
        assert_source(source);
    }
}

#[test]
fn alternatives_parts_and_elements_of_a_value_are_masked() {
    for source in [
        "const token = process.env.TOKEN ?? \"@one@\" ;\n",
        "const token = process.env.TOKEN || '@one@';\n",
        "const token = process.env.TOKEN\n  || '@one@';\n",
        "password = load(\"name\") or \"@one@\"\n",
        "const password = ready ? \"@one@\" : \"@two@\";\n",
        "password = \"@one@\" if mode == \"kept\" else \"@two@\"\n",
        "const password = \"@one@\" + \"@two@\";\n",
        "let password = if ready { \"@one@\" } else { \"@two@\" };\n",
        "let password = &[\"@one@\", \"@two@\"];\n",
        "let token = vec![\"@one@\", \"@two@\"];\n",
        "password ||= \"@one@\";\npassword += \"@two@\";\n",
        "password = f\"@one@\"\n",
    ] {
        assert_source(source);
    }
}

#[test]
fn ordinary_code_near_a_sensitive_name_is_unchanged() {
    for source in [
        "const password = load(\"name\");\nlet name = Some(\"kept\");\n",
        "password = os.getenv(\"DB_PASSWORD\")\nname = \"kept\"\n",
        "let token = std::env::var(\"TOKEN\").expect(\"TOKEN is not set\");\n",
        "let token = config.tokens[\"primary\"];\n",
        "let password = Path::new(\"config/password.txt\");\n",
        "let secret = std::fs::read_to_string(\"run/secret\")?;\n",
        "let token = PathBuf::from(\"run/token\");\n",
        "token = os.Getenv(\"TOKEN\")\nname := viper.GetString(\"name\")\n",
        "let token = Arg::new(\"token\").long(\"token\").help(\"Access token\");\n",
        "let token = flag.String(\"token\", \"\", \"usage\")\n",
        "const ok = password === \"kept\" || Some(\"kept\");\n",
        "const password = kind === \"kept\" ? first : second;\n",
        "switch kind {\ncase .password: return Text(\"Password\")\ncase token: Some(\"x\")\n}\n",
        "if token: Foo(\"x\")\n",
        "class Token:\n    \"\"\"Documented.\"\"\"\n    name = \"kept\"\n",
        "let password: String\nprint(\"kept\")\n",
        "let password = read()\nprint(String(\"kept\"))\n\"kept\"\n",
        "fn f(password: &str, name: &str) -> Option<&str> {\n    Some(\"kept\")\n}\n",
        "let token = match kind { Kind::A => \"a\", _ => \"b\" };\n",
        "guard let token = read() else { return String(\"missing\") }\n",
        "let token = lexer.next(); // a \"quoted\" note\n",
        "let token = Field(label: \"Token\", hint = \"kept\");\n",
        "token = (token || '') + escaped\npassword = password + b'\\x00' * 8\n",
        "const token = Buffer.from(name + ':' + pass, 'utf8').toString('base64');\n",
        "c = {'password': config.get(server, 'password')}\n",
        "def next(self) -> Token:\n    \"\"\"Documented.\"\"\"\n",
        "let token = check().ok_or(Error::Missing(\"token\"))?;\n",
        "f(|token: Token| Some(\"kept\"));\nsorted(x, key=lambda token: Item(\"kept\"))\n",
    ] {
        assert_source(source);
    }
}

#[test]
fn configuration_values_in_calls_and_on_the_next_line_are_masked() {
    for source in [
        "token = @Some(\"fixture\")@\nname = \"kept\"\n",
        "token = @wrap(\"one\", \"two\")@; name = \"kept\"\n",
        "password:\n  \"@fixture@\"\nnext: kept\n",
        "secret:\n  '@fixture@'\nnext: kept\n",
        "password =\n  \"@fixture@\"\nnext = \"kept\"\n",
        "{\n  \"password\":\n    \"@fixture@\",\n  \"next\": \"kept\"\n}\n",
    ] {
        assert_configuration(source);
    }
    assert_eq!(
        redact_credentials("password: # note\n  fixture\nnext: kept\n").unwrap(),
        "password: # note\n  \"[REDACTED_SECRET]\"\nnext: kept\n"
    );
    for source in [
        "password:\n  min_length: 8\nnext: kept\n",
        "token:\n  - kept\n",
        "PASSWORD=\nNAME=\"kept\"\n",
        "password:\n\nnext: kept\n",
        "password:\n  The password to use.\n",
        "token:\n```js\nkept\n```\n",
    ] {
        assert_configuration(source);
    }
}

#[test]
fn deeply_nested_and_unbalanced_values_stay_bounded() {
    let started = std::time::Instant::now();
    for unit in [
        "token = Some(",
        "token = (}",
        "token = [\"a\", ",
        "token =\n",
        "password:\n ",
        "token = a(\"",
        "token = <>(",
    ] {
        let source = unit.repeat(60_000);
        redact_source_credentials(&source).unwrap();
        redact_credentials(&source).unwrap();
    }
    assert!(started.elapsed().as_secs() < 30);
}

#[test]
fn labelled_arguments_of_a_wrapping_call_are_masked() {
    for source in [
        "password = SecretStr(secret_value=\"@fixture@\")\n",
        "let token = Token(value: \"@fixture@\")\nlet name = \"kept\"\n",
        "let password = Secret(rawValue: \"@fixture@\", label: \"kept\")\n",
        "password = os.getenv(\"DB_PASSWORD\", default=\"@fixture@\")\n",
        "let token = Token(kind: \"kept\", name: \"kept\", value: \"@fixture@\")\n",
    ] {
        assert_source(source);
    }
}

#[test]
fn key_types_wrap_their_argument() {
    for source in [
        "let api_key = ApiKey::new(\"@fixture@\");\n",
        "private_key = PrivateKey.from(\"@fixture@\")\n",
    ] {
        assert_source(source);
    }
}

#[test]
fn wrapped_raw_strings_are_masked_to_their_own_closing_delimiter() {
    for source in [
        "let secret = Some(r#\"@fix\"ture@\"#); let a = \"kept\";\n",
        "let secret = Some(br##\"@fix\"#ture@\"##); let a = \"kept\";\n",
        "let token = Optional(#\"@fix\"ture@\"#)\nlet a = \"kept\"\n",
    ] {
        assert_source(source);
    }
}

#[test]
fn dictionary_values_are_masked_and_their_keys_kept() {
    for source in [
        "let secret = [\"name\": \"@one@\", \"region\": \"@two@\"]\nlet a = [\"name\": \"kept\"]\n",
        "let secret: [String: String] = [\n    \"name\": load(\"kept\"),\n    \"region\": \"@two@\",\n]\n",
        "const secret = [ready ? \"@one@\" : \"@two@\"];\n",
    ] {
        assert_source(source);
    }
}

#[test]
fn type_assertions_before_a_value_are_not_comparisons() {
    for source in [
        "const secret = <string>\"@fixture@\";\n",
        "const secret = <Array<string>>[\"@fixture@\"];\n",
        "const secret = kind < \"kept\";\n",
        "const token = <Field label=\"kept\">{a}</Field>;\n",
    ] {
        assert_source(source);
    }
}

#[test]
fn an_open_parenthesis_in_a_password_keeps_the_following_lines() {
    for source in [
        "PASSWORD=@ab(cd@\nNAME=visible\nURL=http://x\n1) first step\n",
        "PASSWORD=@ab(@\nNAME=visible\n1) first step\n",
        "password = @ab(cd@\nname = visible\n1) first step\n",
        "password = @ab(it@'s\nname = visible's)\n",
        "token = @wrap(\n    \"one\",\n    \"two\"\n)@;\nname = \"kept\"\n",
    ] {
        assert_configuration(source);
    }
}

#[test]
fn a_secret_below_nested_sensitive_names_is_masked() {
    for (source, expected) in [
        (
            "secret:\n  password:\n    fixture\nnext: kept\n",
            "secret:\n  password:\n    \"[REDACTED_SECRET]\"\nnext: kept\n",
        ),
        (
            "secret:\n  token:\n    password:\n      fixture\n",
            "secret:\n  token:\n    password:\n      \"[REDACTED_SECRET]\"\n",
        ),
    ] {
        let masked = redact_credentials(source).unwrap();
        assert_eq!(masked, expected);
        assert_eq!(redact_credentials(&masked).unwrap(), masked);
    }
}

#[test]
fn prefixed_strings_in_configuration_text_are_masked() {
    for (source, expected) in [
        (
            "var password = @\"fixture one\";\n",
            "var password = [REDACTED_SECRET];\n",
        ),
        (
            "var password = @\"fix\"\"ture\";\n",
            "var password = [REDACTED_SECRET];\n",
        ),
        (
            "var password = $\"fixture\" + name;\n",
            "var password = [REDACTED_SECRET] + name;\n",
        ),
        (
            "password = b\"fixture two\"\nname = \"kept\"\n",
            "password = [REDACTED_SECRET]\nname = \"kept\"\n",
        ),
        (
            "wchar_t password = L\"fixture\";\n",
            "wchar_t password = [REDACTED_SECRET];\n",
        ),
        (
            "- 'password: b'\n- 'kept'\n",
            "- 'password: \"[REDACTED_SECRET]\"'\n- 'kept'\n",
        ),
    ] {
        let masked = redact_credentials(source).unwrap();
        assert_eq!(masked, expected);
        assert_eq!(redact_credentials(&masked).unwrap(), masked);
    }
}
