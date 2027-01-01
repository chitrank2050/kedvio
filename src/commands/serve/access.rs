//! Descriptor-anchored, bounded access to explicit startup grants.
use super::Error;
use crate::commands::{
    outline::SourceLanguage,
    pack::{
        self, FileMode, PackedFile,
        linked_worktree::{GIT_FILE_BYTES, is_linked_worktree},
    },
};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use rustix::fs::{self, Mode, OFlags};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::Read,
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
};

pub(super) const FILE_BYTES: usize = 256 * 1024;

/// How much one tool call may read from a workspace.
#[derive(Clone, Copy)]
struct Limits {
    file_bytes: usize,
    total_bytes: usize,
    entries: usize,
    files: usize,
}
/// A pack returns file contents, so a workspace beyond this needs a narrower path.
const PACK: Limits = Limits {
    file_bytes: FILE_BYTES,
    total_bytes: 4 * 1024 * 1024,
    entries: 4096,
    files: 256,
};
/// A map returns only names and imports and is most useful for a large workspace.
const MAP: Limits = Limits {
    file_bytes: 1024 * 1024,
    total_bytes: 16 * 1024 * 1024,
    entries: 20_000,
    files: 2048,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Identity {
    pub path: PathBuf,
    pub dev: u64,
    pub ino: u64,
}
pub(super) struct Grant {
    pub identity: Identity,
    pub file: File,
}
impl Grant {
    pub fn open(path: &Path) -> Result<Self, Error> {
        let absolute = absolute(path)?;
        let file = directory(&absolute)?;
        let meta = file.metadata().map_err(|_| Error::Access)?;
        Ok(Self {
            identity: Identity {
                path: absolute,
                dev: meta.dev(),
                ino: meta.ino(),
            },
            file,
        })
    }
    pub fn reopen(identity: &Identity) -> Result<Self, Error> {
        let grant = Self::open(&identity.path)?;
        if grant.identity.dev != identity.dev || grant.identity.ino != identity.ino {
            return Err(Error::Access);
        }
        Ok(grant)
    }
    pub fn owned_store(&self) -> Result<(), Error> {
        let m = self.file.metadata().map_err(|_| Error::Access)?;
        if m.uid() != rustix::process::geteuid().as_raw() || m.mode() & 0o022 != 0 {
            return Err(Error::Access);
        }
        Ok(())
    }
    pub fn relative(
        &self,
        path: &str,
        dir: bool,
        reserved: Option<&Reserved>,
    ) -> Result<File, Error> {
        if path.len() > 4096 || path.contains('\\') {
            return Err(Error::Access);
        }
        let mut current = self.file.try_clone().map_err(|_| Error::Access)?;
        let parts: Vec<_> = Path::new(path)
            .components()
            .filter(|c| *c != Component::CurDir)
            .collect();
        if parts.iter().any(|c| !matches!(c, Component::Normal(_))) {
            return Err(Error::Access);
        }
        if let Some(reserved) = reserved {
            // Git's own files can hold addresses with passwords, and no tool here needs them.
            let git = |part: &Component<'_>| part.as_os_str().eq_ignore_ascii_case(".git");
            if parts.iter().any(git)
                || reserved.contains(&self.identity.path.join(path))
                || reserved.denies(&current)?
            {
                return Err(Error::Access);
            }
        }
        for (i, part) in parts.iter().enumerate() {
            let Component::Normal(name) = part else {
                return Err(Error::Access);
            };
            let directory = dir || i + 1 < parts.len();
            let flags = OFlags::RDONLY
                | OFlags::NOFOLLOW
                | OFlags::NONBLOCK
                | OFlags::CLOEXEC
                | if directory {
                    OFlags::DIRECTORY
                } else {
                    OFlags::empty()
                };
            current = File::from(
                fs::openat(&current, *name, flags, Mode::empty()).map_err(|_| Error::Access)?,
            );
            if let Some(reserved) = reserved {
                if reserved.denies(&current)? {
                    return Err(Error::Access);
                }
            }
        }
        let metadata = current.metadata().map_err(|_| Error::Access)?;
        if (dir && !metadata.is_dir()) || (!dir && (!metadata.is_file() || metadata.nlink() != 1)) {
            return Err(Error::Access);
        }
        Ok(current)
    }
}
fn absolute(path: &Path) -> Result<PathBuf, Error> {
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|_| Error::Access)?
            .join(path)
    };
    if path.as_os_str().len() > 4096
        || path.to_str().is_none()
        || path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_)))
    {
        return Err(Error::Access);
    }
    let mut normalized = PathBuf::new();
    for component in path.components() {
        if component != Component::CurDir {
            normalized.push(component.as_os_str());
        }
    }
    for alias in ["/tmp", "/var", "/etc"] {
        let prefix = Path::new(alias);
        if let Ok(suffix) = normalized.strip_prefix(prefix) {
            let metadata = std::fs::symlink_metadata(prefix).map_err(|_| Error::Access)?;
            if metadata.file_type().is_symlink() && metadata.uid() == 0 {
                normalized = prefix
                    .canonicalize()
                    .map_err(|_| Error::Access)?
                    .join(suffix);
            }
            break;
        }
    }
    Ok(normalized)
}
/// Workspace authority never includes the independently controlled artifact cache.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Reserved {
    path: PathBuf,
    identity: Option<(u64, u64)>,
}
impl Reserved {
    pub fn new(path: &Path, anchor: Option<&Grant>) -> Result<Self, Error> {
        Ok(Self {
            path: absolute(path)?,
            identity: anchor.map(|g| (g.identity.dev, g.identity.ino)),
        })
    }
    fn contains(&self, path: &Path) -> bool {
        path.starts_with(&self.path)
    }
    fn denies(&self, file: &File) -> Result<bool, Error> {
        let m = file.metadata().map_err(|_| Error::Access)?;
        let found = Some((m.dev(), m.ino()));
        // Looked up each time: the store may be created after the server starts, and a path in
        // another letter case still reaches it on macOS.
        let current = std::fs::metadata(&self.path).ok();
        Ok(found == self.identity || found == current.map(|m| (m.dev(), m.ino())))
    }
}

fn directory(path: &Path) -> Result<File, Error> {
    let mut current = File::from(
        fs::open(
            "/",
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|_| Error::Access)?,
    );
    for (index, component) in path.components().enumerate() {
        let name = match component {
            Component::RootDir | Component::CurDir => continue,
            Component::Normal(n) => n,
            _ => return Err(Error::Access),
        };
        // Only fixed root-owned macOS platform aliases may be resolved.
        if index == 1 && ["var", "tmp", "etc"].iter().any(|alias| name == *alias) {
            let alias = Path::new("/").join(name);
            let m = std::fs::symlink_metadata(&alias).map_err(|_| Error::Access)?;
            if m.file_type().is_symlink() && m.uid() == 0 {
                current = directory(&alias.canonicalize().map_err(|_| Error::Access)?)?;
                continue;
            }
        }
        current = File::from(
            fs::openat(
                &current,
                name,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(|_| Error::Access)?,
        );
    }
    Ok(current)
}
fn read(file: File, max: usize, total: &mut usize, total_max: usize) -> Result<String, Error> {
    let meta = file.metadata().map_err(|_| Error::Access)?;
    if !meta.is_file() || meta.nlink() != 1 {
        return Err(Error::Access);
    }
    if meta.len() > max as u64 {
        return Err(Error::Limit);
    }
    let mut bytes = Vec::new();
    file.take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Access)?;
    *total = total.checked_add(bytes.len()).ok_or(Error::Limit)?;
    if bytes.len() > max || *total > total_max {
        return Err(Error::Limit);
    }
    String::from_utf8(bytes).map_err(|_| Error::Invalid)
}
pub(super) fn text(grant: &Grant, path: &str, reserved: &Reserved) -> Result<String, Error> {
    let content = read(
        grant.relative(path, false, Some(reserved))?,
        FILE_BYTES,
        &mut 0,
        FILE_BYTES,
    )?;
    pack::redact_file_content(path, &content).map_err(|_| Error::Invalid)
}
pub(super) fn artifact(grant: &Grant, id: &str) -> Result<String, Error> {
    use sha2::Digest;
    grant.owned_store()?;
    let file = grant.relative(&format!("{id}.log"), false, None)?;
    let meta = file.metadata().map_err(|_| Error::Access)?;
    if meta.uid() != rustix::process::geteuid().as_raw() || meta.mode() & 0o077 != 0 {
        return Err(Error::Access);
    }
    let content = read(file, FILE_BYTES, &mut 0, FILE_BYTES)?;
    if hex::encode(sha2::Sha256::digest(content.as_bytes())) != id {
        return Err(Error::Integrity);
    }
    pack::redact_credentials(&content).map_err(|_| Error::Invalid)
}
struct Scan<'a> {
    reserved: &'a Reserved,
    base: PathBuf,
    /// The packed folder inside the grant, for the ignore rules above it.
    root: PathBuf,
    entries: usize,
    bytes: usize,
    files: Vec<PackedFile>,
    sources_only: bool,
    limits: Limits,
}
pub(super) fn collect(
    grant: &Grant,
    path: &str,
    sources_only: bool,
    reserved: &Reserved,
) -> Result<Vec<PackedFile>, Error> {
    let mut scan = Scan {
        reserved,
        base: grant.identity.path.join(path),
        root: Path::new("/workspace").to_path_buf(),
        entries: 0,
        bytes: 0,
        files: Vec::new(),
        sources_only,
        limits: if sources_only { MAP } else { PACK },
    };
    // A folder the grant's own ignore files leave out stays out when it is asked for by name.
    let mut rules = Vec::new();
    let mut above = PathBuf::new();
    for part in Path::new(path)
        .components()
        .filter(|c| *c != Component::CurDir)
    {
        let dir = grant.relative(above.to_str().ok_or(Error::Access)?, true, Some(reserved))?;
        scan.read_rules(&dir, Path::new(""), &mut rules)?;
        scan.root.push(part);
        above.push(part);
        if ignored(&rules, &scan.root, true).is_some_and(|ignored| ignored) {
            return Err(Error::Access);
        }
    }
    let file = grant.relative(path, true, Some(reserved))?;
    let mut defaults = GitignoreBuilder::new(&scan.root);
    for rule in [
        "target/",
        "node_modules/",
        "dist/",
        "build/",
        ".DS_Store",
        ".venv/",
        "__pycache__/",
    ] {
        defaults.add_line(None, rule).map_err(|_| Error::Invalid)?;
    }
    let defaults = defaults.build().map_err(|_| Error::Invalid)?;
    scan.directory(file, Path::new(""), 0, rules, &defaults)?;
    scan.files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    Ok(scan.files)
}
/// Whether the ignore files leave out `full`, or `None` if none of them mentions it.
fn ignored(rules: &[(usize, Gitignore)], full: &Path, directory: bool) -> Option<bool> {
    (0..3)
        .rev()
        .find_map(|priority| {
            rules
                .iter()
                .rev()
                .filter(|(p, _)| *p == priority)
                .map(|(_, r)| r.matched_path_or_any_parents(full, directory))
                .find(|m| !m.is_none())
        })
        .map(|matched| matched.is_ignore())
}
impl Scan<'_> {
    /// Anything other than a readable regular `.git` file leaves the directory included.
    fn holds_linked_worktree(&mut self, dir: &File) -> Result<bool, Error> {
        let Ok(fd) = fs::openat(
            dir,
            ".git",
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        ) else {
            return Ok(false);
        };
        let file = File::from(fd);
        if !file.metadata().is_ok_and(|meta| meta.is_file()) {
            return Ok(false);
        }
        let mut bytes = Vec::new();
        let complete = file
            .take(GIT_FILE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .is_ok();
        self.bytes = self.bytes.saturating_add(bytes.len());
        if self.bytes > self.limits.total_bytes {
            return Err(Error::Limit);
        }
        Ok(complete && is_linked_worktree(&bytes))
    }
    /// Adds the ignore files of `dir` to `rules`.
    fn read_rules(
        &mut self,
        dir: &File,
        rel: &Path,
        rules: &mut Vec<(usize, Gitignore)>,
    ) -> Result<(), Error> {
        for (priority, name) in [".gitignore", ".ignore", ".kedvioignore"]
            .into_iter()
            .enumerate()
        {
            let opened = fs::openat(
                dir,
                name,
                OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
                Mode::empty(),
            );
            match opened {
                Ok(fd) => {
                    let mut builder = GitignoreBuilder::new(self.root.join(rel));
                    for line in read(
                        File::from(fd),
                        16 * 1024,
                        &mut self.bytes,
                        self.limits.total_bytes,
                    )?
                    .lines()
                    {
                        builder.add_line(None, line).map_err(|_| Error::Invalid)?;
                    }
                    rules.push((priority, builder.build().map_err(|_| Error::Invalid)?));
                }
                Err(rustix::io::Errno::NOENT) => (),
                // Git doesn't follow a linked `.gitignore` either. `.kedvioignore` is there to
                // keep files out, so one that can't be read stops the call.
                Err(rustix::io::Errno::LOOP) if name != ".kedvioignore" => (),
                Err(_) => return Err(Error::Access),
            }
        }
        Ok(())
    }
    fn directory(
        &mut self,
        dir: File,
        rel: &Path,
        depth: usize,
        mut rules: Vec<(usize, Gitignore)>,
        defaults: &Gitignore,
    ) -> Result<(), Error> {
        if depth > 32 {
            return Err(Error::Limit);
        }
        self.read_rules(&dir, rel, &mut rules)?;
        let mut entries = Vec::new();
        let mut iterator = fs::Dir::read_from(&dir).map_err(|_| Error::Access)?;
        while let Some(entry) = iterator.read() {
            let entry = entry.map_err(|_| Error::Access)?;
            let bytes = entry.file_name().to_bytes();
            if bytes == b"." || bytes == b".." {
                continue;
            }
            self.entries += 1;
            if self.entries > self.limits.entries {
                return Err(Error::Limit);
            }
            let name = std::str::from_utf8(bytes)
                .map_err(|_| Error::Invalid)?
                .to_string();
            if name.contains('\\') {
                return Err(Error::Invalid);
            }
            entries.push((name, entry.file_type()));
        }
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, mut kind) in entries {
            if kind == fs::FileType::Unknown {
                let stat = fs::statat(&dir, name.as_str(), fs::AtFlags::SYMLINK_NOFOLLOW)
                    .map_err(|_| Error::Access)?;
                kind = fs::FileType::from_raw_mode(stat.st_mode);
            }
            if name.eq_ignore_ascii_case(".git") || kind == fs::FileType::Symlink {
                continue;
            }
            if kind != fs::FileType::Directory && kind != fs::FileType::RegularFile {
                continue;
            }
            let relative = rel.join(&name);
            if relative.as_os_str().len() > 4096 {
                return Err(Error::Limit);
            }
            if self.reserved.contains(&self.base.join(&relative)) {
                continue;
            }
            let full = self.root.join(&relative);
            let directory = kind == fs::FileType::Directory;
            if ignored(&rules, &full, directory).unwrap_or_else(|| {
                defaults
                    .matched_path_or_any_parents(&full, directory)
                    .is_ignore()
            }) {
                continue;
            }
            if !directory
                && (pack::traversal::is_binary_extension(&relative)
                    || (self.sources_only
                        && SourceLanguage::from_path(&relative) == SourceLanguage::Generic))
            {
                continue;
            }
            let flags = OFlags::RDONLY
                | OFlags::NOFOLLOW
                | OFlags::NONBLOCK
                | OFlags::CLOEXEC
                | if directory {
                    OFlags::DIRECTORY
                } else {
                    OFlags::empty()
                };
            let file = match fs::openat(&dir, name.as_str(), flags, Mode::empty()) {
                Ok(fd) => File::from(fd),
                Err(rustix::io::Errno::LOOP) => continue,
                Err(_) => return Err(Error::Access),
            };
            if self.reserved.denies(&file)? {
                continue;
            }
            if directory {
                if self.holds_linked_worktree(&file)? {
                    continue;
                }
                self.directory(file, &relative, depth + 1, rules.clone(), defaults)?;
            } else {
                // One generated or very large source must not cost the whole map.
                if self.sources_only
                    && file
                        .metadata()
                        .is_ok_and(|meta| meta.len() > self.limits.file_bytes as u64)
                {
                    self.files.push(PackedFile {
                        rel_path: relative.to_str().ok_or(Error::Invalid)?.into(),
                        content: String::new(),
                        mode: FileMode::Skipped,
                    });
                    continue;
                }
                let content = match read(
                    file,
                    self.limits.file_bytes,
                    &mut self.bytes,
                    self.limits.total_bytes,
                ) {
                    Ok(text) => text,
                    Err(Error::Invalid) => continue,
                    Err(e) => return Err(e),
                };
                if content.contains('\0') {
                    continue;
                }
                let read = |file: &&PackedFile| file.mode == FileMode::Full;
                if self.files.iter().filter(read).count() >= self.limits.files {
                    return Err(Error::Limit);
                }
                let rel_path = relative.to_str().ok_or(Error::Invalid)?.replace('\\', "/");
                let content =
                    pack::redact_file_content(&rel_path, &content).map_err(|_| Error::Invalid)?;
                self.files.push(PackedFile {
                    rel_path,
                    content,
                    mode: FileMode::Full,
                });
            }
        }
        Ok(())
    }
}
