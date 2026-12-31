//! Receipt-owned Context7 guidance independent of other managed instruction blocks.

use crate::core::error::KedvioError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const BEGIN: &str = "<!-- BEGIN KEDVIO CONTEXT7 GUIDANCE -->";
const END: &str = "<!-- END KEDVIO CONTEXT7 GUIDANCE -->";
const RULE: &str = "\n<!-- BEGIN KEDVIO CONTEXT7 GUIDANCE -->\nUse Context7 for current library/API documentation: resolve-library-id, then query-docs. Never send credentials or private source code. Do not run npx setup to replace configured MCP entries.\n<!-- END KEDVIO CONTEXT7 GUIDANCE -->\n";
const SKILL: &str = include_str!("../../assets/context7-skill.md");

#[derive(Default, Serialize, Deserialize)]
struct Ownership {
    rule_hash: Option<String>,
    skill_hash: Option<String>,
}

fn digest(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}
fn skill_path(home: &Path, client: &str) -> PathBuf {
    let relative = match client {
        "claude" => ".claude/skills/context7-mcp/SKILL.md",
        "opencode" => ".config/opencode/skills/context7-mcp/SKILL.md",
        _ => ".agents/skills/context7-mcp/SKILL.md",
    };
    super::folders::path(home, relative)
}
fn instructions_path(home: &Path, client: &str) -> PathBuf {
    let relative = match client {
        "claude" => ".claude/CLAUDE.md",
        "opencode" => ".config/opencode/AGENTS.md",
        _ => ".codex/AGENTS.md",
    };
    super::folders::path(home, relative)
}
fn receipt_path(receipts: &Path, client: &str) -> PathBuf {
    receipts.join(format!("{client}_context7_guidance.json"))
}

/// `path`, or the file it links to. A removal edits what the user linked; the link stays.
pub(crate) fn resolved(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

pub(crate) fn read(path: &Path) -> Result<Option<String>, KedvioError> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if !meta.is_file() || meta.file_type().is_symlink() => {
            return Err(KedvioError::Other(format!(
                "{} is not a regular file, or is a link that can't be followed; preserving it",
                path.display()
            )));
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    }
    Ok(Some(std::fs::read_to_string(path)?))
}

fn ownership(receipts: &Path, client: &str) -> Result<Ownership, KedvioError> {
    let path = receipt_path(receipts, client);
    match read(&path)? {
        Some(text) => serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            // Kedvio always writes both fields, empty or not.
            .filter(|value| value.get("rule_hash").is_some() && value.get("skill_hash").is_some())
            .and_then(|value| serde_json::from_value(value).ok())
            .ok_or_else(|| {
                KedvioError::Other(format!(
                    "Context7 guidance receipt {} is damaged; preserving files",
                    path.display()
                ))
            }),
        None => Ok(Ownership::default()),
    }
}

fn upstream_rule(text: &str) -> bool {
    text.contains("<!-- context7 -->")
        && (text.matches("<!-- context7 -->").count() >= 2 || text.contains("<!-- /context7 -->"))
}

fn owned_block(text: &str) -> Option<&str> {
    let start = text.find(BEGIN)?;
    let end = text[start..].find(END)? + start + END.len();
    // Include only the newline inserted by this integration, preserving user bytes.
    let start = if text[..start].ends_with('\n') {
        start - 1
    } else {
        start
    };
    let end = if text[end..].starts_with('\n') {
        end + 1
    } else {
        end
    };
    text.get(start..end)
}

pub(crate) fn write_verified(
    path: &Path,
    value: &str,
    expected: Option<&str>,
    backup: &Path,
) -> Result<(), KedvioError> {
    let previous = read(path)?;
    if previous.as_deref() != expected {
        return Err(KedvioError::ConfigRace {
            client: "context7 guidance".into(),
        });
    }
    if previous.as_deref() == Some(value) {
        return Ok(());
    }
    if let Some(old) = previous.as_deref() {
        // Writing follows links, so a linked backup would replace the file it points to.
        if backup.is_symlink() {
            return Err(KedvioError::Other(format!(
                "{} is a link, so a copy of your file can't be saved there. Move it and run this again",
                backup.display()
            )));
        }
        crate::config::atomic_write(backup, old.as_bytes())?;
    }
    let replaced =
        crate::config::replace_unchanged(path, expected.map(str::as_bytes), value.as_bytes())?;
    if !replaced || read(path)?.as_deref() != Some(value) {
        return Err(KedvioError::ConfigRace {
            client: "context7 guidance".into(),
        });
    }
    Ok(())
}

pub(super) fn validate(home: &Path, receipts: &Path, client: &str) -> Result<(), KedvioError> {
    ownership(receipts, client)?;
    let text = read(&instructions_path(home, client))?.unwrap_or_default();
    read(&skill_path(home, client))?;
    if text.matches(BEGIN).count() != text.matches(END).count()
        || text.matches(BEGIN).count() > 1
        || (text.contains(BEGIN) && owned_block(&text).is_none())
    {
        return Err(KedvioError::Other(
            "Context7 guidance markers are ambiguous; preserving instructions".into(),
        ));
    }
    Ok(())
}

pub(super) fn sync(home: &Path, receipts: &Path, client: &str) -> Result<(), KedvioError> {
    validate(home, receipts, client)?;
    let previous_receipt = read(&receipt_path(receipts, client))?;
    let mut owned = ownership(receipts, client)?;
    let agents = instructions_path(home, client);
    let original_file = read(&agents)?;
    let original = original_file.clone().unwrap_or_default();
    let skill = skill_path(home, client);
    let existing_skill = read(&skill)?;
    // Validate all inputs before mutating either user-facing file.
    if original.contains(BEGIN) != original.contains(END) {
        return Err(KedvioError::Other(
            "Context7 guidance markers are incomplete; preserving instructions".into(),
        ));
    }
    let block = owned_block(&original);
    let next = if let Some(block) = block {
        if owned.rule_hash.as_deref() == Some(digest(block).as_str()) {
            owned.rule_hash = Some(digest(RULE));
            original.replacen(block, RULE, 1)
        } else {
            original.clone()
        }
    } else if upstream_rule(&original) {
        original.clone()
    } else {
        owned.rule_hash = Some(digest(RULE));
        format!("{original}{RULE}")
    };
    let write_skill = match existing_skill.as_deref() {
        Some(text) => owned.skill_hash.as_deref() == Some(digest(text).as_str()),
        None => true,
    };
    if write_skill {
        owned.skill_hash = Some(digest(SKILL));
    }
    let encoded = serde_json::to_vec(&owned)
        .map_err(|_| KedvioError::Other("Cannot encode guidance receipt".into()))?;
    crate::config::atomic_write(&receipt_path(receipts, client), &encoded)?;
    let mut wrote_agents = false;
    let result = (|| {
        write_verified(
            &agents,
            &next,
            original_file.as_deref(),
            &receipts.join(format!("{client}_backups/context7_agents.md.bak")),
        )?;
        wrote_agents = true;
        if write_skill {
            write_verified(
                &skill,
                SKILL,
                existing_skill.as_deref(),
                &receipts.join(format!("{client}_backups/context7_skill.md.bak")),
            )?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        // The skill comes last, so after an error it was never written.
        if wrote_agents {
            restore_if_unchanged(&agents, &next, original_file.as_deref())?;
        }
        restore_if_unchanged(
            &receipt_path(receipts, client),
            std::str::from_utf8(&encoded)
                .map_err(|_| KedvioError::Other("Invalid guidance receipt encoding".into()))?,
            previous_receipt.as_deref(),
        )?;
        return Err(error);
    }
    Ok(())
}

fn restore_if_unchanged(
    path: &Path,
    written: &str,
    previous: Option<&str>,
) -> Result<(), KedvioError> {
    if read(path)?.as_deref() == Some(written) {
        if let Some(previous) = previous {
            crate::config::atomic_write(path, previous.as_bytes())?;
        } else {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

pub(super) fn ready(home: &Path, client: &str) -> Result<bool, KedvioError> {
    let text = read(&instructions_path(home, client))?.unwrap_or_default();
    let rule = owned_block(&text).is_some() || upstream_rule(&text);
    let skill = read(&skill_path(home, client))?.is_some();
    Ok(rule && skill)
}

pub(super) fn remove(home: &Path, receipts: &Path, client: &str) -> Result<(), KedvioError> {
    let receipt = receipt_path(receipts, client);
    if !receipt.try_exists()? {
        return Ok(());
    }
    let instructions = instructions_path(home, client);
    let agents = resolved(&instructions);
    let skill = skill_path(home, client);
    let text = read(&agents)?.unwrap_or_default();
    let skill_text = read(&resolved(&skill))?;
    let mut owned = match ownership(receipts, client) {
        // With nothing left to remove, the damaged record is all there is to clean up.
        Err(_) if !text.contains(BEGIN) && !text.contains(END) && skill_text.is_none() => {
            Ownership::default()
        }
        Err(error) => {
            return Err(KedvioError::Other(format!(
                "{error}. Remove the Context7 text from {} and {}, then run this again",
                instructions.display(),
                skill.display()
            )));
        }
        Ok(owned) => owned,
    };
    let mut left = false;
    // Removing a block before this one can take the newline this one starts with.
    if let Some(block) = owned_block(&text)
        && [digest(block), digest(&format!("\n{block}"))]
            .iter()
            .any(|hash| owned.rule_hash.as_ref() == Some(hash))
    {
        write_verified(
            &agents,
            &text.replacen(block, "", 1),
            Some(&text),
            &receipts.join(format!("{client}_backups/context7_agents.md.bak")),
        )?;
        remove_if_empty(&instructions);
        owned.rule_hash = None;
    } else if text.contains(BEGIN) || text.contains(END) {
        left = true;
        kept("Context7 guidance", &instructions);
    }
    if let Some(text) = skill_text {
        let unchanged = owned.skill_hash.as_deref() == Some(digest(&text).as_str());
        if unchanged && !skill.is_symlink() {
            std::fs::remove_file(&skill)?;
            // `skills/context7-mcp`, `skills`, and the client's folder. Only empty ones go.
            for folder in skill.ancestors().skip(1).take(3) {
                let _ = std::fs::remove_dir(folder);
            }
            owned.skill_hash = None;
        } else if owned.skill_hash.is_some() {
            left = true;
            kept("Context7 skill", &skill);
        }
    }
    // A later removal names what was kept again, but must not take what the user adds since.
    if left {
        let kept = serde_json::to_vec(&owned)
            .map_err(|_| KedvioError::Other("Cannot encode guidance receipt".into()))?;
        crate::config::atomic_write(&receipt, &kept)?;
    } else {
        std::fs::remove_file(receipt)?;
    }
    Ok(())
}

/// Removes a file that holds nothing once Kedvio's text is out of it. A link stays.
pub(crate) fn remove_if_empty(path: &Path) {
    if !path.is_symlink() && std::fs::metadata(path).is_ok_and(|meta| meta.len() == 0) {
        let _ = std::fs::remove_file(path);
    }
}

/// Tells the user about something of Kedvio's that a removal left because they changed it.
pub(crate) fn kept(what: &str, path: &Path) {
    eprintln!(
        "The {what} was changed after Kedvio added it, so it was kept in {}. Remove it there if you don't need it.",
        path.display()
    );
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    #[test]
    fn stale_guidance_snapshot_preserves_intervening_edit() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("AGENTS.md");
        std::fs::write(&path, "intervening user edit").unwrap();
        assert!(
            super::write_verified(
                &path,
                "stale replacement",
                Some("old snapshot"),
                &temp.path().join("backup")
            )
            .is_err()
        );
        assert_eq!(
            std::fs::read_to_string(path).unwrap(),
            "intervening user edit"
        );
    }
}
