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

/// Locates a managed instruction block within text, returning `(start_idx, end_idx, body)`.
///
/// Accepts canonical markers as well as legacy or tagged variations:
/// - `<!-- BEGIN KEDVIO MANAGED -->`
/// - `<!-- BEGIN KEDVIO MANAGED BLOCK -->`
/// - `<!-- BEGIN KEDVIO MANAGED: <tool> -->`
pub fn find_managed_block(content: &str) -> Option<(usize, usize, String)> {
    let start_marker = content.find(MANAGED_BEGIN_PREFIX)?;
    let start_closing = content[start_marker..].find("-->")?;
    let body_start = start_marker + start_closing + 3;

    let end_marker_rel = content[body_start..].find(MANAGED_END_PREFIX)?;
    let end_marker_abs = body_start + end_marker_rel;
    let end_closing = content[end_marker_abs..].find("-->")?;
    let block_end = end_marker_abs + end_closing + 3;

    let body = content[body_start..end_marker_abs].trim().to_string();
    Some((start_marker, block_end, body))
}

/// Reads the inner content of a managed instruction block, if present.
pub fn read_managed_instructions(content: &str) -> Option<String> {
    find_managed_block(content).map(|(_, _, body)| body)
}

/// Strips any managed instruction block from the content, returning clean user instructions.
pub fn strip_managed_block(content: &str) -> String {
    let Some((start, end, _)) = find_managed_block(content) else {
        return content.to_string();
    };

    let before = &content[..start];
    let after = &content[end..];

    let mut result = before.trim_end().to_string();
    let trimmed_after = after.trim_start();
    if !trimmed_after.is_empty() {
        if !result.is_empty() {
            result.push('\n');
            result.push('\n');
        }
        result.push_str(trimmed_after);
    }

    if !result.is_empty() && !result.ends_with('\n') {
        result.push('\n');
    }
    result
}

/// Inserts or replaces a managed instruction block with canonical prompt-cache-aligned ordering.
///
/// If a managed block already exists in `existing_content`, it is updated **in-place** to preserve
/// exact prefix byte alignment. If no managed block exists, it is placed deterministically:
/// - After a top-level `# Title` heading and introductory preamble (if present).
/// - At the top of the file otherwise.
pub fn insert_or_update_managed_instructions(existing_content: &str, body: &str) -> String {
    let clean_body = body.trim();
    let managed_block = format!("{MANAGED_BEGIN}\n{clean_body}\n{MANAGED_END}");

    // 1. If an existing managed block is present, update in-place
    if let Some((start, end, _)) = find_managed_block(existing_content) {
        let before = content_prefix_with_clean_spacing(&existing_content[..start]);
        let after = content_suffix_with_clean_spacing(&existing_content[end..]);

        let mut result =
            String::with_capacity(before.len() + managed_block.len() + after.len() + 4);
        if !before.is_empty() {
            result.push_str(&before);
            result.push_str("\n\n");
        }
        result.push_str(&managed_block);
        if !after.is_empty() {
            result.push_str("\n\n");
            result.push_str(&after);
        }
        result.push('\n');
        return result;
    }

    // 2. No managed block exists yet; determine canonical insertion point
    let trimmed = existing_content.trim();
    if trimmed.is_empty() {
        return format!("{managed_block}\n");
    }

    // Check if there is an H1 heading at or near the start
    if let Some(pos) = find_canonical_header_insertion_point(existing_content) {
        let before = existing_content[..pos].trim_end();
        let after = existing_content[pos..].trim_start();

        let mut result = String::with_capacity(existing_content.len() + managed_block.len() + 8);
        result.push_str(before);
        result.push_str("\n\n");
        result.push_str(&managed_block);
        if !after.is_empty() {
            result.push_str("\n\n");
            result.push_str(after);
        }
        if !result.ends_with('\n') {
            result.push('\n');
        }
        return result;
    }

    // Fallback: place managed block at the top for maximum prefix cache stability
    let mut result = String::with_capacity(managed_block.len() + trimmed.len() + 4);
    result.push_str(&managed_block);
    result.push_str("\n\n");
    result.push_str(trimmed);
    result.push('\n');
    result
}

fn content_prefix_with_clean_spacing(text: &str) -> String {
    text.trim_end().to_string()
}

fn content_suffix_with_clean_spacing(text: &str) -> String {
    text.trim_start().trim_end().to_string()
}

/// Identifies the insertion point immediately following an initial `# Title` section.
fn find_canonical_header_insertion_point(content: &str) -> Option<usize> {
    let mut seen_h1 = false;
    let mut byte_offset = 0;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("# ") && !seen_h1 {
            seen_h1 = true;
            byte_offset += line.len() + 1;
            continue;
        }

        if seen_h1 {
            // If we hit the next heading (## or #), stop before it
            if trimmed.starts_with('#') {
                return Some(byte_offset.min(content.len()));
            }
            byte_offset += line.len() + 1;
        } else {
            byte_offset += line.len() + 1;
        }
    }

    if seen_h1 {
        Some(byte_offset.min(content.len()))
    } else {
        None
    }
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
pub fn update_tool_instructions(
    body: &str,
    tool: &str,
    expected: &str,
    remove: bool,
) -> Result<String, crate::core::error::KedvioError> {
    let begin = format!("<!-- BEGIN KEDVIO TOOL {tool} -->");
    let end = format!("<!-- END KEDVIO TOOL {tool} -->");
    let mut result = body.to_string();
    if body.matches(&begin).count() > 1
        || body.matches(&end).count() > 1
        || body.contains(&begin) != body.contains(&end)
    {
        return Err(crate::core::error::KedvioError::Other(
            "Ambiguous tool guidance; preserved existing instructions".into(),
        ));
    }
    if let Some(start) = body.find(&begin) {
        let tail_start = start + begin.len();
        let stop = body[tail_start..]
            .find(&end)
            .map(|stop| tail_start + stop)
            .ok_or_else(|| {
                crate::core::error::KedvioError::Other(
                    "Malformed tool guidance; preserved existing instructions".into(),
                )
            })?;
        if body[tail_start..stop].trim() != expected.trim() {
            return Err(crate::core::error::KedvioError::Other(
                "Customized tool guidance; preserved existing instructions".into(),
            ));
        }
        if !remove {
            return Ok(body.to_string());
        }
        result.replace_range(start..stop + end.len(), "");
    } else if legacy_remainder(body).trim() == expected.trim()
        && (tool != "optimizer" || !body.contains("<!-- BEGIN KEDVIO TOOL "))
    {
        // Remove only the exact legacy tool text, keeping other named sections.
        if let Some(start) = legacy_remainder(body).find(expected.trim()) {
            result.replace_range(start..start + expected.trim().len(), "");
        }
    } else if remove {
        return Ok(result);
    }
    if !remove {
        if !result.trim().is_empty() {
            result.push_str("\n\n");
        }
        result.push_str(&format!("{begin}\n{}\n{end}", expected.trim()));
    }
    Ok(result.trim().to_string())
}

pub(super) fn edit_tool_file(
    path: &std::path::Path,
    tool: &str,
    expected: &str,
    remove: bool,
) -> Result<(), crate::core::error::KedvioError> {
    let previous = super::context7_guidance::read(path)?;
    let existing = previous.as_deref().unwrap_or_default();
    let body = read_managed_instructions(existing).unwrap_or_default();
    let updated = update_tool_instructions(&body, tool, expected, remove)?;
    if body == updated {
        return Ok(());
    }
    let content = if updated.trim().is_empty() {
        strip_managed_block(existing)
    } else {
        insert_or_update_managed_instructions(existing, &updated)
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    super::context7_guidance::write_verified(
        path,
        &content,
        previous.as_deref(),
        &path.with_extension("md.kedvio-backup"),
    )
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
        assert_eq!(stripped, "# Header\n\n## Next\nContent\n");
    }

    #[test]
    fn test_in_place_update_preserves_position() {
        let original = "# Title\n\nIntro.\n\n<!-- BEGIN KEDVIO MANAGED -->\nOld rules\n<!-- END KEDVIO MANAGED -->\n\n## Section 2\nDetails.";
        let updated = insert_or_update_managed_instructions(original, "New rules");
        assert_eq!(
            updated,
            "# Title\n\nIntro.\n\n<!-- BEGIN KEDVIO MANAGED -->\nNew rules\n<!-- END KEDVIO MANAGED -->\n\n## Section 2\nDetails.\n"
        );
    }

    #[test]
    fn test_canonical_placement_after_header() {
        let original = "# Title\n\nIntro text.\n\n## Section 1\nDetails.";
        let updated = insert_or_update_managed_instructions(original, "Managed rules");
        let expected = "# Title\n\nIntro text.\n\n<!-- BEGIN KEDVIO MANAGED -->\nManaged rules\n<!-- END KEDVIO MANAGED -->\n\n## Section 1\nDetails.\n";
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
}
