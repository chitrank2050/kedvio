//! Decides from the words of a name whether its value is a credential.
//!
//! `DB_PASSWORD`, `clientSecret` and `x-api-key` hold one. `token_count`, `password_policy`
//! and `secret_name` describe one, so the words after the credential decide.

/// The smallest regular expression that every sensitive name contains, for finding candidates.
pub(super) const STEM: &str =
    "(?:pass|pwd|secret|token|(?:api|private|encryption|decryption|signing|master|role)[_-]?key)";

/// Names that are sensitive in any letter case, including ones that split into odd words.
const EXACT: &[&str] = &[
    "aws_secret_access_key",
    "aws_secret_key",
    "api_key",
    "apikey",
    "secret_key",
    "secret",
    "password",
    "passwd",
    "passphrase",
    "auth_token",
    "access_token",
    "token",
    "private_key",
];

/// Endings that name a credential when a word is written without a separator.
const JOINED: &[&str] = &[
    "password",
    "passwd",
    "passphrase",
    "apikey",
    "secretkey",
    "privatekey",
    "clientsecret",
    "accesstoken",
    "authtoken",
    "encryptionkey",
    "dbpass",
    "dbpwd",
    "smtppass",
];

/// Words before `key` that make it a credential, unlike a primary, sort or cache key.
const KEYS: &[&str] = &[
    "api",
    "decryption",
    "encryption",
    "master",
    "private",
    "signing",
];

/// Words before `pass` or `pwd` that make it a password. Compilers, renderers and tests have
/// passes too, and `PWD` is a directory, so an unknown word leaves the value visible.
const ACCOUNTS: &[&str] = &[
    "account", "admin", "amqp", "auth", "database", "db", "email", "ftp", "imap", "keystore",
    "ldap", "login", "mail", "mongo", "mqtt", "mysql", "pg", "postgres", "rabbitmq", "redis",
    "root", "sftp", "smtp", "sql", "ssh", "sudo", "user", "wifi",
];

/// Words after the credential which show that the value only describes it.
const DESCRIBES: &[&str] = &[
    "age",
    "alg",
    "algorithm",
    "arn",
    "at",
    "audience",
    "budget",
    "button",
    "callback",
    "class",
    "column",
    "command",
    "cookie",
    "cost",
    "count",
    "counter",
    "counts",
    "created",
    "delimiter",
    "description",
    "dir",
    "directory",
    "disabled",
    "duration",
    "enabled",
    "encoding",
    "end",
    "endpoint",
    "env",
    "error",
    "errors",
    "expiration",
    "expired",
    "expires",
    "expiry",
    "field",
    "file",
    "format",
    "func",
    "function",
    "generator",
    "header",
    "help",
    "hint",
    "id",
    "identifier",
    "ids",
    "index",
    "info",
    "input",
    "invalid",
    "issuer",
    "kind",
    "label",
    "len",
    "length",
    "lifetime",
    "limit",
    "limits",
    "list",
    "manager",
    "map",
    "max",
    "message",
    "min",
    "missing",
    "mode",
    "name",
    "names",
    "offset",
    "option",
    "options",
    "param",
    "parameter",
    "path",
    "pattern",
    "placeholder",
    "policy",
    "pos",
    "position",
    "prefix",
    "price",
    "prompt",
    "provider",
    "rate",
    "ratio",
    "ref",
    "regex",
    "required",
    "rotation",
    "rules",
    "scope",
    "scopes",
    "separator",
    "seq",
    "set",
    "size",
    "source",
    "span",
    "stack",
    "start",
    "state",
    "status",
    "store",
    "strategy",
    "stream",
    "strength",
    "suffix",
    "supplier",
    "table",
    "text",
    "timeout",
    "title",
    "tree",
    "ttl",
    "type",
    "types",
    "uri",
    "url",
    "usage",
    "used",
    "user",
    "username",
    "valid",
    "validation",
    "validator",
    "var",
    "variable",
    "version",
];

/// First words that make the name a question, a limit or a message about the credential.
const ASKS: &[&str] = &[
    "allow", "disable", "enable", "forgot", "has", "have", "hide", "include", "includes",
    "invalid", "is", "max", "min", "missing", "num", "require", "requires", "should", "show",
    "total", "use", "uses", "with",
];

/// Words before `token` that make it a marker in text or a page position.
const MARKERS: &[&str] = &[
    "bos",
    "cancel",
    "cls",
    "continuation",
    "eos",
    "is",
    "mask",
    "next",
    "pad",
    "page",
    "per",
    "prev",
    "previous",
    "sep",
    "unk",
];

/// Whether `name` is one of the plain credential names, without a prefix or suffix.
pub(super) fn is_credential_name(name: &str) -> bool {
    EXACT.iter().any(|exact| name.eq_ignore_ascii_case(exact))
}

/// Whether the value of `name` is a credential.
pub(super) fn sensitive_key(name: &str) -> bool {
    if is_credential_name(name) {
        return true;
    }
    // A sentence that mentions a password is not a name.
    let named = |ch: char| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.');
    // `id-token` is a workflow permission; the credential itself is written `id_token`.
    if !name.chars().all(named) || name.eq_ignore_ascii_case("id-token") {
        return false;
    }
    let name = name.rsplit('.').next().unwrap_or(name);
    let words: Vec<String> = words(name)
        .map(|word| {
            word.trim_end_matches(|ch: char| ch.is_ascii_digit())
                .to_owned()
        })
        .collect();
    if words
        .first()
        .is_some_and(|word| ASKS.contains(&word.as_str()))
    {
        return false;
    }
    let Some(last) = (0..words.len())
        .rev()
        .find(|&index| ends_credential(&words[..=index]))
    else {
        return false;
    };
    !words[last + 1..]
        .iter()
        .any(|word| DESCRIBES.contains(&word.as_str()))
}

/// Whether the last of `words` completes the name of a credential.
fn ends_credential(words: &[String]) -> bool {
    let Some((word, before)) = words.split_last() else {
        return false;
    };
    let previous = before.last().map_or("", String::as_str);
    match word.as_str() {
        "secret" => true,
        "token" => !MARKERS.contains(&previous),
        "key" => KEYS.contains(&previous) || before.ends_with(&["service".into(), "role".into()]),
        "phrase" => previous == "pass",
        "pass" | "pwd" => ACCOUNTS.contains(&previous),
        word => JOINED.iter().any(|joined| word.ends_with(joined)),
    }
}

/// Splits a name into lowercase words at separators and camel case boundaries.
/// The last capital of a run starts a word, so `APIKey` is `api` and `key`.
pub(super) fn words(path: &str) -> impl Iterator<Item = String> + '_ {
    path.split(|ch: char| !ch.is_ascii_alphanumeric())
        .flat_map(|segment| {
            let bytes = segment.as_bytes();
            let mut words: Vec<String> = Vec::new();
            for (index, byte) in bytes.iter().enumerate() {
                let boundary = index == 0
                    || byte.is_ascii_uppercase()
                        && (!bytes[index - 1].is_ascii_uppercase()
                            || bytes.get(index + 1).is_some_and(u8::is_ascii_lowercase));
                if boundary {
                    words.push(String::new());
                }
                if let Some(word) = words.last_mut() {
                    word.push(char::from(byte.to_ascii_lowercase()));
                }
            }
            words
        })
}
