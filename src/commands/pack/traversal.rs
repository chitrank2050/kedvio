//! Workspace-local ignore matching and bounded text discovery.
use super::{FileMode, PackedFile};
use crate::core::error::KedvioError;
use ignore::{WalkBuilder, gitignore::GitignoreBuilder};
use std::{fs, io::Read, path::Path};

pub(super) fn collect_selected(
    root: &Path,
    output: Option<&Path>,
    max_size: u64,
    selection: &super::selection::Selection,
) -> Result<Vec<PackedFile>, KedvioError> {
    collect_filtered(root, output, max_size, false, None, Some(selection))
}

pub(crate) fn collect_sources(root: &Path, max_size: u64) -> Result<Vec<PackedFile>, KedvioError> {
    collect_filtered(root, None, max_size, true, None, None)
}

pub(crate) fn collect_sources_bounded(
    root: &Path,
    max_size: u64,
    aggregate: usize,
    entries: usize,
) -> Result<Vec<PackedFile>, KedvioError> {
    collect_filtered(root, None, max_size, true, Some((aggregate, entries)), None)
}

fn collect_filtered(
    root: &Path,
    output: Option<&Path>,
    max_size: u64,
    sources_only: bool,
    limits: Option<(usize, usize)>,
    selection: Option<&super::selection::Selection>,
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
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory)? {
            let entry = entry?;
            visited = visited.saturating_add(1);
            if limits.is_some_and(|(_, entries)| visited > entries) {
                return Err(KedvioError::Other("Workspace entry limit exceeded".into()));
            }
            let path = entry.path();
            let kind = entry.file_type()?;
            if entry.file_name() == ".git" || kind.is_symlink() || Some(path.as_path()) == output {
                continue;
            }
            if !kind.is_file() && !kind.is_dir() {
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
            if matched.is_ignore()
                || (!matched.is_whitelist()
                    && defaults
                        .matched_path_or_any_parents(rel, kind.is_dir())
                        .is_ignore())
            {
                continue;
            }
            if kind.is_dir() {
                pending.push(path);
                continue;
            }
            if selection.is_some_and(|selection| !selection.allows(rel)) {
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
                continue;
            }
            let meta = fs::metadata(&path)?;
            if meta.len() > max_size {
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
                files.push(PackedFile {
                    rel_path,
                    content: format!("[Kedvio: Skipped oversized file (size > {max_size} bytes)]"),
                    mode: FileMode::Skipped,
                });
                continue;
            }
            if bytes.contains(&0) {
                continue;
            }
            let Ok(content) = String::from_utf8(bytes) else {
                continue;
            };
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
