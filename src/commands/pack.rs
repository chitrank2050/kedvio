//! Deterministic workspace bundles with targeted redaction and estimated budgets.

mod redaction;
mod selection;
pub use selection::PackSelection;
pub(crate) mod linked_worktree;
pub(crate) mod traversal;

use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
pub use redaction::{redact_credentials, redact_source_credentials};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Serialization format for a context bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum PackFormat {
    /// XML with escaped file paths and text.
    Xml,
    /// Markdown with collision-safe fenced blocks.
    Markdown,
    /// JSON array of file records.
    Json,
}

/// Options for a transient workspace packing operation.
#[derive(Debug, Clone)]
pub struct PackOptions {
    /// Workspace directory.
    pub dir: PathBuf,
    /// Destination, or stdout when absent.
    pub output: Option<PathBuf>,
    /// Maximum estimated tokens in the final serialized document.
    pub max_tokens: Option<usize>,
    /// Output serialization.
    pub format: PackFormat,
    /// Maximum bytes read from any individual file.
    pub max_file_size: u64,
    /// Disable credential masking.
    pub no_redact: bool,
}

/// Representation of one workspace file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileMode {
    /// Full source, with optional credential masking.
    Full,
    /// Lexical declaration skeleton.
    Outline,
    /// Marker for an oversized file.
    Skipped,
}

/// One normalized workspace record.
#[derive(Debug, Clone)]
pub struct PackedFile {
    /// Workspace-relative path with slash separators.
    pub rel_path: String,
    /// Full source, skeleton or skip marker.
    pub content: String,
    /// How the file is represented.
    pub mode: FileMode,
}

/// Estimates tokens as ceil(UTF-8 bytes / 4); this is not model tokenizer parity.
#[must_use]
pub fn estimate_tokens(text: &str) -> usize {
    text.len().div_ceil(4)
}

/// Packs explicitly selected files through the existing redaction and budget contract.
pub fn run_selected(
    _paths: &KedvioPaths,
    options: PackOptions,
    selection: &PackSelection,
) -> Result<(), KedvioError> {
    let bundle = build_bundle_selected(&options, selection)?;
    if let Some(dest) = &options.output {
        write_atomic(dest, &bundle)?;
    } else {
        let mut stdout = std::io::stdout().lock();
        stdout.write_all(crate::core::terminal::for_stdout(&bundle).as_bytes())?;
        stdout.flush()?;
    }
    Ok(())
}

/// Collects, redacts, compacts and serializes without writing output.
pub fn build_bundle(options: &PackOptions) -> Result<String, KedvioError> {
    build_bundle_selected(options, &PackSelection::default())
}

/// Builds a deterministic bundle narrowed by explicit patterns and a local Git commit.
pub fn build_bundle_selected(
    options: &PackOptions,
    selection: &PackSelection,
) -> Result<String, KedvioError> {
    prepare_selected(options, selection).map(|(bundle, _)| bundle)
}

/// Explains selected representations and bounded omission examples without source bodies.
/// Ignored directories remain opaque; counts do not enumerate their descendants.
/// Budget validation uses the complete source bundle, not this metadata document.
pub fn explain_selected(
    options: &PackOptions,
    selection: &PackSelection,
) -> Result<String, KedvioError> {
    let mut omissions = traversal::OmissionReport::default();
    let (bundle, files) = prepare_with_report(options, selection, Some(&mut omissions))?;
    let records: Vec<_> = files
        .iter()
        .map(|file| {
            serde_json::json!({
                "path": file.rel_path, "mode": file.mode, "content_bytes": file.content.len(),
                "estimated_content_tokens": estimate_tokens(&file.content)
            })
        })
        .collect();
    Ok(serde_json::to_string_pretty(&serde_json::json!({
        "schema": 1, "kind": "pack_selection", "estimated_bundle_tokens": estimate_tokens(&bundle),
        "serialized_bundle_bytes": bundle.len(), "max_tokens": options.max_tokens,
        "estimator": "ceil_utf8_bytes_div_4", "files": records,
        "selection": {"include": selection.include, "exclude": selection.exclude, "changed_since": selection.changed_since},
        "omissions": omissions,
        "coverage": "Counts cover encountered omitted entries and skipped file contents; ignored directories and symlinks are opaque boundaries, not enumerated descendants. Examples are limited to 100 paths of at most 512 UTF-8 bytes; selected outline records may omit bodies."
    }))? + "\n")
}

fn prepare_selected(
    options: &PackOptions,
    selection: &PackSelection,
) -> Result<(String, Vec<PackedFile>), KedvioError> {
    prepare_with_report(options, selection, None)
}

fn prepare_with_report(
    options: &PackOptions,
    selection: &PackSelection,
    report: Option<&mut traversal::OmissionReport>,
) -> Result<(String, Vec<PackedFile>), KedvioError> {
    let root = options.dir.canonicalize().map_err(|error| {
        KedvioError::Other(format!("Cannot open '{}': {error}", options.dir.display()))
    })?;
    if !root.is_dir() {
        return Err(KedvioError::Other("Pack root must be a directory".into()));
    }
    if root
        .components()
        .any(|part| part.as_os_str().eq_ignore_ascii_case(".git"))
    {
        return Err(KedvioError::Other(
            "Kedvio never packs a .git folder. Choose the project folder instead".into(),
        ));
    }
    if options.max_file_size == 0 || options.max_tokens == Some(0) {
        return Err(KedvioError::Other(
            "Pack size and token limits must be positive".into(),
        ));
    }
    let output = options.output.as_deref().map(resolve_output).transpose()?;
    let selection = selection::Selection::build(&root, selection)?;
    let files = traversal::collect_selected(
        &root,
        output.as_deref(),
        options.max_file_size,
        &selection,
        report,
        !options.no_redact,
    )?;
    finish_bundle(
        files,
        options.max_tokens,
        options.format,
        !options.no_redact,
    )
}

/// Builds a bundle from already scoped records without filesystem access.
pub(crate) fn build_from_files(
    files: Vec<PackedFile>,
    max_tokens: Option<usize>,
    format: PackFormat,
    redact: bool,
) -> Result<String, KedvioError> {
    finish_bundle(files, max_tokens, format, redact).map(|(bundle, _)| bundle)
}

/// Applies source-aware or configuration-oriented screening for a workspace file.
pub fn redact_file_content(path: &str, content: &str) -> Result<String, KedvioError> {
    if super::outline::SourceLanguage::from_path(Path::new(path))
        == super::outline::SourceLanguage::Generic
    {
        redact_credentials(content)
    } else {
        redact_source_credentials(content)
    }
}

fn finish_bundle(
    mut files: Vec<PackedFile>,
    max_tokens: Option<usize>,
    format: PackFormat,
    redact: bool,
) -> Result<(String, Vec<PackedFile>), KedvioError> {
    if redact {
        for file in &mut files {
            file.content = redact_file_content(&file.rel_path, &file.content)?;
            file.rel_path = redact_credentials(&file.rel_path)?;
        }
    }
    let bundle = fit_budget(&mut files, max_tokens, format, redact)?;
    if redact {
        // Verify logical output values after compaction. Serializers escape these values;
        // matching raw XML entities or JSON backslashes would misread credential boundaries.
        for file in &files {
            if redact_file_content(&file.rel_path, &file.content)? != file.content
                || redact_credentials(&file.rel_path)? != file.rel_path
            {
                return Err(KedvioError::Other(
                    "Credential verification failed for bundle values".into(),
                ));
            }
        }
    }
    Ok((bundle, files))
}

fn fit_budget(
    files: &mut [PackedFile],
    budget: Option<usize>,
    format: PackFormat,
    redact: bool,
) -> Result<String, KedvioError> {
    let bundle = serialize_bundle(files, format)?;
    let Some(limit) = budget else {
        return Ok(bundle);
    };
    if estimate_tokens(&bundle) <= limit {
        return Ok(bundle);
    }
    let mut candidates: Vec<_> = files
        .iter()
        .enumerate()
        .filter_map(|(i, f)| {
            let language = super::outline::SourceLanguage::from_path(Path::new(&f.rel_path));
            (f.mode == FileMode::Full && language != super::outline::SourceLanguage::Generic)
                .then_some(i)
        })
        .collect();
    candidates.sort_by(|&a, &b| {
        is_entrypoint(&files[a].rel_path)
            .cmp(&is_entrypoint(&files[b].rel_path))
            .then_with(|| files[b].content.len().cmp(&files[a].content.len()))
            .then_with(|| files[a].rel_path.cmp(&files[b].rel_path))
    });
    let mut reductions = Vec::new();
    for i in candidates {
        let outline = super::outline::extract_outline(&files[i].rel_path, &files[i].content);
        if outline.symbols.is_empty() {
            continue;
        }
        let skeleton = outline.render_text();
        let skeleton = if redact {
            redact_source_credentials(&skeleton)?
        } else {
            skeleton
        };
        if skeleton.len() >= files[i].content.len() {
            continue;
        }
        let full_size = serialize_bundle(&files[i..=i], format)?.len();
        let original = std::mem::replace(&mut files[i].content, skeleton);
        files[i].mode = FileMode::Outline;
        let outline_size = serialize_bundle(&files[i..=i], format)?.len();
        let skeleton = std::mem::replace(&mut files[i].content, original);
        files[i].mode = FileMode::Full;
        // Escaping overhead can reverse a byte saving; retain only actual document reductions.
        if let Some(saving) = full_size.checked_sub(outline_size).filter(|&n| n > 0) {
            reductions.push((i, skeleton, saving));
        }
    }
    // Every format writes files one after another, so a file's saving is the document's saving.
    let mut size = bundle.len();
    let fits = |size: usize| size.div_ceil(4) <= limit;
    let mut compacted = Vec::new();
    while !reductions.is_empty() {
        let needed = size.saturating_sub(limit.saturating_mul(4));
        // Avoid discarding a large body when a smaller reduction already suffices.
        // Equal savings retain the existing deterministic entrypoint/path ordering.
        let next = reductions
            .iter()
            .enumerate()
            .filter(|(_, (_, _, saving))| *saving >= needed)
            .min_by_key(|(position, (_, _, saving))| (*saving, *position))
            .map_or(0, |(position, _)| position);
        let (i, skeleton, saving) = reductions.remove(next);
        let original = std::mem::replace(&mut files[i].content, skeleton);
        files[i].mode = FileMode::Outline;
        size -= saving;
        compacted.push((i, original, saving));
        if fits(size) {
            // A late reduction can free space for earlier bodies. Restore in reverse
            // compaction order to preserve the existing entrypoint preference.
            for (index, original, saving) in compacted.into_iter().rev() {
                if fits(size + saving) {
                    files[index].content = original;
                    files[index].mode = FileMode::Full;
                    size += saving;
                }
            }
            let bundle = serialize_bundle(files, format)?;
            debug_assert_eq!(bundle.len(), size);
            return Ok(bundle);
        }
    }
    Err(KedvioError::TokenBudgetExceeded {
        budget: limit,
        estimated: size.div_ceil(4),
    })
}

fn is_entrypoint(path: &str) -> bool {
    matches!(
        Path::new(path).file_name().and_then(|s| s.to_str()),
        Some(
            "main.rs"
                | "lib.rs"
                | "main.py"
                | "__init__.py"
                | "index.ts"
                | "index.tsx"
                | "index.js"
                | "main.ts"
                | "main.js"
                | "main.swift"
        )
    )
}

/// Serializes normalized records; JSON token fields estimate individual contents.
pub fn serialize_bundle(files: &[PackedFile], format: PackFormat) -> Result<String, KedvioError> {
    match format {
        PackFormat::Json => {
            let records: Vec<_> = files.iter().map(|f| serde_json::json!({
                "path": f.rel_path, "mode": f.mode, "tokens": estimate_tokens(&f.content), "content": f.content,
            })).collect();
            Ok(serde_json::to_string_pretty(&records)? + "\n")
        }
        PackFormat::Xml => {
            let mut out = String::from("<context>\n");
            for f in files {
                out.push_str(&format!(
                    "<file path=\"{}\" mode=\"{}\">",
                    escape_xml(&f.rel_path)?
                        .replace('\n', "&#10;")
                        .replace('\t', "&#9;"),
                    mode_name(f.mode)
                ));
                out.push_str(&escape_xml(&f.content)?);
                out.push_str("</file>\n");
            }
            out.push_str("</context>\n");
            Ok(out)
        }
        PackFormat::Markdown => {
            let mut out = String::from("# Context Bundle\n\n");
            for f in files {
                let longest = f
                    .content
                    .split(|c| c != '`')
                    .map(str::len)
                    .max()
                    .unwrap_or(0);
                let fence = "`".repeat(3.max(longest + 1));
                // JSON quoting makes newline-containing paths unambiguous in headings.
                let label = serde_json::to_string(&f.rel_path)?;
                let ext = Path::new(&f.rel_path)
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                let ext = if ext.bytes().all(|b| b.is_ascii_alphanumeric()) {
                    ext
                } else {
                    ""
                };
                out.push_str(&format!(
                    "## File: {label} (mode: {})\n\n{fence}{ext}\n",
                    mode_name(f.mode)
                ));
                out.push_str(&f.content);
                if !f.content.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str(&format!("{fence}\n\n"));
            }
            Ok(out)
        }
    }
}

fn mode_name(mode: FileMode) -> &'static str {
    match mode {
        FileMode::Full => "full",
        FileMode::Outline => "outline",
        FileMode::Skipped => "skipped",
    }
}

fn escape_xml(text: &str) -> Result<String, KedvioError> {
    if text.chars().any(|c| !matches!(c as u32, 0x9 | 0xA | 0xD | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF)) {
        return Err(KedvioError::Other("Input contains characters unsupported by XML 1.0; use --format json".into()));
    }
    Ok(text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
        .replace('\r', "&#13;"))
}

fn resolve_output(dest: &Path) -> Result<PathBuf, KedvioError> {
    if fs::symlink_metadata(dest).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(KedvioError::Other(
            "Pack output must not be a symlink".into(),
        ));
    }
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = dest
        .file_name()
        .ok_or_else(|| KedvioError::Other("Pack output must name a file".into()))?;
    Ok(parent.canonicalize()?.join(name))
}

fn write_atomic(dest: &Path, content: &str) -> Result<(), KedvioError> {
    let dest = resolve_output(dest)?;
    let parent = dest
        .parent()
        .ok_or_else(|| KedvioError::Other("Output directory missing".into()))?;
    // Exclusive randomized files avoid clobbering another process or following a stale symlink.
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(content.as_bytes())?;
    temporary.as_file().sync_all()?;
    temporary
        .persist(&dest)
        .map_err(|e| KedvioError::Io(e.error))?;
    Ok(())
}
