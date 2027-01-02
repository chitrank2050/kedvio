//! Bounded descriptor-relative discovery with fair scans and committed-prefix checks.
use super::native::{self, Record};
use super::store::Keyed;
use super::{Checkpoint, Coverage, Error, History, MAX_FILE, MAX_SOURCE, MAX_SOURCES, Snapshot};
use rustix::fs::{self, Mode, OFlags};
use std::{
    collections::BTreeSet,
    ffi::OsString,
    fs::File,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
};

/// Entries of any kind looked at. Claude Code keeps many tool results beside each transcript.
const MAX_ENTRIES: usize = 65_536;
const FILES_PER_REFRESH: usize = 4;
const MAX_RECORD: usize = 1024 * 1024;
/// Most bytes and records read past one source's checkpoint in a single visit.
const SLICE_BYTES: usize = 16 * 1024 * 1024;
const SLICE_RECORDS: usize = 20_000;
/// Bytes read from a source not yet read to find its first response's time.
const PROBE_BYTES: usize = 4 * 1024 * 1024;
/// Allowance for records appended a little out of time order.
const MARGIN: time::Duration = time::Duration::HOUR;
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
                tail: 0,
                last: None,
            },
        );
    }
    s.coverage.skipped = skipped;
    Ok(())
}
/// Reads one line into `line`, keeping at most `MAX_RECORD + 1` bytes of it and feeding every
/// byte read to `keyed`. Stops after `max` bytes. Returns the bytes read and whether the line
/// ended with a newline.
fn next_line(
    reader: &mut impl BufRead,
    line: &mut Vec<u8>,
    keyed: &mut Keyed,
    max: usize,
) -> Result<(usize, bool), Error> {
    line.clear();
    let mut read = 0;
    while read < max {
        let buffer = reader.fill_buf().map_err(|_| Error::Source)?;
        if buffer.is_empty() {
            return Ok((read, false));
        }
        let buffer = &buffer[..buffer.len().min(max - read)];
        let (take, done) = match buffer.iter().position(|b| *b == b'\n') {
            Some(end) => (end + 1, true),
            None => (buffer.len(), false),
        };
        let room = (MAX_RECORD + 1).saturating_sub(line.len());
        line.extend_from_slice(&buffer[..take.min(room)]);
        keyed.update(&buffer[..take]);
        reader.consume(take);
        read += take;
        if done {
            return Ok((read, true));
        }
    }
    Ok((read, false))
}
/// A complete first line that fits in one record, for Codex session metadata.
fn usable(line: Vec<u8>, read: usize, complete: bool) -> Option<Vec<u8>> {
    (complete && read <= MAX_RECORD).then_some(line)
}
/// Hashes the first `offset` bytes, returning the running digest and the first line.
fn prefix(file: &mut File, offset: usize, key: &str) -> Result<(Keyed, Option<Vec<u8>>), Error> {
    file.seek(SeekFrom::Start(0)).map_err(|_| Error::Source)?;
    let mut keyed = Keyed::new(key, b"prefix")?;
    let mut reader = BufReader::with_capacity(1 << 16, Read::by_ref(file).take(offset as u64));
    let mut first = Vec::new();
    let (read, complete) = next_line(&mut reader, &mut first, &mut keyed, MAX_RECORD + 1)?;
    let first = usable(first, read, complete);
    let mut total = read;
    loop {
        let buffer = reader.fill_buf().map_err(|_| Error::Source)?;
        if buffer.is_empty() {
            break;
        }
        let length = buffer.len();
        keyed.update(buffer);
        reader.consume(length);
        total += length;
    }
    if total != offset {
        return Err(Error::Source);
    }
    Ok((keyed, first))
}
/// The first line of a source, when it is complete and not oversized.
fn first_line(file: &mut File, length: u64, key: &str) -> Result<Option<Vec<u8>>, Error> {
    file.seek(SeekFrom::Start(0)).map_err(|_| Error::Source)?;
    let mut reader = BufReader::new(Read::by_ref(file).take(length));
    let mut line = Vec::new();
    let (read, complete) = next_line(
        &mut reader,
        &mut line,
        &mut Keyed::new(key, b"first")?,
        MAX_RECORD + 1,
    )?;
    Ok(usable(line, read, complete))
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
    // Without this, deleted files would fill the list for good. One that returns is read again, and
    // its responses are recognised by their identities.
    let present = files
        .iter()
        .map(|path| source_id(s, path))
        .collect::<Result<BTreeSet<_>, _>>()?;
    let added = present.iter().filter(|id| !s.sources.contains_key(*id));
    if s.sources.len() + added.count() > MAX_SOURCES {
        s.sources.retain(|id, _| present.contains(id));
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
    let mut waiting = Vec::new();
    for path in &files {
        let Some((next, stamp)) = unread(root, s, path, true)? else {
            continue;
        };
        if let Some(stamp) = stamp {
            remember(s, path, &next, stamp)?;
        }
        waiting.push((next, path));
    }
    // The oldest unread responses go first. Folding makes room by closing the oldest time span,
    // and responses read later from inside it are skipped. One place at least goes round the
    // rest, to notice changed sources; it adds no responses that would need early folding.
    waiting.sort();
    let mut first = waiting
        .iter()
        .filter(|(next, _)| *next != Next::Nothing)
        .map(|(_, path)| *path);
    let mut visit: Vec<_> = first.by_ref().take(FILES_PER_REFRESH - 1).collect();
    let later: BTreeSet<_> = first.collect();
    let start = s.cursor % files.len();
    s.cursor = start;
    for index in 0..files.len() {
        if visit.len() == FILES_PER_REFRESH {
            break;
        }
        let path = &files[(start + index) % files.len()];
        s.cursor = (start + index + 1) % files.len();
        if !visit.contains(&path) && !later.contains(path) {
            visit.push(path);
        }
    }
    if visit.len() < FILES_PER_REFRESH {
        // Nothing else to go round: the next oldest takes the place.
        visit.extend(
            waiting
                .iter()
                .map(|(_, path)| *path)
                .find(|path| later.contains(path)),
        );
    }
    let checked: BTreeSet<_> = waiting
        .iter()
        .map(|(_, path)| *path)
        .chain(visit.iter().copied())
        .collect();
    let mut stopped = false;
    // Times further ahead than this are clock errors; they must not move retirement limits.
    let horizon = time::OffsetDateTime::now_utc() + time::Duration::DAY;
    // The day a version was last in use is the newest day its records were written, never past
    // today; a record without a time counts as written today.
    let today = time::OffsetDateTime::now_utc().date();
    let written = |at: Option<time::OffsetDateTime>| {
        at.map_or(today, |t| {
            t.to_offset(time::UtcOffset::UTC).date().min(today)
        })
        .to_string()
    };
    for path in visit {
        let id = source_id(s, path)?;
        if s.sources.get(&id).is_some_and(|c| c.uncertain) {
            s.coverage.uncertain += 1;
            continue;
        }
        let mut file = root.open_entry(path, false)?;
        // Only bytes present at the start are read; later appends wait for the next visit.
        let length = file.metadata().map_err(|_| Error::Source)?.len();
        if length > MAX_SOURCE as u64 {
            s.coverage.oversized += 1;
            continue;
        }
        let prior = s.sources.get(&id);
        let offset = prior.map_or(0, |c| c.offset);
        let (mut keyed, first) = if length < offset as u64 {
            if let Some(c) = s.sources.get_mut(&id) {
                c.uncertain = true;
            }
            s.coverage.uncertain += 1;
            continue;
        } else if offset > 0 {
            let (keyed, first) = prefix(&mut file, offset, &s.key)?;
            if prior.is_some_and(|c| keyed.clone().finish() != c.prefix) {
                if let Some(c) = s.sources.get_mut(&id) {
                    c.uncertain = true;
                }
                s.coverage.uncertain += 1;
                continue;
            }
            (keyed, first)
        } else {
            (Keyed::new(&s.key, b"prefix")?, None)
        };
        // Pinned native files begin with session metadata. Never guess a schema
        // from a usage-shaped record or silently select a cumulative profile.
        let first = match first {
            Some(line) => Some(line),
            None if s.client == super::Client::Codex => first_line(&mut file, length, &s.key)?,
            None => None,
        };
        let meta = (s.client == super::Client::Codex).then(|| {
            first
                .as_deref()
                .map(|line| native::parse_for(s.client, line))
        });
        // Codex names its version once per file; Claude Code names it on each record.
        let (supported, file_version) = match meta {
            None => (true, None),
            Some(Some(Ok(Record::Meta { version }))) => (version.is_some(), version),
            _ => (false, None),
        };
        if !supported {
            s.coverage.unsupported += 1;
            // A newer client version may be supported later: keep the offset, note the size.
            if s.sources.len() >= MAX_SOURCES && !s.sources.contains_key(&id) {
                return Err(Error::Capacity);
            }
            let tail = length - offset as u64;
            match s.sources.get_mut(&id) {
                Some(c) => c.tail = tail,
                None => {
                    s.sources.insert(
                        id,
                        Checkpoint {
                            offset: 0,
                            prefix: keyed.finish(),
                            discard_tail: false,
                            uncertain: false,
                            model: None,
                            window: None,
                            tail,
                            last: None,
                        },
                    );
                }
            }
            continue;
        }
        let mut end = offset;
        let mut discard = prior.is_some_and(|c| c.discard_tail);
        let mut model = prior.and_then(|c| c.model.clone());
        let mut window = prior.and_then(|c| c.window);
        // Before anything is read, `last` can hold a time that was only looked up.
        let mut latest = prior.filter(|c| c.offset > 0).and_then(|c| c.last.clone());
        // Unlinkable stand-in for the session: responses of one source share it.
        let session = session_id(s, path)?;
        let mut rejected = 0;
        let mut oversized = 0;
        let mut records = 0;
        let mut unfinished = 0u64;
        let mut stalled = false;
        file.seek(SeekFrom::Start(offset as u64))
            .map_err(|_| Error::Source)?;
        let mut reader = BufReader::with_capacity(
            1 << 16,
            Read::by_ref(&mut file).take(length - offset as u64),
        );
        let mut line = Vec::new();
        // A long source is read over several visits, each ending on a record boundary. Each visit
        // may read as much as it re-checked, so catching up on a long source takes few visits.
        let slice_bytes = SLICE_BYTES.max(offset);
        let slice_records = SLICE_RECORDS.saturating_mul(slice_bytes / SLICE_BYTES);
        while end - offset < slice_bytes && records < slice_records {
            let mut next = keyed.clone();
            let max = (slice_bytes - (end - offset)).max(MAX_RECORD + 1);
            let (read, complete) = next_line(&mut reader, &mut line, &mut next, max)?;
            if read == 0 {
                break;
            }
            if !complete && read == max {
                // An oversized record cut at the budget: commit what was read and skip the rest
                // of it through its newline on a later visit.
                keyed = next;
                end += read;
                if !discard {
                    oversized += 1;
                }
                discard = true;
                break;
            }
            if !complete {
                s.coverage.partial += 1;
                unfinished = read as u64;
                break;
            }
            let previous = std::mem::replace(&mut keyed, next);
            let previous_latest = latest.clone();
            records += 1;
            end += read;
            if discard {
                discard = false;
                continue;
            }
            if read > MAX_RECORD {
                oversized += 1;
                continue;
            }
            match native::parse_for(s.client, &line) {
                Ok(Record::Usage(o)) => {
                    // Tallied once the response is kept, so a record read again after a stop at
                    // the identity cap, or one from before consent, is not counted.
                    let tally = o.version.clone().or_else(|| file_version.clone());
                    let bare = o.counts.read.is_none() && o.counts.write.is_none();
                    let day = written(o.at);
                    // Under new history, replies before the checkpoint were never timed.
                    let start = latest.is_none() && (offset == 0 || consent.is_none());
                    if let Some(at) = o.at.filter(|t| *t <= horizon) {
                        let at = super::minute(at)?;
                        if latest.as_ref().is_none_or(|l| *l < at) {
                            latest = Some(at);
                        }
                    }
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
                    if let Some(at) = o.at {
                        if s.is_retired(at)? {
                            s.coverage.retired += 1;
                            continue;
                        }
                    }
                    match s.observe_input(&o.id, o.counts, o.source_input) {
                        // At the identity cap: stop before this record and keep the progress, so
                        // the next refresh resumes here after folding has made room.
                        Err(Error::Capacity) => {
                            keyed = previous;
                            latest = previous_latest;
                            end -= read;
                            stalled = true;
                            break;
                        }
                        other => other?,
                    }
                    if let Some(version) = tally {
                        super::format::record(&mut s.versions, &version, &day, |t| {
                            t.accepted += 1;
                            t.without_cache += u64::from(bare);
                        });
                    }
                    if let Some(at) = o.at {
                        let point = super::Point {
                            at: String::new(),
                            session: session.clone(),
                            model: o.model.or_else(|| model.clone()),
                            window,
                            agent: o.agent,
                            hour: o.hour,
                            fast: o.fast,
                            start,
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
                        let position = identity.unwrap_or_else(|| format!("{id}:{}", end - read));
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
                Ok(Record::Meta { version: None }) => return Err(Error::Source),
                Ok(Record::Meta { .. } | Record::Ignored) => (),
                // Still streaming: not final usage, and not a sign of a format change.
                Ok(Record::Provisional) => rejected += 1,
                Err(_) => {
                    rejected += 1;
                    let (named, at) = native::named(&line);
                    let after_consent = consent.is_none_or(|c| at.is_some_and(|t| t >= c));
                    let version = match s.client {
                        super::Client::Claude => named,
                        super::Client::Codex => file_version.clone(),
                    };
                    if let Some(version) = version.filter(|_| after_consent) {
                        super::format::record(&mut s.versions, &version, &written(at), |t| {
                            t.rejected += 1;
                        });
                    }
                }
            }
        }
        if s.sources.len() >= MAX_SOURCES && !s.sources.contains_key(&id) {
            return Err(Error::Capacity);
        }
        s.sources.insert(
            id,
            Checkpoint {
                offset: end,
                prefix: keyed.finish(),
                discard_tail: discard,
                uncertain: false,
                model,
                window,
                tail: unfinished,
                last: latest,
            },
        );
        s.coverage.rejected += rejected;
        s.coverage.oversized += oversized;
        if stalled {
            stopped = true;
            break;
        }
    }
    // Finding how far folding may reach reads unread sources, so only do it when folding is due.
    let due = stopped || s.identities() > super::RETAIN_EVENTS;
    let (pending, limit) = backlog(root, s, &checked, due)?;
    s.coverage.backlog = pending;
    if let Some(limit) = limit {
        s.retire(limit.as_deref())?;
    }
    if stopped {
        s.coverage.capacity = 1;
        // Folding below unread data could not make room: fold the oldest held responses
        // anyway. Unread records inside that span are then skipped and show in
        // `coverage.retired`; older and newer ones still count.
        if s.identities() > super::RETAIN_EVENTS {
            s.retire(None)?;
        }
    }
    s.trim_compactions();
    Ok(())
}
/// What comes next in a source with unread data, the most urgent first.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Next {
    /// No timed response was found within the bound.
    Unknown,
    /// A response of this minute.
    At(String),
    /// No timed response.
    Nothing,
}
/// Looks at a source, and returns `None` when it has no data beyond what its checkpoint has read
/// or set aside. The digest is there when what comes next is worth remembering. Without `probe`
/// what comes next is not looked for.
fn unread(
    root: &Root,
    s: &Snapshot,
    path: &Path,
    probe: bool,
) -> Result<Option<(Next, Option<String>)>, Error> {
    let checkpoint = s.sources.get(&source_id(s, path)?);
    if checkpoint.is_some_and(|c| c.uncertain) {
        return Ok(None);
    }
    // A source that vanished or turned unreadable is not waiting to be read, nor is one too
    // large to read.
    let Ok(mut file) = root.open_entry(path, false) else {
        return Ok(None);
    };
    let Ok(m) = file.metadata() else {
        return Ok(None);
    };
    let offset = checkpoint.map_or(0, |c| c.offset);
    if m.len() > MAX_SOURCE as u64 || m.len() <= offset as u64 + checkpoint.map_or(0, |c| c.tail) {
        return Ok(None);
    }
    if !probe {
        return Ok(Some((Next::Unknown, None)));
    }
    if offset > 0 {
        let next = first_time(&mut file, m.len(), offset, s).unwrap_or(Next::Unknown);
        return Ok(Some((next, None)));
    }
    let state = [
        m.ino() as i64,
        m.len() as i64,
        m.mtime(),
        m.mtime_nsec(),
        m.ctime(),
        m.ctime_nsec(),
    ];
    let stamp = super::store::digest(&s.key, b"probe", &state.map(i64::to_le_bytes).concat())?;
    if let Some(c) = checkpoint.filter(|c| c.prefix == stamp) {
        let next = c.last.clone().map_or(Next::Nothing, Next::At);
        return Ok(Some((next, None)));
    }
    let next = first_time(&mut file, m.len(), 0, s).unwrap_or(Next::Unknown);
    let known = next != Next::Unknown;
    Ok(Some((next, known.then_some(stamp))))
}
/// Keeps what comes next in a source not read yet, so that later refreshes needn't look again
/// until it changes. Its checkpoint has no prefix to check, so `prefix` holds `stamp` instead.
/// Earlier versions read `last` the same way: unread responses are no older.
fn remember(s: &mut Snapshot, path: &Path, next: &Next, stamp: String) -> Result<(), Error> {
    let id = source_id(s, path)?;
    if s.sources.len() >= MAX_SOURCES && !s.sources.contains_key(&id) {
        return Ok(());
    }
    let checkpoint = s.sources.entry(id).or_insert_with(|| Checkpoint {
        offset: 0,
        prefix: String::new(),
        discard_tail: false,
        uncertain: false,
        model: None,
        window: None,
        tail: 0,
        last: None,
    });
    checkpoint.prefix = stamp;
    checkpoint.last = match next {
        Next::At(at) => Some(at.clone()),
        Next::Unknown | Next::Nothing => None,
    };
    Ok(())
}
/// Sources with data beyond what their checkpoint has read or set aside, and how far back
/// retirement may reach: `None` when that is unknown, otherwise the earliest minute unread
/// records can have, less a margin for records appended slightly out of order (`Some(None)`
/// when nothing is unread). Without `probe` the reach is not looked for and is `None`.
fn backlog(
    root: &Root,
    s: &Snapshot,
    files: &BTreeSet<&PathBuf>,
    probe: bool,
) -> Result<(usize, Option<Option<String>>), Error> {
    let mut pending = 0;
    let mut earliest: Option<Option<String>> = probe.then_some(None);
    for path in files {
        let Some((next, _)) = unread(root, s, path, earliest.is_some())? else {
            continue;
        };
        pending += 1;
        let Some(current) = &mut earliest else {
            continue;
        };
        match next {
            Next::Nothing => {}
            Next::Unknown => earliest = None,
            Next::At(first) => {
                if current.as_ref().is_none_or(|c| first < *c) {
                    *current = Some(first);
                }
            }
        }
    }
    let limit = match earliest {
        Some(Some(first)) => {
            let at =
                time::OffsetDateTime::parse(&first, &time::format_description::well_known::Rfc3339)
                    .map_err(|_| Error::State)?;
            Some(Some(super::minute(at - MARGIN)?))
        }
        other => other,
    };
    Ok((pending, limit))
}
/// Finds the first timed response at or after `offset`, looking at a bounded number of records.
fn first_time(file: &mut File, length: u64, offset: usize, s: &Snapshot) -> Result<Next, Error> {
    file.seek(SeekFrom::Start(offset as u64))
        .map_err(|_| Error::Source)?;
    let mut reader = BufReader::new(Read::by_ref(file).take(length.saturating_sub(offset as u64)));
    let mut keyed = Keyed::new(&s.key, b"probe")?;
    let mut line = Vec::new();
    let mut seen = 0;
    while seen < PROBE_BYTES {
        let (read, complete) = next_line(&mut reader, &mut line, &mut keyed, MAX_RECORD + 1)?;
        // A visit reads nothing from a Codex source that doesn't start with a known version.
        if offset == 0
            && seen == 0
            && s.client == super::Client::Codex
            && !matches!(
                native::parse_for(s.client, &line),
                Ok(Record::Meta { version: Some(_) })
            )
        {
            return Ok(Next::Nothing);
        }
        if !complete && read <= MAX_RECORD {
            return Ok(Next::Nothing);
        }
        if !complete {
            break;
        }
        seen += read;
        if read > MAX_RECORD {
            continue;
        }
        if let Ok(Record::Usage(o)) = native::parse_for(s.client, &line) {
            if let Some(at) = o.at {
                return Ok(Next::At(super::minute(at)?));
            }
        }
    }
    Ok(Next::Unknown)
}
