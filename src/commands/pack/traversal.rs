//! Workspace-local ignore matching and bounded text discovery.
use super::{
    FileMode, PackedFile,
    linked_worktree::{GIT_FILE_BYTES, is_linked_worktree},
};
use crate::core::error::KedvioError;
use ignore::{WalkBuilder, gitignore::GitignoreBuilder};
use std::{collections::BTreeMap, fs, io::Read, path::Path};

const EXAMPLE_LIMIT: usize = 100;
const PATH_LIMIT_BYTES: usize = 512;

#[derive(Default, serde::Serialize)]
pub(super) struct OmissionReport {
    counts: BTreeMap<&'static str, usize>,
    examples: Vec<OmittedEntry>,
    total: usize,
    examples_truncated: bool,
    // A skipped directory is one boundary, never a count of its descendants.
    descendants_enumerated: bool,
}

#[derive(serde::Serialize)]
struct OmittedEntry {
    path: String,
    reason: &'static str,
    entry_type: &'static str,
    path_truncated: bool,
}

impl OmissionReport {
    fn record(
        &mut self,
        root: &Path,
        path: &Path,
        reason: &'static str,
        kind: fs::FileType,
        redact: bool,
    ) -> Result<(), KedvioError> {
        self.total = self.total.saturating_add(1);
        let count = self.counts.entry(reason).or_default();
        *count = count.saturating_add(1);
        let relative = path
            .strip_prefix(root)
            .map_err(|error| KedvioError::Other(error.to_string()))?;
        let mut path = relative.to_string_lossy().into_owned();
        if redact {
            path = super::redact_credentials(&path)?;
        }
        let path_truncated = path.len() > PATH_LIMIT_BYTES;
        if path_truncated {
            let mut end = PATH_LIMIT_BYTES;
            while !path.is_char_boundary(end) {
                end -= 1;
            }
            path.truncate(end);
        }
        let record = OmittedEntry {
            path,
            reason,
            path_truncated,
            entry_type: if kind.is_symlink() {
                "symlink"
            } else if kind.is_dir() {
                "directory"
            } else if kind.is_file() {
                "file"
            } else {
                "other"
            },
        };
        // Keep the first bounded examples lexically, independent of read_dir order.
        let index = self.examples.partition_point(|item| {
            (
                item.path.as_str(),
                item.reason,
                item.entry_type,
                item.path_truncated,
            ) <= (
                record.path.as_str(),
                record.reason,
                record.entry_type,
                record.path_truncated,
            )
        });
        if index < EXAMPLE_LIMIT {
            self.examples.insert(index, record);
            self.examples.truncate(EXAMPLE_LIMIT);
        }
        self.examples_truncated = self.total > self.examples.len();
        Ok(())
    }
}

struct Observer<'a> {
    report: Option<&'a mut OmissionReport>,
    redact: bool,
}
impl Observer<'_> {
    fn record(
        &mut self,
        root: &Path,
        path: &Path,
        reason: &'static str,
        kind: fs::FileType,
    ) -> Result<(), KedvioError> {
        if let Some(report) = &mut self.report {
            report.record(root, path, reason, kind, self.redact)?;
        }
        Ok(())
    }
}

/// Most text one pack or map holds in memory. Far beyond any model's context, but it stops a
/// small archive of hard links to one file from filling memory.
const MAX_HELD_BYTES: usize = if cfg!(test) { 4 << 20 } else { 256 << 20 };

pub(super) fn collect_selected(
    root: &Path,
    output: Option<&Path>,
    max_size: u64,
    selection: &super::selection::Selection,
    report: Option<&mut OmissionReport>,
    redact: bool,
) -> Result<Vec<PackedFile>, KedvioError> {
    collect_filtered(
        root,
        output,
        max_size,
        false,
        None,
        Some(selection),
        Observer { report, redact },
    )
}

pub(crate) fn collect_sources(root: &Path, max_size: u64) -> Result<Vec<PackedFile>, KedvioError> {
    collect_filtered(
        root,
        None,
        max_size,
        true,
        None,
        None,
        Observer {
            report: None,
            redact: true,
        },
    )
}

pub(crate) fn collect_sources_bounded(
    root: &Path,
    max_size: u64,
    aggregate: usize,
    entries: usize,
) -> Result<Vec<PackedFile>, KedvioError> {
    collect_filtered(
        root,
        None,
        max_size,
        true,
        Some((aggregate, entries)),
        None,
        Observer {
            report: None,
            redact: true,
        },
    )
}

fn collect_filtered(
    root: &Path,
    output: Option<&Path>,
    max_size: u64,
    sources_only: bool,
    limits: Option<(usize, usize)>,
    selection: Option<&super::selection::Selection>,
    mut observer: Observer<'_>,
) -> Result<Vec<PackedFile>, KedvioError> {
    let mut defaults = GitignoreBuilder::new(root);
    for rule in [
        "target/",
        "node_modules/",
        "dist/",
        "build/",
        ".DS_Store",
        ".venv/",
        "__pycache__/",
    ] {
        defaults
            .add_line(None, rule)
            .map_err(|e| KedvioError::Other(e.to_string()))?;
    }
    let defaults = defaults
        .build()
        .map_err(|e| KedvioError::Other(e.to_string()))?;
    let mut builder = WalkBuilder::new(root);
    builder
        .hidden(false)
        .parents(false)
        .git_global(false)
        .git_exclude(false)
        .require_git(false)
        .follow_links(false)
        .add_custom_ignore_filename(".kedvioignore");
    let mut matcher = builder
        .build_matchers()
        .into_iter()
        .next()
        .ok_or_else(|| KedvioError::Other("Workspace matcher missing".into()))?;
    let mut pending = vec![root.to_path_buf()];
    let mut files = Vec::new();
    let mut visited = 0usize;
    let mut aggregate = 0usize;
    let mut held = 0usize;
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory)? {
            let entry = entry?;
            visited = visited.saturating_add(1);
            if limits.is_some_and(|(_, entries)| visited > entries) {
                return Err(KedvioError::Other("Workspace entry limit exceeded".into()));
            }
            let path = entry.path();
            let kind = entry.file_type()?;
            let hard_reason = if entry.file_name().eq_ignore_ascii_case(".git") {
                Some("git_metadata")
            } else if kind.is_symlink() {
                Some("symlink")
            } else if output.is_some_and(|output| is_output(&path, output)) {
                Some("output_destination")
            } else if !kind.is_file() && !kind.is_dir() {
                Some("unsupported_entry")
            } else {
                None
            };
            if let Some(reason) = hard_reason {
                observer.record(root, &path, reason, kind)?;
                continue;
            }
            let rel = path
                .strip_prefix(root)
                .map_err(|e| KedvioError::Other(e.to_string()))?;
            let (matched, error) = matcher.matched_with_errors(rel, kind.is_dir());
            if let Some(error) = error {
                return Err(KedvioError::Other(format!(
                    "Invalid workspace ignore rules: {error}"
                )));
            }
            let ignore_reason = if matched.is_ignore() {
                Some("workspace_ignore")
            } else if !matched.is_whitelist()
                && defaults
                    .matched_path_or_any_parents(rel, kind.is_dir())
                    .is_ignore()
            {
                Some("default_ignore")
            } else {
                None
            };
            if let Some(reason) = ignore_reason {
                observer.record(root, &path, reason, kind)?;
                continue;
            }
            if kind.is_dir() {
                if holds_linked_worktree(&path) {
                    observer.record(root, &path, "linked_worktree", kind)?;
                } else {
                    pending.push(path);
                }
                continue;
            }
            if let Some(reason) = selection.and_then(|selection| selection.omission_reason(rel)) {
                observer.record(root, &path, reason, kind)?;
                continue;
            }
            if sources_only
                && crate::commands::outline::SourceLanguage::from_path(&path)
                    == crate::commands::outline::SourceLanguage::Generic
            {
                continue;
            }
            let rel_path = rel
                .components()
                .map(|component| {
                    component
                        .as_os_str()
                        .to_str()
                        .ok_or_else(|| KedvioError::NonUtf8 { path: path.clone() })
                })
                .collect::<Result<Vec<_>, _>>()?
                .join("/");
            if is_binary_extension(&path) {
                observer.record(root, &path, "binary_extension", kind)?;
                continue;
            }
            let meta = fs::metadata(&path)?;
            if meta.len() > max_size {
                observer.record(root, &path, "max_file_size", kind)?;
                files.push(PackedFile {
                    rel_path,
                    content: format!("[Kedvio: Skipped oversized file (size > {max_size} bytes)]"),
                    mode: FileMode::Skipped,
                });
                continue;
            }
            if limits
                .is_some_and(|(maximum, _)| meta.len() > maximum.saturating_sub(aggregate) as u64)
            {
                return Err(KedvioError::Other(
                    "Workspace aggregate limit exceeded".into(),
                ));
            }
            let mut bytes = Vec::new();
            fs::File::open(&path)?
                .take(max_size.saturating_add(1))
                .read_to_end(&mut bytes)?;
            aggregate = aggregate.saturating_add(bytes.len());
            if limits.is_some_and(|(maximum, _)| aggregate > maximum) {
                return Err(KedvioError::Other(
                    "Workspace aggregate limit exceeded".into(),
                ));
            }
            if bytes.len() as u64 > max_size {
                observer.record(root, &path, "max_file_size", kind)?;
                files.push(PackedFile {
                    rel_path,
                    content: format!("[Kedvio: Skipped oversized file (size > {max_size} bytes)]"),
                    mode: FileMode::Skipped,
                });
                continue;
            }
            if bytes.contains(&0) {
                observer.record(root, &path, "binary_content", kind)?;
                continue;
            }
            let Ok(content) = String::from_utf8(bytes) else {
                observer.record(root, &path, "invalid_utf8", kind)?;
                continue;
            };
            held = held.saturating_add(content.len());
            if held > MAX_HELD_BYTES {
                return Err(KedvioError::Other(format!(
                    "{} holds more than {} MB of text. Choose a smaller folder, or leave files out with .kedvioignore",
                    root.display(),
                    MAX_HELD_BYTES >> 20
                )));
            }
            files.push(PackedFile {
                rel_path,
                content,
                mode: FileMode::Full,
            });
        }
    }
    files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    Ok(files)
}

/// Anything other than a readable regular `.git` file leaves the directory included.
fn holds_linked_worktree(directory: &Path) -> bool {
    let git_file = directory.join(".git");
    if !fs::symlink_metadata(&git_file).is_ok_and(|meta| meta.is_file()) {
        return false;
    }
    let mut bytes = Vec::new();
    fs::File::open(&git_file)
        .and_then(|file| file.take(GIT_FILE_BYTES as u64 + 1).read_to_end(&mut bytes))
        .is_ok()
        && is_linked_worktree(&bytes)
}

pub(crate) fn is_binary_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "png"
                    | "jpg"
                    | "jpeg"
                    | "gif"
                    | "webp"
                    | "avif"
                    | "ico"
                    | "pdf"
                    | "wasm"
                    | "so"
                    | "dylib"
                    | "dll"
                    | "exe"
                    | "o"
                    | "a"
                    | "zip"
                    | "gz"
                    | "tar"
                    | "bz2"
                    | "xz"
                    | "7z"
                    | "rar"
                    | "woff"
                    | "woff2"
                    | "ttf"
                    | "otf"
                    | "mp3"
                    | "mp4"
                    | "mov"
                    | "wav"
            )
        })
}

/// Whether `path` is the file being written. Most Macs treat `Bundle.xml` and `bundle.xml` as one.
fn is_output(path: &Path, output: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    if path == output {
        return true;
    }
    let same_name = matches!((path.file_name(), output.file_name()), (Some(a), Some(b)) if a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase());
    same_name
        && matches!(
            (fs::symlink_metadata(path), fs::symlink_metadata(output)),
            (Ok(a), Ok(b)) if a.ino() == b.ino() && a.dev() == b.dev()
        )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod held_bytes_tests {
    use super::*;

    #[test]
    fn hard_links_to_one_file_cannot_fill_memory() {
        let root = tempfile::tempdir().unwrap();
        let first = root.path().join("a0.py");
        fs::write(&first, "x = 1\n".repeat(150_000)).unwrap();
        for index in 1..4 {
            fs::hard_link(&first, root.path().join(format!("a{index}.py"))).unwrap();
        }
        assert_eq!(collect_sources(root.path(), 1 << 20).unwrap().len(), 4);
        fs::hard_link(&first, root.path().join("a4.py")).unwrap();
        let error = collect_sources(root.path(), 1 << 20).err().unwrap();
        assert!(error.to_string().contains("smaller folder"), "{error}");
    }
}
