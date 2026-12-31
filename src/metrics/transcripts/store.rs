//! Owned private state anchored to directory descriptors and atomically replaced.
use super::{Error, MAX_STATE, Snapshot};
use crate::core::paths::KedvioPaths;
use fs2::FileExt;
use hmac::{Hmac, KeyInit, Mac};
use rustix::fs::{self, AtFlags, Mode, OFlags};
use sha2::Sha256;
use std::{
    fs::File,
    io::{Read, Write},
    os::unix::fs::MetadataExt,
    path::Path,
};

pub(super) fn digest(key: &str, domain: &[u8], data: &[u8]) -> Result<String, Error> {
    let mut keyed = Keyed::new(key, domain)?;
    keyed.update(data);
    Ok(keyed.finish())
}
/// Incremental form of [`digest`], for sources read in pieces.
#[derive(Clone)]
pub(super) struct Keyed(Hmac<Sha256>);
impl Keyed {
    pub(super) fn new(key: &str, domain: &[u8]) -> Result<Self, Error> {
        let key = hex::decode(key).map_err(|_| Error::State)?;
        if key.len() != 32 {
            return Err(Error::State);
        }
        let mut mac = Hmac::<Sha256>::new_from_slice(&key).map_err(|_| Error::State)?;
        mac.update(domain);
        mac.update(&[0]);
        Ok(Self(mac))
    }
    pub(super) fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }
    pub(super) fn finish(self) -> String {
        hex::encode(self.0.finalize().into_bytes())
    }
}
/// Descriptor-relative traversal rejects user-controlled symlink components.
/// Root-owned macOS /var, /tmp and /etc aliases are resolved before traversal.
pub(super) fn directory(path: &Path, create: bool) -> Result<File, Error> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|_| Error::State)?
            .join(path)
    };
    let mut dir = File::from(
        fs::open(
            "/",
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|_| Error::State)?,
    );
    for (index, component) in absolute.components().enumerate() {
        let name = match component {
            std::path::Component::RootDir | std::path::Component::CurDir => continue,
            std::path::Component::Normal(name) => name,
            _ => return Err(Error::State),
        };
        if index == 1 && ["var", "tmp", "etc"].iter().any(|alias| name == *alias) {
            let alias = Path::new("/").join(name);
            let m = std::fs::symlink_metadata(&alias).map_err(|_| Error::State)?;
            if m.file_type().is_symlink() && m.uid() == 0 {
                let resolved = alias.canonicalize().map_err(|_| Error::State)?;
                dir = directory(&resolved, false)?;
                continue;
            }
        }
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let fd = match fs::openat(&dir, name, flags, Mode::empty()) {
            Ok(fd) => fd,
            Err(rustix::io::Errno::NOENT) if create => {
                match fs::mkdirat(&dir, name, Mode::from_raw_mode(0o700)) {
                    Ok(()) => (),
                    Err(rustix::io::Errno::EXIST) => (),
                    Err(_) => return Err(Error::State),
                }
                fs::openat(&dir, name, flags, Mode::empty()).map_err(|_| Error::State)?
            }
            Err(_) => return Err(Error::State),
        };
        dir = File::from(fd);
    }
    Ok(dir)
}
fn private(file: &File, dir: bool) -> Result<(), Error> {
    let m = file.metadata().map_err(|_| Error::State)?;
    if m.uid() != rustix::process::getuid().as_raw()
        || m.mode() & 0o077 != 0
        || if dir {
            !m.is_dir()
        } else {
            !m.is_file() || m.nlink() != 1
        }
    {
        return Err(Error::State);
    }
    Ok(())
}
fn open_file(dir: &File, name: &str, flags: OFlags) -> Result<File, Error> {
    let file = File::from(
        fs::openat(
            dir,
            name,
            flags | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o600),
        )
        .map_err(|_| Error::State)?,
    );
    private(&file, false)?;
    Ok(file)
}
pub(super) struct Store {
    dir: File,
    lock: File,
    client: super::Client,
}
impl Store {
    #[cfg(test)]
    pub(super) fn open(paths: &KedvioPaths) -> Result<Self, Error> {
        Self::open_for(paths, super::Client::Codex)
    }
    pub(super) fn open_for(paths: &KedvioPaths, client: super::Client) -> Result<Self, Error> {
        let root = directory(&paths.root, true)?;
        let m = root.metadata().map_err(|_| Error::State)?;
        if m.uid() != rustix::process::getuid().as_raw() || m.mode() & 0o022 != 0 {
            return Err(Error::State);
        }
        match fs::mkdirat(&root, client.directory(), Mode::from_raw_mode(0o700)) {
            Ok(()) => (),
            Err(rustix::io::Errno::EXIST) => (),
            Err(_) => return Err(Error::State),
        }
        let dir = File::from(
            fs::openat(
                &root,
                client.directory(),
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(|_| Error::State)?,
        );
        private(&dir, true)?;
        let lock = open_file(&dir, "writer.lock", OFlags::CREATE | OFlags::RDWR)?;
        lock.try_lock_exclusive().map_err(|e| {
            if e.kind() == std::io::ErrorKind::WouldBlock {
                Error::Busy
            } else {
                Error::State
            }
        })?;
        Ok(Self { dir, lock, client })
    }
    pub(super) fn matches_hash(&self, expected: Option<&str>) -> Result<bool, Error> {
        use sha2::Digest;
        match fs::statat(&self.dir, "snapshot.json", AtFlags::SYMLINK_NOFOLLOW) {
            Err(rustix::io::Errno::NOENT) => return Ok(expected.is_none()),
            Err(_) => return Err(Error::State),
            Ok(_) => (),
        }
        let file = open_file(&self.dir, "snapshot.json", OFlags::RDONLY)?;
        let mut bytes = Vec::new();
        file.take(MAX_STATE as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Error::State)?;
        if bytes.len() > MAX_STATE {
            return Err(Error::State);
        }
        Ok(expected == Some(hex::encode(Sha256::digest(&bytes)).as_str()))
    }
    pub(super) fn load(&self) -> Result<Option<Snapshot>, Error> {
        match fs::statat(&self.dir, "snapshot.json", AtFlags::SYMLINK_NOFOLLOW) {
            Err(rustix::io::Errno::NOENT) => return Ok(None),
            Err(_) => return Err(Error::State),
            Ok(_) => (),
        }
        let f = open_file(&self.dir, "snapshot.json", OFlags::RDONLY)?;
        if f.metadata().map_err(|_| Error::State)?.len() > MAX_STATE as u64 {
            return Err(Error::State);
        }
        let mut bytes = Vec::new();
        f.take(MAX_STATE as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Error::State)?;
        if bytes.len() > MAX_STATE {
            return Err(Error::State);
        }
        decode_snapshot(&bytes, self.client)
    }
    pub(super) fn save(&self, s: &Snapshot) -> Result<(), Error> {
        self.save_checked(s, || Ok(()), || Ok(()))
    }
    fn save_checked(
        &self,
        s: &Snapshot,
        before_replace: impl FnOnce() -> Result<(), Error>,
        after_replace: impl FnOnce() -> Result<(), Error>,
    ) -> Result<(), Error> {
        let bytes = serde_json::to_vec(s).map_err(|_| Error::State)?;
        if bytes.len() > MAX_STATE {
            return Err(Error::Capacity);
        }
        self.remove_abandoned(false);
        let mut random = [0u8; 16];
        getrandom::fill(&mut random).map_err(|_| Error::State)?;
        let name = format!("snapshot-{}.tmp", hex::encode(random));
        let mut file = open_file(
            &self.dir,
            &name,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL,
        )?;
        let result = (|| {
            file.write_all(&bytes).map_err(|_| Error::State)?;
            file.sync_all().map_err(|_| Error::State)?;
            // Refuse a substituted destination instead of following or replacing it.
            if fs::statat(&self.dir, "snapshot.json", AtFlags::SYMLINK_NOFOLLOW).is_ok() {
                let _ = open_file(&self.dir, "snapshot.json", OFlags::RDONLY)?;
            }
            before_replace()?;
            fs::renameat(&self.dir, &name, &self.dir, "snapshot.json").map_err(|_| Error::State)?;
            after_replace().map_err(|_| Error::Durability)?;
            self.dir.sync_all().map_err(|_| Error::Durability)
        })();
        if result.is_err() {
            let _ = fs::unlinkat(&self.dir, &name, AtFlags::empty());
        }
        result
    }
    /// Removes day-old temporary snapshots that a killed refresh left behind. This store holds the
    /// writer lock, so whatever wrote them is gone. Failures are ignored: the files only take up
    /// room.
    fn remove_abandoned(&self, any_age: bool) {
        const DAY: u64 = 24 * 60 * 60;
        let Ok(entries) = fs::Dir::read_from(&self.dir) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let ours = name
                .to_bytes()
                .strip_prefix(b"snapshot-")
                .and_then(|rest| rest.strip_suffix(b".tmp"))
                .is_some_and(|id| {
                    id.len() == 32 && id.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
                });
            if !ours {
                continue;
            }
            // Doesn't follow a link, so a link is never a file here.
            let Ok(stat) = fs::statat(&self.dir, name, AtFlags::SYMLINK_NOFOLLOW) else {
                continue;
            };
            let old = u64::try_from(stat.st_mtime).is_ok_and(|seconds| {
                (std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds))
                    .elapsed()
                    .is_ok_and(|age| age.as_secs() > DAY)
            });
            if (old || any_age)
                && fs::FileType::from_raw_mode(stat.st_mode) == fs::FileType::RegularFile
            {
                let _ = fs::unlinkat(&self.dir, name, AtFlags::empty());
            }
        }
    }
    pub(super) fn reset(&self) -> Result<(), Error> {
        self.remove_abandoned(true);
        // Unlink only the directory entry; never follow even a corrupt/symlink snapshot.
        match fs::unlinkat(&self.dir, "snapshot.json", AtFlags::empty()) {
            Ok(()) => self.dir.sync_all().map_err(|_| Error::Durability),
            Err(rustix::io::Errno::NOENT) => Ok(()),
            Err(_) => Err(Error::State),
        }
    }
}
pub(super) fn read_snapshot(
    paths: &KedvioPaths,
    client: super::Client,
) -> Result<Option<Snapshot>, Error> {
    match std::fs::symlink_metadata(&paths.root) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Error::State),
        Ok(_) => (),
    }
    let root = directory(&paths.root, false)?;
    let metadata = root.metadata().map_err(|_| Error::State)?;
    if metadata.uid() != rustix::process::getuid().as_raw() || metadata.mode() & 0o022 != 0 {
        return Err(Error::State);
    }
    let dir = match fs::openat(
        &root,
        client.directory(),
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(fd) => File::from(fd),
        Err(rustix::io::Errno::NOENT) => return Ok(None),
        Err(_) => return Err(Error::State),
    };
    private(&dir, true)?;
    match fs::statat(&dir, "snapshot.json", AtFlags::SYMLINK_NOFOLLOW) {
        Err(rustix::io::Errno::NOENT) => return Ok(None),
        Err(_) => return Err(Error::State),
        Ok(_) => (),
    }
    let file = open_file(&dir, "snapshot.json", OFlags::RDONLY)?;
    if file.metadata().map_err(|_| Error::State)?.len() > MAX_STATE as u64 {
        return Err(Error::State);
    }
    let mut bytes = Vec::new();
    file.take(MAX_STATE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::State)?;
    decode_snapshot(&bytes, client)
}

fn decode_snapshot(bytes: &[u8], client: super::Client) -> Result<Option<Snapshot>, Error> {
    if bytes.len() > MAX_STATE {
        return Err(Error::State);
    }
    super::validation::validate_sized(bytes, MAX_STATE).map_err(|_| Error::State)?;
    let mut s: Snapshot = serde_json::from_slice(bytes).map_err(|_| Error::State)?;
    // Schema 1 predates the timeline; it reads as 2 with an empty timeline and is written back
    // as 2, which earlier Kedvio versions reject (downgrading needs a reset).
    if !(1..=2).contains(&s.schema)
        || s.client != client
        || s.events.len() + s.excluded.len() + s.discarded.len() > super::MAX_EVENTS
        || s.sources.len() > super::MAX_SOURCES
        || s.root.len() != 64
    {
        return Err(Error::State);
    }
    s.schema = 2;
    let label = |text: &Option<String>| text.as_ref().is_some_and(|t| t.is_empty() || t.len() > 64);
    if s.compactions.len() > super::MAX_COMPACTIONS
        || s.timeline.keys().any(|id| !s.events.contains_key(id))
        || s.timeline
            .values()
            .any(|p| p.session.len() != 16 || label(&p.model))
        || s.compactions.values().any(|c| c.session.len() != 16)
        || s.sources.values().any(|c| label(&c.model))
        || s.sources.values().any(|c| {
            c.last.as_ref().is_some_and(|last| {
                time::OffsetDateTime::parse(last, &time::format_description::well_known::Rfc3339)
                    .ok()
                    .and_then(|t| super::minute(t).ok())
                    .is_none_or(|m| m != *last)
            })
        })
    {
        return Err(Error::State);
    }
    if s.until.iter().any(|(id, until)| {
        s.timeline.get(id).is_none_or(|p| p.at >= *until)
            || time::OffsetDateTime::parse(until, &time::format_description::well_known::Rfc3339)
                .ok()
                .and_then(|t| super::minute(t).ok())
                .is_none_or(|m| m != *until)
    }) {
        return Err(Error::State);
    }
    if let Some(r) = &s.retired {
        let whole = |m: &str| {
            time::OffsetDateTime::parse(m, &time::format_description::well_known::Rfc3339)
                .ok()
                .and_then(|t| super::minute(t).ok())
                .is_some_and(|t| t == m)
        };
        let mut end: Option<&str> = None;
        for (index, span) in r.spans.iter().enumerate() {
            // Only the first span may reach back to the start of time.
            let ordered = match (&span.from, end) {
                (None, None) => index == 0,
                (Some(from), None) => whole(from),
                (Some(from), Some(end)) => whole(from) && end < from.as_str(),
                (None, Some(_)) => false,
            };
            if !ordered
                || !whole(&span.before)
                || span.from.as_ref().is_some_and(|from| *from >= span.before)
                || s.timeline.values().any(|p| {
                    span.from.as_ref().is_none_or(|from| *from <= p.at) && p.at < span.before
                })
            {
                return Err(Error::State);
            }
            end = Some(&span.before);
        }
        if r.spans.is_empty()
            || r.spans.len() > super::MAX_SPANS
            || (r.accepted == 0
                && (r.counts != super::Counts::default()
                    || r.covered_input != 0
                    || r.covered_read != 0))
        {
            return Err(Error::State);
        }
    }
    if s.source_inputs.len() > super::MAX_EVENTS
        || s.source_inputs
            .iter()
            .any(|(id, n)| !s.events.contains_key(id) || *n > i64::MAX as u64)
    {
        return Err(Error::State);
    }
    for (id, c) in &s.events {
        if let Some(c) = c {
            if !s.source_inputs.contains_key(id) {
                // Original Codex snapshots already retain the exact source input.
                if s.client != super::Client::Codex {
                    return Err(Error::State);
                }
                s.source_inputs
                    .insert(id.clone(), c.input.ok_or(Error::State)?);
            }
            let raw = s.source_inputs.get(id).copied().ok_or(Error::State)?;
            if s.client == super::Client::Codex && c.input != Some(raw) {
                return Err(Error::State);
            }
            if s.client == super::Client::Claude {
                if let (Some(total), Some(read), Some(write)) = (c.input, c.read, c.write) {
                    if raw.checked_add(read).and_then(|n| n.checked_add(write)) != Some(total) {
                        return Err(Error::State);
                    }
                }
            }
        }
    }
    digest(&s.key, b"validate", b"")?;
    if hex::decode(&s.root).is_err()
        || time::OffsetDateTime::parse(
            &s.consent_at,
            &time::format_description::well_known::Rfc3339,
        )
        .is_err()
        || s.refreshed_at.as_ref().is_some_and(|t| {
            time::OffsetDateTime::parse(t, &time::format_description::well_known::Rfc3339).is_err()
        })
    {
        return Err(Error::State);
    }

    if s.events
        .keys()
        .chain(s.excluded.iter())
        .chain(s.discarded.iter())
        .chain(s.sources.keys())
        .any(|id| id.len() != 64 || hex::decode(id).is_err())
        || s.sources.values().any(|c| {
            c.offset > super::MAX_SOURCE
                || c.tail > super::MAX_SOURCE as u64
                || c.prefix.len() != 64
                || hex::decode(&c.prefix).is_err()
        })
    {
        return Err(Error::State);
    }
    for c in s.events.values().flatten() {
        native_validate(*c)?;
    }
    s.report()?;
    Ok(Some(s))
}

impl Drop for Store {
    fn drop(&mut self) {
        // A child may inherit a duplicate until exec; it must not extend this writer lease.
        // Closing the owned descriptor remains the fallback if explicit unlock fails.
        let _ = FileExt::unlock(&self.lock);
    }
}

fn native_validate(c: super::Counts) -> Result<(), Error> {
    super::native::validate_counts(c).map_err(|_| Error::State)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    #[test]
    fn duplicated_handle_does_not_extend_the_store_writer_lease() {
        let temp = tempfile::tempdir().unwrap();
        let paths = KedvioPaths::from_root(temp.path().join("state"));
        let store = Store::open(&paths).unwrap();
        let duplicate = store.lock.try_clone().unwrap();
        assert!(matches!(Store::open(&paths), Err(Error::Busy)));
        drop(store);
        let replacement = Store::open(&paths).unwrap();
        drop(duplicate);
        assert!(matches!(Store::open(&paths), Err(Error::Busy)));
        drop(replacement);
        assert!(Store::open(&paths).is_ok());
    }
    #[test]
    fn replacement_failures_preserve_old_or_reload_committed_state() {
        let temp = tempfile::tempdir().unwrap();
        let paths = KedvioPaths::from_root(temp.path().join("state"));
        let source = temp.path().join("invented");
        std::fs::create_dir(&source).unwrap();
        super::super::enable(&paths, &source, super::super::History::Existing).unwrap();
        let store = Store::open(&paths).unwrap();
        let mut s = store.load().unwrap().unwrap();
        s.observe(
            "first",
            super::super::Counts {
                input: Some(100),
                output: Some(1),
                ..Default::default()
            },
        )
        .unwrap();
        let original = std::fs::read(paths.root.join("transcripts/snapshot.json")).unwrap();
        assert!(
            store
                .save_checked(&s, || Err(Error::State), || Ok(()))
                .is_err()
        );
        assert_eq!(
            std::fs::read(paths.root.join("transcripts/snapshot.json")).unwrap(),
            original
        );
        assert_eq!(
            std::fs::read_dir(paths.root.join("transcripts"))
                .unwrap()
                .count(),
            2
        );
        assert!(matches!(
            store.save_checked(&s, || Ok(()), || Err(Error::State)),
            Err(Error::Durability)
        ));
        drop(store);
        let report = super::super::status(&paths).unwrap();
        assert_eq!(report.accepted, 1);
        assert_eq!(report.counts.input, Some(100));
        let store = Store::open(&paths).unwrap();
        let mut s = store.load().unwrap().unwrap();
        s.observe(
            "first",
            super::super::Counts {
                input: Some(100),
                output: Some(1),
                ..Default::default()
            },
        )
        .unwrap();
        store.save(&s).unwrap();
        assert_eq!(s.report().unwrap().accepted, 1);
    }
    #[test]
    fn held_lock_returns_busy_without_modifying_snapshot() {
        let temp = tempfile::tempdir().unwrap();
        let paths = KedvioPaths::from_root(temp.path().join("state"));
        let _store = Store::open(&paths).unwrap();
        assert!(matches!(super::super::status(&paths), Err(Error::Busy)));
    }
    /// Clients delete old transcripts, so far more files pass through than exist at once.
    #[test]
    fn deleted_files_make_room_for_new_ones() {
        let temp = tempfile::tempdir().unwrap();
        let paths = KedvioPaths::from_root(temp.path().join("state"));
        let root = temp.path().join("invented");
        std::fs::create_dir(&root).unwrap();
        let write = |name: &str| {
            let body = format!(
                "{{\"type\":\"session_meta\",\"payload\":{{\"cli_version\":\"0.160.0\"}}}}\n{{\"timestamp\":\"2026-01-01T00:00:00Z\",\"type\":\"token_usage_record\",\"payload\":{{\"response_id\":\"{name}\",\"usage\":{{\"input_tokens\":10,\"cached_input_tokens\":0,\"output_tokens\":1}}}}}}\n"
            );
            std::fs::write(root.join(format!("{name}.jsonl")), body).unwrap();
        };
        let accepted = || super::super::refresh(&paths, &root).map(|report| report.accepted);
        write("first");
        super::super::enable(&paths, &root, super::super::History::Existing).unwrap();
        assert_eq!(accepted().unwrap(), 1);

        let store = Store::open(&paths).unwrap();
        let mut s = store.load().unwrap().unwrap();
        let known = serde_json::to_value(s.sources.values().next().unwrap()).unwrap();
        for i in s.sources.len()..super::super::MAX_SOURCES {
            let gone = serde_json::from_value(known.clone()).unwrap();
            s.sources.insert(format!("{i:064x}"), gone);
        }
        store.save(&s).unwrap();
        drop(store);

        std::fs::remove_file(root.join("first.jsonl")).unwrap();
        write("second");
        assert_eq!(accepted().unwrap(), 2);
        // A file that comes back is read again, and its response recognised.
        write("first");
        assert_eq!(accepted().unwrap(), 2);
    }
}
