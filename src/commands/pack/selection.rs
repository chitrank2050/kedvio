//! Explicit file selection narrows existing safe workspace traversal.
use crate::core::error::KedvioError;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use std::{
    collections::BTreeSet,
    io::Read,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

/// Optional restrictions applied after workspace ignore rules and before file reads.
#[derive(Debug, Clone, Default)]
pub struct PackSelection {
    /// Gitignore-style inclusion patterns; empty means all otherwise eligible files.
    pub include: Vec<String>,
    /// Gitignore-style exclusion patterns; exclusions win over inclusions.
    pub exclude: Vec<String>,
    /// Compare tracked worktree files with this local commit; untracked files are omitted.
    pub changed_since: Option<String>,
}
pub(super) struct Selection {
    include: Gitignore,
    exclude: Gitignore,
    changed: Option<BTreeSet<String>>,
}
impl Selection {
    pub(super) fn build(root: &Path, options: &PackSelection) -> Result<Self, KedvioError> {
        fn patterns(root: &Path, patterns: &[String]) -> Result<Gitignore, KedvioError> {
            if patterns.len() > 128 {
                return Err(invalid("At most 128 selection patterns are supported"));
            }
            let mut builder = GitignoreBuilder::new(root);
            for pattern in patterns {
                if pattern.is_empty()
                    || pattern.len() > 4096
                    || pattern.starts_with(['!', '#'])
                    || pattern.contains(['\n', '\r', '\0'])
                {
                    return Err(invalid(
                        "Selection patterns must be nonempty positive gitignore-style globs",
                    ));
                }
                builder
                    .add_line(None, pattern)
                    .map_err(|_| invalid("Invalid selection glob"))?;
            }
            builder
                .build()
                .map_err(|_| invalid("Invalid selection glob"))
        }
        let changed = options
            .changed_since
            .as_deref()
            .map(|reference| changed_files(root, reference))
            .transpose()?;
        Ok(Self {
            include: patterns(root, &options.include)?,
            exclude: patterns(root, &options.exclude)?,
            changed,
        })
    }
    pub(super) fn omission_reason(&self, relative: &Path) -> Option<&'static str> {
        if self
            .exclude
            .matched_path_or_any_parents(relative, false)
            .is_ignore()
        {
            Some("excluded")
        } else if !self.include.is_empty()
            && !self
                .include
                .matched_path_or_any_parents(relative, false)
                .is_ignore()
        {
            Some("not_included")
        } else if self
            .changed
            .as_ref()
            .is_some_and(|files| !relative.to_str().is_some_and(|path| files.contains(path)))
        {
            Some("not_changed")
        } else {
            None
        }
    }
}
fn invalid(message: &str) -> KedvioError {
    KedvioError::InvalidConfig(message.into())
}
/// Settings that switch off every filter and hook the repository's own configuration names.
///
/// `git diff` hashes an edited file through its clean filter, which is a command. It also
/// refreshes the index, which runs hooks: `core.hooksPath` covers hook files, but not the hooks
/// that configuration defines. The settings travel as environment variables because a name may
/// contain `=`, which `-c` can't express.
fn without_repository_commands(root: &Path) -> Result<Vec<(String, String)>, KedvioError> {
    let names = git(root, &["config", "--name-only", "-z", "--list"], &[])?;
    let names = std::str::from_utf8(&names).map_err(|_| invalid("Git settings are not UTF-8"))?;
    let named = |section: &str| -> BTreeSet<&str> {
        names
            .split('\0')
            .filter_map(|name| Some(name.strip_prefix(section)?.rsplit_once('.')?.0))
            .collect()
    };
    let filters = named("filter.").into_iter().flat_map(|driver| {
        [("clean", ""), ("process", ""), ("required", "false")]
            .map(|(key, value)| (format!("filter.{driver}.{key}"), value))
    });
    let hooks = named("hook.")
        .into_iter()
        .map(|hook| (format!("hook.{hook}.enabled"), "false"));
    let mut environment = Vec::new();
    let mut count = 0;
    for (key, value) in filters.chain(hooks) {
        environment.push((format!("GIT_CONFIG_KEY_{count}"), key));
        environment.push((format!("GIT_CONFIG_VALUE_{count}"), value.to_owned()));
        count += 1;
    }
    environment.push(("GIT_CONFIG_COUNT".to_owned(), count.to_string()));
    Ok(environment)
}
fn git(
    root: &Path,
    args: &[&str],
    environment: &[(String, String)],
) -> Result<Vec<u8>, KedvioError> {
    let mut child = Command::new("git")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(root)
        .args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin:/opt/homebrew/bin")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_TERMINAL_PROMPT", "0")
        .envs(environment.iter().map(|(key, value)| (key, value)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(invalid("Git output unavailable"));
    };
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout
            .take(1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(5)),
            Ok(None) => break Err(invalid("Local Git selection timed out")),
            Err(error) => break Err(error.into()),
        }
    };
    if status.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let bytes = reader
        .join()
        .map_err(|_| invalid("Git output unavailable"))??;
    if !status?.success() || bytes.len() > 1024 * 1024 {
        return Err(invalid(
            "Local Git selection failed or exceeded its output limit",
        ));
    }
    Ok(bytes)
}
fn changed_files(root: &Path, reference: &str) -> Result<BTreeSet<String>, KedvioError> {
    if reference.is_empty()
        || reference.len() > 256
        || reference.starts_with('-')
        || reference.contains(['\0', '\n', '\r'])
    {
        return Err(invalid("Expected a local commit reference"));
    }
    let top = git(root, &["rev-parse", "--show-toplevel"], &[])?;
    let top = std::str::from_utf8(&top)
        .map_err(|_| invalid("Git workspace path is not UTF-8"))?
        .trim_end_matches('\n');
    if Path::new(top).canonicalize()? != root {
        return Err(invalid("--changed-since requires the Git workspace root"));
    }
    let commit = git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{reference}^{{commit}}"),
        ],
        &[],
    )?;
    let commit = std::str::from_utf8(&commit)
        .map_err(|_| invalid("Invalid local commit"))?
        .trim();
    if !matches!(commit.len(), 40 | 64) || !commit.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(invalid("Invalid local commit"));
    }
    let output = git(
        root,
        &[
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            // A dirty check would run Git inside the submodule, under its own configuration.
            "--ignore-submodules=dirty",
            "--name-only",
            "-z",
            "--diff-filter=ACMRT",
            commit,
            "--",
            ".",
        ],
        &without_repository_commands(root)?,
    )?;
    output
        .split(|byte| *byte == 0)
        .filter(|p| !p.is_empty())
        .map(|bytes| {
            let path = std::str::from_utf8(bytes)
                .map_err(|_| invalid("Changed file path is not UTF-8"))?;
            Ok(path.to_owned())
        })
        .collect()
}
