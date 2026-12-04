//! Bounded descriptor-relative discovery with fair scans and committed-prefix checks.
use super::native::{self, Record};
use super::{Checkpoint, Coverage, Error, History, MAX_FILE, MAX_SOURCES, Snapshot};
use rustix::fs::{self, Mode, OFlags};
use std::{
    ffi::OsString,
    fs::File,
    io::Read,
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
};

const MAX_ENTRIES: usize = 4096;
const FILES_PER_REFRESH: usize = 4;
const MAX_RECORD: usize = 1024 * 1024;
pub(super) struct Root {
    dir: File,
    canonical: PathBuf,
}
impl Root {
    pub(super) fn open(path: &Path) -> Result<Self, Error> {
        let dir = super::store::directory(path, false).map_err(|_| Error::Source)?;
        let canonical = path.canonicalize().map_err(|_| Error::Source)?;
        let actual = dir.metadata().map_err(|_| Error::Source)?;
        let named = std::fs::metadata(&canonical).map_err(|_| Error::Source)?;
        if actual.dev() != named.dev() || actual.ino() != named.ino() {
            return Err(Error::Source);
        }
        Ok(Self { dir, canonical })
    }
    pub(super) fn identity(&self, key: &str) -> Result<String, Error> {
        super::store::digest(key, b"root", self.canonical.as_os_str().as_bytes())
    }
    fn open_entry(&self, path: &Path, directory: bool) -> Result<File, Error> {
        let mut dir = self.dir.try_clone().map_err(|_| Error::Source)?;
        let names: Vec<_> = path.components().collect();
        for (i, name) in names.iter().enumerate() {
            if !matches!(name, std::path::Component::Normal(_)) {
                return Err(Error::Source);
            }
            let mut flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK;
            if i + 1 < names.len() || directory {
                flags |= OFlags::DIRECTORY;
            }
            dir = File::from(
                fs::openat(&dir, name.as_os_str(), flags, Mode::empty())
                    .map_err(|_| Error::Source)?,
            );
        }
        let meta = dir.metadata().map_err(|_| Error::Source)?;
        if if directory {
            !meta.is_dir()
        } else {
            !meta.is_file()
        } {
            return Err(Error::Source);
        }
        Ok(dir)
    }
    fn discover(&self) -> Result<(Vec<PathBuf>, u64), Error> {
        let mut dirs = vec![PathBuf::new()];
        let mut found = Vec::new();
        let mut entries = 0;
        let mut skipped = 0;
        while let Some(path) = dirs.pop() {
            let dir = self.open_entry(&path, true)?;
            for entry in fs::Dir::read_from(&dir).map_err(|_| Error::Source)? {
                let entry = entry.map_err(|_| Error::Source)?;
                let bytes = entry.file_name().to_bytes();
                if bytes == b"." || bytes == b".." {
                    continue;
                }
                entries += 1;
                if entries > MAX_ENTRIES {
                    return Err(Error::Capacity);
                }
                let name = OsString::from(std::ffi::OsStr::from_bytes(bytes));
                let child = path.join(&name);
                match entry.file_type() {
                    fs::FileType::Directory => {
                        if child.components().count() > 16 {
                            return Err(Error::Capacity);
                        }
                        dirs.push(child);
                    }
                    fs::FileType::RegularFile => {
                        if child.extension().is_some_and(|e| e == "jsonl") {
                            found.push(child);
                            if found.len() > MAX_SOURCES {
                                return Err(Error::Capacity);
                            }
                        }
                    }
                    _ => skipped += 1,
                }
            }
        }
        found.sort();
        Ok((found, skipped))
    }
}
fn hash(key: &str, bytes: &[u8]) -> Result<String, Error> {
    super::store::digest(key, b"prefix", bytes)
}
fn read(root: &Root, path: &Path, limit: usize) -> Result<Option<Vec<u8>>, Error> {
    let mut file = root.open_entry(path, false)?;
    let before = file.metadata().map_err(|_| Error::Source)?;
    if before.len() > MAX_FILE.min(limit) as u64 {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    std::io::Read::by_ref(&mut file)
        .take(before.len())
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Source)?;
    let after = file.metadata().map_err(|_| Error::Source)?;
    if before.len() != after.len()
        || before.mtime() != after.mtime()
        || before.mtime_nsec() != after.mtime_nsec()
        || before.ctime() != after.ctime()
        || before.ctime_nsec() != after.ctime_nsec()
        || bytes.len() as u64 != before.len()
    {
        return Err(Error::Source);
    }
    if bytes.len() > MAX_FILE {
        return Ok(None);
    }
    Ok(Some(bytes))
}
fn source_id(s: &Snapshot, path: &Path) -> Result<String, Error> {
    super::store::digest(&s.key, b"source", path.as_os_str().as_bytes())
}
/// Stand-in for a source's session: its own keyed digest, unrelated to the checkpoint key.
fn session_id(s: &Snapshot, path: &Path) -> Result<String, Error> {
    let digest = super::store::digest(&s.key, b"session", path.as_os_str().as_bytes())?;
    Ok(digest.chars().take(16).collect())
}
pub(super) fn baseline(root: &Root, s: &mut Snapshot) -> Result<(), Error> {
    let (files, skipped) = root.discover()?;
    // Consent never silently grants historical reads for files too large to baseline.
    // Total baseline bytes are bounded separately from per-file size.
    let mut total = 0usize;
    for path in files {
        let bytes = read(root, &path, 4 * MAX_FILE - total)?.ok_or(Error::Capacity)?;
        total += bytes.len();
        // Responses after consent in this file still need the model and window named before it.
        let mut model = None;
        let mut window = None;
        for (index, line) in bytes.split_inclusive(|b| *b == b'\n').enumerate() {
            if index >= 20_000 {
                return Err(Error::Capacity);
            }
            if line.ends_with(b"\n") && line.len() <= MAX_RECORD {
                if let Ok(Record::Context {
                    model: named,
                    window: reported,
                }) = native::parse_for(s.client, line)
                {
                    model = named.or(model);
                    window = reported.or(window);
                }
                if let Ok(Record::Usage(observation)) = native::parse_for(s.client, line) {
                    let id = super::store::digest(&s.key, b"response", observation.id.as_bytes())?;
                    if !s.excluded.contains(&id)
                        && s.excluded.len() + s.events.len() + s.discarded.len()
                            >= super::MAX_EVENTS
                    {
                        return Err(Error::Capacity);
                    }
                    s.excluded.insert(id);
                }
            }
        }

        s.sources.insert(
            source_id(s, &path)?,
            Checkpoint {
                offset: bytes.len(),
                prefix: hash(&s.key, &bytes)?,
                discard_tail: !bytes.is_empty() && !bytes.ends_with(b"\n"),
                uncertain: false,
                model,
                window,
            },
        );
    }
    s.coverage.skipped = skipped;
    Ok(())
}
pub(super) fn refresh(root: &Root, s: &mut Snapshot) -> Result<(), Error> {
    let (files, skipped) = root.discover()?;
    s.coverage = Coverage {
        skipped,
        ..Coverage::default()
    };
    if files.is_empty() {
        s.cursor = 0;
        return Ok(());
    }
    // History "new" counts only what happened after consent.
    let consent = if s.history == History::New {
        Some(
            time::OffsetDateTime::parse(
                &s.consent_at,
                &time::format_description::well_known::Rfc3339,
            )
            .map_err(|_| Error::State)?,
        )
    } else {
        None
    };
    let count = files.len().min(FILES_PER_REFRESH);
    s.coverage.backlog = files.len() - count;
    let start = s.cursor % files.len();
    for index in 0..count {
        let path = &files[(start + index) % files.len()];
        let id = source_id(s, path)?;
        if s.sources.get(&id).is_some_and(|c| c.uncertain) {
            s.coverage.uncertain += 1;
            continue;
        }
        let Some(bytes) = read(root, path, MAX_FILE)? else {
            s.coverage.oversized += 1;
            continue;
        };
        let prior = s.sources.get(&id);
        let offset = prior.map_or(0, |c| c.offset);
        let changed = if bytes.len() < offset {
            true
        } else if let Some(c) = prior {
            hash(&s.key, &bytes[..offset])? != c.prefix
        } else {
            false
        };
        if changed {
            if let Some(c) = s.sources.get_mut(&id) {
                c.uncertain = true;
            }
            s.coverage.uncertain += 1;
            continue;
        }
        let mut rejected = 0;
        let mut oversized = 0;
        // Pinned native files begin with session metadata. Never guess a schema
        // from a usage-shaped record or silently select a cumulative profile.
        let first = bytes
            .split_inclusive(|b| *b == b'\n')
            .next()
            .unwrap_or_default();
        let meta = (s.client == super::Client::Codex
            && first.ends_with(b"\n")
            && first.len() <= MAX_RECORD)
            .then(|| native::parse_for(s.client, first));
        let (supported, mut untested) = match meta {
            None if s.client == super::Client::Claude => (true, false),
            Some(Ok(Record::Meta { supported, tested })) => (supported, !tested),
            _ => (false, false),
        };
        if !supported {
            s.coverage.unsupported += 1;
            continue;
        }
        let mut end = offset;
        let mut discard = prior.is_some_and(|c| c.discard_tail);
        let mut model = prior.and_then(|c| c.model.clone());
        let mut window = prior.and_then(|c| c.window);
        // Unlinkable stand-in for the session: responses of one source share it.
        let session = session_id(s, path)?;
        let mut records = 0;
        for line in bytes[offset..].split_inclusive(|b| *b == b'\n') {
            if !line.ends_with(b"\n") {
                s.coverage.partial += 1;
                break;
            }
            records += 1;
            if records > 20_000 {
                return Err(Error::Capacity);
            }
            end += line.len();
            if discard {
                discard = false;
                continue;
            }
            if line.len() > MAX_RECORD {
                oversized += 1;
                continue;
            }
            match native::parse_for(s.client, line) {
                Ok(Record::Usage(o)) => {
                    untested |= !o.tested;
                    if let Some(consent) = consent {
                        match o.at {
                            Some(t) if t >= consent => (),
                            Some(_) => continue,
                            None => {
                                rejected += 1;
                                continue;
                            }
                        }
                    }
                    s.observe_input(&o.id, o.counts, o.source_input)?;
                    if let Some(at) = o.at {
                        let point = super::Point {
                            at: String::new(),
                            session: session.clone(),
                            model: o.model.or_else(|| model.clone()),
                            window,
                            agent: o.agent,
                        };
                        s.place(&o.id, at, point)?;
                    }
                }
                Ok(Record::Context {
                    model: named,
                    window: reported,
                }) => {
                    model = named.or(model);
                    window = reported.or(window);
                }
                Ok(Record::Compaction {
                    identity,
                    at,
                    before,
                    after,
                    automatic,
                }) => {
                    let after_consent = |t: &time::OffsetDateTime| consent.is_none_or(|c| *t >= c);
                    if let Some(time) = at.filter(after_consent) {
                        // The client's identity survives copies into other files; a position
                        // is the fallback.
                        let position =
                            identity.unwrap_or_else(|| format!("{id}:{}", end - line.len()));
                        let entry = super::Compaction {
                            at: String::new(),
                            session: session.clone(),
                            before,
                            after,
                            automatic,
                        };
                        s.compacted(&position, time, entry)?;
                    }
                }
                Ok(Record::Unsupported) => s.coverage.unsupported += 1,
                Ok(Record::Meta {
                    supported: false, ..
                }) => return Err(Error::Source),
                Ok(Record::Meta { .. } | Record::Ignored) => (),
                Err(_) => rejected += 1,
            }
        }
        if s.sources.len() >= MAX_SOURCES && !s.sources.contains_key(&id) {
            return Err(Error::Capacity);
        }
        s.sources.insert(
            id,
            Checkpoint {
                offset: end,
                prefix: hash(&s.key, &bytes[..end])?,
                discard_tail: discard,
                uncertain: false,
                model,
                window,
            },
        );
        s.coverage.rejected += rejected;
        s.coverage.oversized += oversized;
        s.coverage.untested += u64::from(untested);
    }
    s.cursor = (start + count) % files.len();
    s.trim_compactions();
    Ok(())
}
