//! Deterministic instruction sequencing and formatting for agent instruction files.
//!
//! Enforces canonical placement and ordering of Kedvio-managed blocks in `AGENTS.md`
//! and `CLAUDE.md` to maximize prompt cache hit rates across client invocations.

/// Canonical beginning marker for Kedvio-managed instruction blocks.
pub const MANAGED_BEGIN: &str = "<!-- BEGIN KEDVIO MANAGED -->";

/// Canonical closing marker for Kedvio-managed instruction blocks.
pub const MANAGED_END: &str = "<!-- END KEDVIO MANAGED -->";

/// Prefix matching accepted variants of the beginning marker.
pub const MANAGED_BEGIN_PREFIX: &str = "<!-- BEGIN KEDVIO MANAGED";

/// Prefix matching accepted variants of the ending marker.
pub const MANAGED_END_PREFIX: &str = "<!-- END KEDVIO MANAGED";

/// A managed block's byte range in a file and its body with any nested managed markers removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagedBlock {
    /// Byte offset of the outermost begin marker.
    pub start: usize,
    /// Byte offset just past the outermost end marker.
    pub end: usize,
    /// Trimmed body, without nested managed markers.
    pub body: String,
}

/// Locates every top-level managed block, treating managed markers nested inside a block as
/// part of that block. Returns `None` when markers are unbalanced or unterminated.
///
/// Accepts canonical markers as well as legacy or tagged variations:
/// - `<!-- BEGIN KEDVIO MANAGED -->`
/// - `<!-- BEGIN KEDVIO MANAGED BLOCK -->`
/// - `<!-- BEGIN KEDVIO MANAGED: <tool> -->`
pub fn find_managed_blocks(content: &str) -> Option<Vec<ManagedBlock>> {
    let mut blocks = Vec::new();
    let mut depth = 0usize;
    let mut block_start = 0;
    let mut cursor = 0;
    loop {
        let begin = content[cursor..].find(MANAGED_BEGIN_PREFIX);
        let end = content[cursor..].find(MANAGED_END_PREFIX);
        let (offset, is_begin) = match (begin, end) {
            (None, None) => break,
            (Some(b), Some(e)) if b < e => (b, true),
            (Some(b), None) => (b, true),
            (_, Some(e)) => (e, false),
        };
        let marker = cursor + offset;
        let close = marker + content[marker..].find("-->")? + 3;
        if is_begin {
            if depth == 0 {
                block_start = marker;
            }
            depth += 1;
        } else {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                let inner = &content[block_start..close];
                blocks.push(ManagedBlock {
                    start: block_start,
                    end: close,
                    body: tidy(&remove_managed_markers(inner)),
                });
            }
        }
        cursor = close;
    }
    (depth == 0).then_some(blocks)
}

fn remove_managed_markers(text: &str) -> String {
    let mut result = text.to_string();
    for prefix in [MANAGED_BEGIN_PREFIX, MANAGED_END_PREFIX] {
        while let Some(start) = result.find(prefix) {
            let Some(close) = result[start..].find("-->") else {
                break;
            };
            result.replace_range(start..start + close + 3, "");
        }
    }
    result
}

/// Trims a body and collapses runs of blank lines left behind by removed sections.
fn tidy(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut blank_run = 0;
    for line in text.trim().lines() {
        if line.trim().is_empty() {
            blank_run += 1;
            if blank_run > 1 {
                continue;
            }
            result.push('\n');
        } else {
            blank_run = 0;
            result.push_str(line);
            result.push('\n');
        }
    }
    result.trim().to_string()
}

/// Locates the first managed instruction block within text, returning `(start_idx, end_idx, body)`.
pub fn find_managed_block(content: &str) -> Option<(usize, usize, String)> {
    find_managed_blocks(content)?
        .into_iter()
        .next()
        .map(|block| (block.start, block.end, block.body))
}

/// Reads the inner content of a managed instruction block, if present.
pub fn read_managed_instructions(content: &str) -> Option<String> {
    find_managed_block(content).map(|(_, _, body)| body)
}

/// Reads every managed block as one body, so doubled or nested blocks are edited together.
pub fn read_all_managed_instructions(content: &str) -> Option<String> {
    let blocks = find_managed_blocks(content)?;
    if blocks.is_empty() {
        return None;
    }
    let bodies: Vec<&str> = blocks.iter().map(|block| block.body.as_str()).collect();
    Some(tidy(&bodies.join("\n\n")))
}

/// Strips every managed instruction block and the newlines added with it. All other bytes stay.
pub fn strip_managed_block(content: &str) -> String {
    let mut result = content.to_string();
    for block in find_managed_blocks(content).iter().flatten().rev() {
        result = cut(&result, block.start, block.end);
    }
    result
}

/// Adds `block` at the end of `content`, as [`cut`] expects it.
pub(crate) fn append(content: &str, block: &str) -> String {
    let separator = if content.is_empty() { "" } else { "\n" };
    format!("{content}{separator}{block}\n")
}

/// Removes the block at `start..end` with the newlines Kedvio added around it: one on each side
/// at the end of the file, or two after it when text follows.
pub(crate) fn cut(content: &str, start: usize, end: usize) -> String {
    let (mut before, mut after) = (&content[..start], &content[end..]);
    let newline = |text: &str| {
        ["\r\n", "\n"]
            .into_iter()
            .find(|newline| text.starts_with(newline))
            .map_or(0, str::len)
    };
    after = &after[newline(after)..];
    if after.is_empty() {
        before = before.strip_suffix('\n').unwrap_or(before);
        // An editor may have changed the line endings of the whole file.
        if content[end..].starts_with('\r') {
            before = before.strip_suffix('\r').unwrap_or(before);
        }
    } else {
        after = &after[newline(after)..];
    }
    format!("{before}{after}")
}

/// Inserts or replaces a managed instruction block with canonical prompt-cache-aligned ordering.
///
/// If a managed block already exists in `existing_content`, it is updated **in-place** to preserve
/// exact prefix byte alignment. If no managed block exists, it is placed deterministically:
/// - After a top-level `# Title` heading and introductory preamble (if present).
/// - At the top of the file otherwise.
///
/// Every byte outside the block stays, so [`strip_managed_block`] restores the file exactly.
pub fn insert_or_update_managed_instructions(existing_content: &str, body: &str) -> String {
    let clean_body = body.trim();
    let managed_block = format!("{MANAGED_BEGIN}\n{clean_body}\n{MANAGED_END}");

    // 1. If an existing managed block is present, update in-place and drop any others
    let blocks = find_managed_blocks(existing_content).unwrap_or_default();
    if let Some((first, others)) = blocks.split_first() {
        let mut result = existing_content.to_string();
        for block in others.iter().rev() {
            result = cut(&result, block.start, block.end);
        }
        result.replace_range(first.start..first.end, &managed_block);
        return result;
    }

    // 2. No managed block exists yet: place it after the heading, or at the top for maximum
    // prefix cache stability
    let position = find_canonical_header_insertion_point(existing_content).unwrap_or(0);
    let (before, after) = existing_content.split_at(position);
    if after.is_empty() {
        append(before, &managed_block)
    } else {
        format!("{before}{managed_block}\n\n{after}")
    }
}

/// Identifies the insertion point immediately following an initial `# Title` section.
fn find_canonical_header_insertion_point(content: &str) -> Option<usize> {
    let mut seen_h1 = false;
    let mut byte_offset = 0;

    for line in content.split_inclusive('\n') {
        let trimmed = line.trim();
        // The next heading (## or #) ends the section
        if seen_h1 && trimmed.starts_with('#') {
            return Some(byte_offset);
        }
        seen_h1 |= trimmed.starts_with("# ");
        byte_offset += line.len();
    }

    seen_h1.then_some(byte_offset)
}

/// Reads a tool's named section, accepting an unchanged legacy body when supplied.
pub fn tool_instructions(body: &str, tool: &str, legacy: Option<&str>) -> Option<String> {
    let begin = format!("<!-- BEGIN KEDVIO TOOL {tool} -->");
    let end = format!("<!-- END KEDVIO TOOL {tool} -->");
    if let Some(start) = body.find(&begin) {
        let tail = &body[start + begin.len()..];
        return tail.find(&end).map(|stop| tail[..stop].trim().to_string());
    }
    let remainder = legacy_remainder(body);
    legacy
        .filter(|expected| remainder.trim() == expected.trim())
        .map(|_| remainder.trim().to_string())
}

fn legacy_remainder(body: &str) -> String {
    let mut remaining = body.to_string();
    while let Some(start) = remaining.find("<!-- BEGIN KEDVIO TOOL ") {
        let Some(marker_end) = remaining[start..].find(" -->") else {
            break;
        };
        let tool = &remaining[start + "<!-- BEGIN KEDVIO TOOL ".len()..start + marker_end];
        let end = format!("<!-- END KEDVIO TOOL {tool} -->");
        let Some(stop) = remaining[start + marker_end + 4..].find(&end) else {
            break;
        };
        let stop = start + marker_end + 4 + stop + end.len();
        remaining.replace_range(start..stop, &" ".repeat(stop - start));
    }
    remaining
}

/// Updates one tool section without replacing unrelated or customized legacy guidance.
///
/// Unchanged named sections and unchanged legacy guidance (loose text that is the whole body
/// outside named sections) fold into one named section, so repeated enables cannot double it
/// and a removal leaves none behind. A customized named section is preserved with an error.
pub fn update_tool_instructions(
    body: &str,
    tool: &str,
    expected: &str,
    remove: bool,
) -> Result<String, crate::core::error::KedvioError> {
    use crate::core::error::KedvioError;
    let begin = format!("<!-- BEGIN KEDVIO TOOL {tool} -->");
    let end = format!("<!-- END KEDVIO TOOL {tool} -->");
    let expected = expected.trim();

    let mut sections = Vec::new();
    let mut cursor = 0;
    while let Some(offset) = body[cursor..].find(&begin) {
        let start = cursor + offset;
        let inner_start = start + begin.len();
        let stop = body[inner_start..]
            .find(&end)
            .map(|stop| inner_start + stop)
            .ok_or_else(|| {
                KedvioError::Other(
                    "Malformed tool guidance; preserved existing instructions".into(),
                )
            })?;
        if body[inner_start..stop].contains(&begin) {
            return Err(KedvioError::Other(
                "Ambiguous tool guidance; preserved existing instructions".into(),
            ));
        }
        if body[inner_start..stop].trim() != expected {
            return Err(KedvioError::Other(
                "Customized tool guidance; preserved existing instructions".into(),
            ));
        }
        sections.push(start..stop + end.len());
        cursor = stop + end.len();
    }
    if body.matches(&end).count() != sections.len() {
        return Err(KedvioError::Other(
            "Malformed tool guidance; preserved existing instructions".into(),
        ));
    }

    let mut result = body.to_string();
    for range in sections.iter().rev() {
        result.replace_range(range.clone(), "");
    }
    // Adopt loose legacy guidance only when it is all that remains outside named sections, so
    // matching text inside a user's own wording stays theirs.
    let mut loose_copies = 0;
    let remainder = legacy_remainder(&result);
    if !expected.is_empty() && remainder.trim() == expected {
        if let Some(start) = remainder.find(expected) {
            result.replace_range(start..start + expected.len(), "");
            loose_copies = 1;
        }
    }

    if sections.is_empty() && loose_copies == 0 && remove {
        return Ok(body.to_string());
    }
    if !remove && sections.len() == 1 && loose_copies == 0 {
        return Ok(body.to_string());
    }
    let mut result = tidy(&result);
    if !remove {
        if !result.is_empty() {
            result.push_str("\n\n");
        }
        result.push_str(&format!("{begin}\n{expected}\n{end}"));
    }
    Ok(result)
}

/// Writes the managed block to an instructions file. A file that exists but cannot be read is
/// an error, never an empty file, so the user's text is not overwritten.
pub(super) fn write_managed_file(
    path: &std::path::Path,
    body: &str,
) -> Result<(), crate::core::error::KedvioError> {
    let existing = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error.into()),
    };
    let content = insert_or_update_managed_instructions(&existing, body);
    Ok(crate::config::atomic_write(path, content.as_bytes())?)
}

/// Removes the managed block from an instructions file, and the file too when nothing else is
/// left in it. A symbolic link belongs to the user, so its target is emptied instead.
/// A file without the block is not touched, even when it is blank.
pub(super) fn remove_managed_file(
    path: &std::path::Path,
) -> Result<(), crate::core::error::KedvioError> {
    if !path.exists() {
        return Ok(());
    }
    let existing = std::fs::read_to_string(path)?;
    let stripped = strip_managed_block(&existing);
    if stripped == existing {
        return Ok(());
    }
    if stripped.trim().is_empty() && !path.is_symlink() {
        std::fs::remove_file(path)?;
    } else {
        crate::config::atomic_write(path, stripped.as_bytes())?;
    }
    Ok(())
}

pub(super) fn edit_tool_file(
    path: &std::path::Path,
    tool: &str,
    expected: &str,
    remove: bool,
) -> Result<(), crate::core::error::KedvioError> {
    let backup = path.with_extension("md.kedvio-backup");
    let resolved = super::context7_guidance::resolved(path);
    let named = path;
    // Adding guidance through a link stays refused; removing it edits the linked file.
    let path = if remove { &resolved } else { path };
    let previous = super::context7_guidance::read(path)?;
    let existing = previous.as_deref().unwrap_or_default();
    let blocks = find_managed_blocks(existing).ok_or_else(|| {
        crate::core::error::KedvioError::Other(
            "Incomplete managed guidance block; preserved existing instructions".into(),
        )
    })?;
    let body = read_all_managed_instructions(existing).unwrap_or_default();
    let updated = update_tool_instructions(&body, tool, expected, remove)?;
    let nested = blocks.iter().any(|block| {
        existing[block.start + MANAGED_BEGIN_PREFIX.len()..block.end].contains(MANAGED_BEGIN_PREFIX)
    });
    if blocks.len() <= 1 && !nested && body == updated {
        return Ok(());
    }
    let content = if updated.trim().is_empty() {
        strip_managed_block(existing)
    } else {
        insert_or_update_managed_instructions(existing, &updated)
    };
    if content == existing {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    super::context7_guidance::write_verified(path, &content, previous.as_deref(), &backup)?;
    super::context7_guidance::remove_if_empty(named);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_find_and_read_managed_block() {
        let content = "# Header\n\n<!-- BEGIN KEDVIO MANAGED -->\nRule 1\nRule 2\n<!-- END KEDVIO MANAGED -->\n\n## Next";
        let body = read_managed_instructions(content);
        assert_eq!(body.as_deref(), Some("Rule 1\nRule 2"));
    }

    #[test]
    fn test_strip_managed_block() {
        let content = "# Header\n\n<!-- BEGIN KEDVIO MANAGED -->\nRule 1\n<!-- END KEDVIO MANAGED -->\n\n## Next\nContent";
        let stripped = strip_managed_block(content);
        assert_eq!(stripped, "# Header\n\n## Next\nContent");
    }

    #[test]
    fn test_in_place_update_preserves_position() {
        let original = "# Title\n\nIntro.\n\n<!-- BEGIN KEDVIO MANAGED -->\nOld rules\n<!-- END KEDVIO MANAGED -->\n\n## Section 2\nDetails.";
        let updated = insert_or_update_managed_instructions(original, "New rules");
        assert_eq!(
            updated,
            "# Title\n\nIntro.\n\n<!-- BEGIN KEDVIO MANAGED -->\nNew rules\n<!-- END KEDVIO MANAGED -->\n\n## Section 2\nDetails."
        );
    }

    #[test]
    fn test_canonical_placement_after_header() {
        let original = "# Title\n\nIntro text.\n\n## Section 1\nDetails.";
        let updated = insert_or_update_managed_instructions(original, "Managed rules");
        let expected = "# Title\n\nIntro text.\n\n<!-- BEGIN KEDVIO MANAGED -->\nManaged rules\n<!-- END KEDVIO MANAGED -->\n\n## Section 1\nDetails.";
        assert_eq!(updated, expected);
    }

    #[test]
    fn test_empty_content_placement() {
        let updated = insert_or_update_managed_instructions("", "Managed rules");
        assert_eq!(
            updated,
            "<!-- BEGIN KEDVIO MANAGED -->\nManaged rules\n<!-- END KEDVIO MANAGED -->\n"
        );
    }

    #[test]
    fn removing_a_block_restores_the_exact_file() {
        for original in [
            "",
            "\n",
            "text",
            "text\n",
            "text\n\n\n",
            "text\r\n",
            "\n\n  indented\n",
            "# Title",
            "# Title\n",
            "# Title\n## Next",
            "# Title\n\n\n\nIntro.\n\n\n  ## Next\n    code\n\n",
            "# Title\r\n\r\nIntro.\r\n\r\n\r\n  ## Next\r\n    code",
        ] {
            let once = insert_or_update_managed_instructions(original, "Rules");
            let twice = insert_or_update_managed_instructions(&once, "Other rules");
            assert_eq!(strip_managed_block(&once), original);
            assert_eq!(strip_managed_block(&twice), original);
            assert!(once.contains("\n<!-- BEGIN") || once.starts_with("<!-- BEGIN"));
            assert!(once.contains("MANAGED -->\n"), "{once:?}");
        }
    }
}
