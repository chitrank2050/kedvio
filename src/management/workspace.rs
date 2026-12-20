//! Explicit bounded context tasks and authenticated generated-guideline reviews.

use super::{
    error::Error,
    plan::{Effect, Fingerprint},
    storage::Store,
};
use crate::{
    commands::{learn, outline, pack},
    core::paths::KedvioPaths,
};
use rustix::fs::{self, Mode, OFlags};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Write},
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
};

const CONTENT_LIMIT: usize = 1024 * 1024;

/// Bounded text intended for an explicit workspace task, never aggregate telemetry.
#[derive(Serialize)]
pub(super) struct WorkspaceResult {
    schema: u32,
    kind: &'static str,
    content: String,
    estimated_tokens: Option<usize>,
    warnings: Vec<String>,
}
fn result(kind: &'static str, content: String, warning: &str) -> Result<WorkspaceResult, Error> {
    let content = pack::redact_source_credentials(&content).map_err(|_| Error::Storage)?;
    if content.len() > CONTENT_LIMIT {
        return Err(Error::ResultTooLarge);
    }
    Ok(WorkspaceResult {
        schema: 1,
        kind,
        estimated_tokens: Some(pack::estimate_tokens(&content)),
        content,
        warnings: vec![warning.into()],
    })
}
fn workspace(path: &Path) -> Result<(File, PathBuf), Error> {
    if !path.is_absolute() {
        return Err(Error::InvalidPlan);
    }
    let directory = super::private::directory(path, false)?;
    let canonical = path.canonicalize().map_err(|_| Error::UnsafePath)?;
    let named = std::fs::metadata(&canonical).map_err(|_| Error::UnsafePath)?;
    let actual = directory.metadata().map_err(|_| Error::Storage)?;
    if named.dev() != actual.dev() || named.ino() != actual.ino() {
        return Err(Error::StalePlan);
    }
    Ok((directory, canonical))
}
fn read(directory: &File, name: &str, limit: usize) -> Result<Option<Vec<u8>>, Error> {
    super::private::safe_name(name)?;
    let file = match fs::openat(
        directory,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    ) {
        Ok(fd) => File::from(fd),
        Err(rustix::io::Errno::NOENT) => return Ok(None),
        Err(_) => return Err(Error::UnsafePath),
    };
    let metadata = file.metadata().map_err(|_| Error::Storage)?;
    if !metadata.is_file() || metadata.nlink() != 1 {
        return Err(Error::UnsafePath);
    }
    if metadata.len() > limit as u64 {
        return Err(Error::ResultTooLarge);
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Storage)?;
    if bytes.len() > limit {
        return Err(Error::ResultTooLarge);
    }
    Ok(Some(bytes))
}
pub(super) fn outline(path: &Path) -> Result<WorkspaceResult, Error> {
    if !path.is_absolute() {
        return Err(Error::InvalidPlan);
    }
    let parent = path.parent().ok_or(Error::UnsafePath)?;
    let directory = super::private::directory(parent, false)?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(Error::UnsafePath)?;
    let bytes = read(&directory, name, CONTENT_LIMIT)?.ok_or(Error::InvalidPlan)?;
    let source = std::str::from_utf8(&bytes).map_err(|_| Error::InvalidPlan)?;
    let source = pack::redact_source_credentials(source).map_err(|_| Error::Storage)?;
    result(
        "outline",
        outline::extract_outline(name, &source).render_text(),
        "Approximate lexical-structural outline; this is not an AST or compiler-resolved analysis.",
    )
}
pub(super) fn map(path: &Path, max_tokens: usize) -> Result<WorkspaceResult, Error> {
    if max_tokens == 0 || max_tokens > 262144 {
        return Err(Error::InvalidPlan);
    }
    let (_, canonical) = workspace(path)?;
    let mut files = pack::traversal::collect_sources_bounded(
        &canonical,
        CONTENT_LIMIT as u64,
        8 * CONTENT_LIMIT,
        4096,
    )
    .map_err(|_| Error::ResultTooLarge)?;
    for file in &mut files {
        file.content =
            pack::redact_source_credentials(&file.content).map_err(|_| Error::Storage)?;
        file.rel_path = pack::redact_credentials(&file.rel_path).map_err(|_| Error::Storage)?;
    }
    let content = crate::commands::map::digest_from_files(files, max_tokens, false)
        .map_err(|_| Error::InvalidPlan)?;
    result(
        "map",
        content,
        "Approximate lexical import graph; PageRank ranks files, not symbol calls. Ambiguous imports remain unlinked.",
    )
}

fn identity(directory: &File, name: &str) -> Result<Option<(u64, u64, u32)>, Error> {
    let file = match fs::openat(
        directory,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    ) {
        Ok(fd) => File::from(fd),
        Err(rustix::io::Errno::NOENT) => return Ok(None),
        Err(_) => return Err(Error::UnsafePath),
    };
    let metadata = file.metadata().map_err(|_| Error::Storage)?;
    if !metadata.is_file()
        || metadata.nlink() != 1
        || metadata.uid() != rustix::process::getuid().as_raw()
    {
        return Err(Error::UnsafePath);
    }
    Ok(Some((metadata.dev(), metadata.ino(), metadata.mode())))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LearnedSnapshot {
    schema: u32,
    home: PathBuf,
    root: PathBuf,
    workspace: PathBuf,
    workspace_identity: (u64, u64),
    target: PathBuf,
    target_sha256: Option<String>,
    target_identity: Option<(u64, u64, u32)>,
    expires: u64,
    rules: Vec<learn::LearnedRule>,
}
fn target(workspace: &Path, path: &Path) -> Result<(File, String), Error> {
    if !path.is_absolute() || path.extension().is_none_or(|extension| extension != "md") {
        return Err(Error::UnsafePath);
    }
    let parent = path.parent().ok_or(Error::UnsafePath)?;
    let canonical_parent = parent.canonicalize().map_err(|_| Error::UnsafePath)?;
    if !canonical_parent.starts_with(workspace)
        || canonical_parent
            .strip_prefix(workspace)
            .map_err(|_| Error::UnsafePath)?
            .components()
            .any(|part| !matches!(part, Component::Normal(_)) || part.as_os_str() == ".git")
    {
        return Err(Error::UnsafePath);
    }
    let directory = super::private::directory(parent, false)?;
    let named = std::fs::metadata(&canonical_parent).map_err(|_| Error::UnsafePath)?;
    let actual = directory.metadata().map_err(|_| Error::Storage)?;
    if named.dev() != actual.dev() || named.ino() != actual.ino() {
        return Err(Error::StalePlan);
    }
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or(Error::UnsafePath)?
        .to_owned();
    super::private::safe_name(&name)?;
    Ok((directory, name))
}
fn hash(bytes: Option<&[u8]>) -> Option<String> {
    bytes.map(|bytes| hex::encode(Sha256::digest(bytes)))
}

pub(super) fn learn_preview(
    paths: &KedvioPaths,
    home: &Path,
    selected: &Path,
    target_path: &Path,
    commit_count: usize,
) -> Result<Value, Error> {
    if !(1..=200).contains(&commit_count) {
        return Err(Error::InvalidPlan);
    }
    let (directory, canonical) = workspace(selected)?;
    let (parent, name) = target(&canonical, target_path)?;
    let existing = read(&parent, &name, CONTENT_LIMIT)?;
    let existing_text = std::str::from_utf8(existing.as_deref().unwrap_or_default())
        .map_err(|_| Error::InvalidPlan)?;
    let (subjects, mut warnings) = git_subjects(&canonical, commit_count);
    let messages: Vec<_> = subjects.iter().map(String::as_str).collect();
    let commands = learn::ProjectCommands::detect(&canonical);
    let mut rules = learn::analyze_commit_messages(&messages, &commands);
    let mut aggregate = subjects.iter().map(String::len).sum::<usize>();
    for id in super::artifact_actions::recent_ids(paths, 20)? {
        let value = match super::artifact_actions::artifact(paths, &id) {
            Ok(value) => value,
            Err(_) => {
                warnings.push("An artifact was unavailable or exceeded the preview limit; it was not analyzed".into());
                continue;
            }
        };
        let content = value["content"].as_str().ok_or(Error::Storage)?;
        aggregate = aggregate
            .checked_add(content.len())
            .ok_or(Error::ResultTooLarge)?;
        if aggregate > 8 * CONTENT_LIMIT {
            warnings.push("The eight MiB analysis input limit was reached; remaining artifacts were not analyzed".into());
            break;
        }
        rules.extend(learn::analyze_log_content(content, &commands));
    }
    let rules = learn::filter_new_rules(rules, existing_text, &commands);
    let metadata = directory.metadata().map_err(|_| Error::Storage)?;
    let store = Store::open(paths)?;
    let id = super::storage::random_id()?;
    let snapshot = LearnedSnapshot {
        schema: 1,
        home: home.canonicalize().map_err(|_| Error::UnsafePath)?,
        root: paths.root.canonicalize().map_err(|_| Error::UnsafePath)?,
        workspace: canonical,
        workspace_identity: (metadata.dev(), metadata.ino()),
        target: target_path.to_owned(),
        target_sha256: hash(existing.as_deref()),
        target_identity: identity(&parent, &name)?,
        expires: super::plan::now()? + 900,
        rules,
    };
    store.write("learning", &id, &snapshot)?;
    Ok(json!({"schema": 1, "snapshot_id": id, "rules": snapshot.rules, "warnings": warnings}))
}
fn load(
    paths: &KedvioPaths,
    home: &Path,
    id: &str,
    selected: &[String],
) -> Result<LearnedSnapshot, Error> {
    let snapshot: LearnedSnapshot = Store::read_only(paths)?
        .read("learning", id)?
        .ok_or(Error::InvalidPlan)?;
    if snapshot.schema != 1
        || snapshot.home != home.canonicalize().map_err(|_| Error::UnsafePath)?
        || snapshot.root != paths.root.canonicalize().map_err(|_| Error::UnsafePath)?
    {
        return Err(Error::StalePlan);
    }
    if super::plan::now()? > snapshot.expires {
        return Err(Error::ExpiredPlan);
    }
    if selected.is_empty()
        || selected.len() > 32
        || selected
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != selected.len()
        || selected
            .iter()
            .any(|id| !snapshot.rules.iter().any(|rule| rule.id == *id))
    {
        return Err(Error::InvalidPlan);
    }
    let (directory, canonical) = workspace(&snapshot.workspace)?;
    let metadata = directory.metadata().map_err(|_| Error::Storage)?;
    if canonical != snapshot.workspace
        || (metadata.dev(), metadata.ino()) != snapshot.workspace_identity
    {
        return Err(Error::StalePlan);
    }
    let (directory, name) = target(&canonical, &snapshot.target)?;
    if hash(read(&directory, &name, CONTENT_LIMIT)?.as_deref()) != snapshot.target_sha256
        || identity(&directory, &name)? != snapshot.target_identity
    {
        return Err(Error::StalePlan);
    }
    Ok(snapshot)
}
pub(super) fn preflight(
    paths: &KedvioPaths,
    home: &Path,
    id: &str,
    selected: &[String],
) -> Result<Vec<Fingerprint>, Error> {
    let snapshot = load(paths, home, id, selected)?;
    Ok(vec![Fingerprint {
        root: false,
        path: snapshot.target,
        sha256: snapshot.target_sha256,
    }])
}
pub(super) fn effects(
    paths: &KedvioPaths,
    home: &Path,
    id: &str,
    selected: &[String],
    operation: &str,
) -> Result<Vec<Effect>, Error> {
    let snapshot = load(paths, home, id, selected)?;
    Ok(vec![Effect { path: snapshot.target, change: format!("Apply only generated guideline IDs {} inside the Kedvio-managed block; preserve surrounding user instructions", selected.join(", ")), network: false }, Effect { path: paths.root.join("management/backups").join(format!("{operation}.md")), change: "Retain a private copy of the existing instruction file before replacing its managed block".into(), network: false }])
}
pub(super) fn apply(
    paths: &KedvioPaths,
    home: &Path,
    id: &str,
    selected: &[String],
    operation: &str,
) -> Result<(), Error> {
    let snapshot = load(paths, home, id, selected)?;
    let (directory, name) = target(&snapshot.workspace, &snapshot.target)?;
    let original = read(&directory, &name, CONTENT_LIMIT)?;
    if hash(original.as_deref()) != snapshot.target_sha256 {
        return Err(Error::StalePlan);
    }
    let original_text = std::str::from_utf8(original.as_deref().unwrap_or_default())
        .map_err(|_| Error::InvalidPlan)?;
    let rules: Vec<_> = snapshot
        .rules
        .into_iter()
        .filter(|rule| selected.contains(&rule.id))
        .collect();
    let managed = crate::clients::instructions::read_managed_instructions(original_text);
    let body = learn::format_rules_block(managed.as_deref(), &rules);
    let updated =
        crate::clients::instructions::insert_or_update_managed_instructions(original_text, &body);
    if updated.len() > CONTENT_LIMIT {
        return Err(Error::ResultTooLarge);
    }
    Store::open(paths)?.bytes(
        "backups",
        &format!("{operation}.md"),
        original.as_deref().unwrap_or_default(),
    )?;
    replace(
        &directory,
        &name,
        updated.as_bytes(),
        snapshot.target_sha256.as_deref(),
        snapshot.target_identity,
        operation,
    )
}
fn replace(
    directory: &File,
    name: &str,
    updated: &[u8],
    expected: Option<&str>,
    expected_identity: Option<(u64, u64, u32)>,
    id: &str,
) -> Result<(), Error> {
    replace_checked(
        directory,
        name,
        updated,
        expected,
        expected_identity,
        id,
        || {},
    )
}
fn replace_checked(
    directory: &File,
    name: &str,
    updated: &[u8],
    expected: Option<&str>,
    expected_identity: Option<(u64, u64, u32)>,
    id: &str,
    before_exchange: impl FnOnce(),
) -> Result<(), Error> {
    let temporary = format!(".kedvio-learn-{id}");
    let mut file = File::from(
        fs::openat(
            directory,
            temporary.as_str(),
            OFlags::RDWR | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o600),
        )
        .map_err(|_| Error::Storage)?,
    );
    let outcome = (|| {
        if let Some((_, _, mode)) = expected_identity {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(std::fs::Permissions::from_mode(mode & 0o777))
                .map_err(|_| Error::Storage)?;
        }
        file.write_all(updated).map_err(|_| Error::Storage)?;
        file.sync_all().map_err(|_| Error::Storage)?;
        if hash(read(directory, name, CONTENT_LIMIT)?.as_deref()).as_deref() != expected
            || identity(directory, name)? != expected_identity
        {
            return Err(Error::StalePlan);
        }
        before_exchange();
        if expected.is_none() {
            fs::renameat_with(
                directory,
                temporary.as_str(),
                directory,
                name,
                fs::RenameFlags::NOREPLACE,
            )
            .map_err(|_| Error::StalePlan)?;
        } else {
            fs::renameat_with(
                directory,
                temporary.as_str(),
                directory,
                name,
                fs::RenameFlags::EXCHANGE,
            )
            .map_err(|_| Error::StalePlan)?;
            if read(directory, &temporary, CONTENT_LIMIT)
                .ok()
                .and_then(|bytes| hash(bytes.as_deref()))
                .as_deref()
                != expected
                || identity(directory, &temporary).ok().flatten() != expected_identity
            {
                // Never overwrite another writer's subsequent replacement during recovery.
                let own = file.metadata().map_err(|_| Error::Recovery)?;
                let own_identity = Some((own.dev(), own.ino(), own.mode()));
                if hash(read(directory, name, CONTENT_LIMIT)?.as_deref()) == hash(Some(updated))
                    && identity(directory, name).ok().flatten() == own_identity
                {
                    fs::renameat_with(
                        directory,
                        temporary.as_str(),
                        directory,
                        name,
                        fs::RenameFlags::EXCHANGE,
                    )
                    .map_err(|_| Error::Recovery)?;
                    if read(directory, &temporary, CONTENT_LIMIT)
                        .ok()
                        .and_then(|bytes| hash(bytes.as_deref()))
                        != hash(Some(updated))
                        || identity(directory, &temporary).ok().flatten() != own_identity
                    {
                        return Err(Error::Recovery);
                    }
                } else {
                    return Err(Error::Recovery);
                }
                return Err(Error::StalePlan);
            }
        }
        directory.sync_all().map_err(|_| Error::Storage)?;
        Ok(())
    })();
    // In an uncertain recovery, keep both staged versions for inspection.
    if !matches!(outcome, Err(Error::Recovery)) {
        let _ = fs::unlinkat(directory, temporary.as_str(), fs::AtFlags::empty());
    }
    outcome
}
fn git_subjects(path: &Path, count: usize) -> (Vec<String>, Vec<String>) {
    use std::{
        process::{Command, Stdio},
        sync::mpsc,
        time::{Duration, Instant},
    };
    let mut child = match Command::new("git")
        .args([
            "--no-pager",
            "-c",
            "log.showSignature=false",
            "-c",
            "core.fsmonitor=false",
            "log",
            "-n",
            &count.to_string(),
            "--format=%s",
        ])
        .current_dir(path)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => {
            return (
                Vec::new(),
                vec!["Git history was unavailable; no commit subjects were analyzed".into()],
            );
        }
    };
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return (Vec::new(), vec!["Git output was unavailable".into()]);
    };
    let (send, receive) = mpsc::sync_channel(1);
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let result = stdout
            .take(CONTENT_LIMIT as u64 + 1)
            .read_to_end(&mut bytes);
        let _ = send.send((result.is_ok(), bytes));
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut output = None;
    let valid = loop {
        if output.is_none() {
            output = receive.try_recv().ok();
        }
        match child.try_wait() {
            Ok(Some(status)) if output.is_some() => break status.success(),
            Ok(_)
                if Instant::now() < deadline
                    && output
                        .as_ref()
                        .is_none_or(|(_, bytes)| bytes.len() <= CONTENT_LIMIT) =>
            {
                std::thread::sleep(Duration::from_millis(5))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
        }
    };
    // git log has no selected hooks/pager/signature child; the pipe is bounded and reaped.
    if output.is_some() || reader.is_finished() {
        let _ = reader.join();
    }
    match output {
        Some((true, bytes)) if valid && bytes.len() <= CONTENT_LIMIT => (
            String::from_utf8_lossy(&bytes)
                .lines()
                .take(count)
                .map(str::to_owned)
                .collect(),
            Vec::new(),
        ),
        _ => (
            Vec::new(),
            vec![
                "Git history was unavailable, oversized or timed out; no subjects were analyzed"
                    .into(),
            ],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn concurrent_replacement_at_exchange_is_restored() -> Result<(), Box<dyn std::error::Error>> {
        let temporary = tempfile::tempdir()?;
        let path = temporary.path().join("AGENTS.md");
        std::fs::write(&path, b"original")?;
        let directory = super::super::private::directory(temporary.path(), false)?;
        let expected = hash(Some(b"original"));
        let expected_identity = identity(&directory, "AGENTS.md")?;
        let outcome = replace_checked(
            &directory,
            "AGENTS.md",
            b"generated",
            expected.as_deref(),
            expected_identity,
            "00000000000000000000000000000001",
            || {
                let replacement = temporary.path().join("concurrent");
                assert!(std::fs::write(&replacement, b"user's concurrent replacement").is_ok());
                assert!(std::fs::rename(replacement, &path).is_ok());
            },
        );
        assert!(matches!(outcome, Err(Error::StalePlan)));
        assert_eq!(std::fs::read(path)?, b"user's concurrent replacement");
        assert_eq!(std::fs::read_dir(temporary.path())?.count(), 1);
        Ok(())
    }
}
