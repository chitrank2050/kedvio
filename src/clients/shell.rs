//! Shell profile manager for environment path exports.
//!
//! Manages fenced blocks in user shell profiles (e.g. `~/.zshenv`, `~/.zprofile` and `~/.zshrc`)
//! to add or remove tool binary directories from the `PATH` environment variable.
//! Content outside the fenced block is preserved unconditionally.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use tracing::warn;

use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;

/// Marker comment indicating the beginning of the kedvio-managed block.
pub const MANAGED_BLOCK_BEGIN: &str = "# BEGIN KEDVIO MANAGED — do not edit";

/// Marker comment indicating the end of the kedvio-managed block.
pub const MANAGED_BLOCK_END: &str = "# END KEDVIO MANAGED";

/// Manager for writing and removing fenced PATH export blocks in shell profiles.
#[derive(Debug, Clone)]
pub struct ShellManager {
    targets: Vec<PathBuf>,
}

impl ShellManager {
    /// Creates a shell profile manager using default user profile paths.
    ///
    /// Targets `~/.zshenv`, `~/.zprofile`, and `~/.zshrc`.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError::Other`] if the user home directory cannot be resolved.
    pub fn new() -> Result<Self, KedvioError> {
        let home = directories::BaseDirs::new()
            .map(|dirs| dirs.home_dir().to_path_buf())
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
            .ok_or_else(|| KedvioError::Other("could not resolve home directory".into()))?;

        Ok(Self::from_home(&home))
    }

    /// Creates a shell profile manager from a [`KedvioPaths`] instance.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError::Other`] if the user home directory cannot be resolved.
    pub fn from_paths(_paths: &KedvioPaths) -> Result<Self, KedvioError> {
        Self::new()
    }

    /// Creates a shell profile manager targeting `~/.zshenv`, `~/.zprofile`, and `~/.zshrc`
    /// relative to the provided home directory.
    pub fn from_home(home: &Path) -> Self {
        Self {
            targets: vec![
                home.join(".zshenv"),
                home.join(".zprofile"),
                home.join(".zshrc"),
            ],
        }
    }

    /// Creates a shell profile manager with explicit target paths.
    ///
    /// Primarily used for testing with isolated temporary files.
    pub fn with_targets(targets: Vec<PathBuf>) -> Self {
        Self { targets }
    }

    /// Returns the target profile paths managed by this instance.
    pub fn targets(&self) -> &[PathBuf] {
        &self.targets
    }

    /// Ensures that a fenced PATH export block containing `tool_bin_path` is present
    /// in all target profiles.
    ///
    /// - If a profile does not exist, it is created with the managed block.
    /// - If the profile exists, content outside the fenced block is preserved.
    /// - If the managed block exists, the export entry is added if not already present.
    /// - Tolerates read-only profiles and skips non-UTF-8 profiles with a warning.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError::Io`] if an unexpected I/O failure occurs.
    pub fn ensure_path_block(&self, tool_bin_path: &Path) -> Result<(), KedvioError> {
        let export_line = format!("export PATH=\"{}:$PATH\"", tool_bin_path.display());

        for target in &self.targets {
            if let Err(e) = self.ensure_in_profile(target, &export_line) {
                if is_permission_denied(&e) {
                    warn!(
                        path = %target.display(),
                        "Cannot modify shell profile: permission denied; continuing"
                    );
                    continue;
                }
                return Err(e);
            }
        }

        Ok(())
    }

    /// Removes the export entry for `tool_bin_path` from all target profiles.
    ///
    /// If no managed entries remain in the block, the fenced marker block is removed
    /// entirely. Content outside the fenced block is never modified.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError::Io`] if an unexpected I/O failure occurs.
    pub fn remove_path_block(&self, tool_bin_path: &Path) -> Result<(), KedvioError> {
        let path_str = tool_bin_path.display().to_string();

        for target in &self.targets {
            if let Err(e) = self.remove_from_profile(target, &path_str) {
                if is_permission_denied(&e) {
                    warn!(
                        path = %target.display(),
                        "Cannot modify shell profile: permission denied; continuing"
                    );
                    continue;
                }
                return Err(e);
            }
        }

        Ok(())
    }

    /// Removes all Kedvio-managed blocks from all target profiles.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if an unexpected write failure occurs.
    pub fn remove_all_managed_blocks(&self) -> Result<(), KedvioError> {
        for target in &self.targets {
            if let Err(e) = self.remove_from_profile(target, "") {
                if is_permission_denied(&e) {
                    warn!(
                        path = %target.display(),
                        "Cannot modify shell profile: permission denied; continuing"
                    );
                    continue;
                }
                return Err(e);
            }
        }

        Ok(())
    }

    fn ensure_in_profile(&self, target: &Path, export_line: &str) -> Result<(), KedvioError> {
        for _ in 0..2 {
            if target
                .symlink_metadata()
                .is_ok_and(|meta| meta.file_type().is_symlink())
            {
                return Err(KedvioError::ConfigRace {
                    client: "shell".into(),
                });
            }
            let before = match fs::read(target) {
                Ok(bytes) => Some(bytes),
                Err(error) if error.kind() == ErrorKind::NotFound => None,
                Err(error) => return Err(error.into()),
            };
            let content = match before.as_deref().map(std::str::from_utf8).transpose() {
                Ok(value) => value.unwrap_or(""),
                Err(_) => {
                    warn!("Skipping shell profile with non-UTF-8 encoding");
                    return Ok(());
                }
            };
            let after = insert_or_update_block(content, export_line);
            if before.as_deref() == Some(after.as_bytes()) {
                return Ok(());
            }
            if fs::read(target).ok() != before {
                continue;
            }
            crate::config::atomic_write(target, after.as_bytes())?;
            if fs::read(target)? == after.as_bytes() {
                return Ok(());
            }
        }
        Err(KedvioError::ConfigRace {
            client: "shell".into(),
        })
    }

    fn remove_from_profile(&self, target: &Path, path_substr: &str) -> Result<(), KedvioError> {
        if !target.exists() {
            return Ok(());
        }

        let bytes = fs::read(target)?;
        let content = match std::str::from_utf8(&bytes) {
            Ok(s) => s,
            Err(_) => {
                warn!(
                    path = %target.display(),
                    "Skipping shell profile with non-UTF-8 encoding"
                );
                return Ok(());
            }
        };

        let new_content = remove_from_block(content, path_substr);
        if new_content != content {
            crate::config::atomic_write(target, new_content.as_bytes())?;
        }

        Ok(())
    }
}

/// Inserts or updates the managed block in a profile's string content.
fn insert_or_update_block(content: &str, export_line: &str) -> String {
    let begin_idx = content.find(MANAGED_BLOCK_BEGIN);
    let end_idx = content.find(MANAGED_BLOCK_END);

    match (begin_idx, end_idx) {
        (Some(b), Some(e)) if b < e => {
            let before = &content[..b];
            let after = &content[e + MANAGED_BLOCK_END.len()..];
            let inner = &content[b + MANAGED_BLOCK_BEGIN.len()..e];

            let mut lines: Vec<&str> = inner
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect();

            if !lines.contains(&export_line) {
                lines.push(export_line);
            }

            let managed_body = lines.join("\n");
            let inner_formatted = if managed_body.is_empty() {
                String::new()
            } else {
                format!("\n{managed_body}\n")
            };

            format!("{before}{MANAGED_BLOCK_BEGIN}{inner_formatted}{MANAGED_BLOCK_END}{after}")
        }
        _ => {
            // Append the block to the end of the file
            let mut result = content.to_string();
            if !result.is_empty() && !result.ends_with('\n') {
                result.push('\n');
            }
            if !result.is_empty() && !result.ends_with("\n\n") {
                result.push('\n');
            }
            result.push_str(MANAGED_BLOCK_BEGIN);
            result.push('\n');
            result.push_str(export_line);
            result.push('\n');
            result.push_str(MANAGED_BLOCK_END);
            result.push('\n');
            result
        }
    }
}

/// Removes an entry matching `path_substr` from the managed block.
///
/// If no managed entries remain, removes the entire managed block.
fn remove_from_block(content: &str, path_substr: &str) -> String {
    let begin_idx = content.find(MANAGED_BLOCK_BEGIN);
    let end_idx = content.find(MANAGED_BLOCK_END);

    match (begin_idx, end_idx) {
        (Some(b), Some(e)) if b < e => {
            let before = &content[..b];
            let after_raw = &content[e + MANAGED_BLOCK_END.len()..];
            let inner = &content[b + MANAGED_BLOCK_BEGIN.len()..e];

            let lines: Vec<&str> = inner
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.contains(path_substr))
                .collect();

            if lines.is_empty() {
                // Remove the block entirely, trimming leading/trailing redundant newlines
                let trimmed_before = before.trim_end_matches('\n');
                let trimmed_after = after_raw.trim_start_matches('\n');

                if trimmed_before.is_empty() && trimmed_after.is_empty() {
                    String::new()
                } else if trimmed_before.is_empty() {
                    format!("{trimmed_after}\n")
                } else if trimmed_after.is_empty() {
                    format!("{trimmed_before}\n")
                } else {
                    format!("{trimmed_before}\n\n{trimmed_after}\n")
                }
            } else {
                let managed_body = lines.join("\n");
                format!(
                    "{before}{MANAGED_BLOCK_BEGIN}\n{managed_body}\n{MANAGED_BLOCK_END}{after_raw}"
                )
            }
        }
        _ => content.to_string(),
    }
}

fn is_permission_denied(err: &KedvioError) -> bool {
    matches!(err, KedvioError::Io(e) if e.kind() == ErrorKind::PermissionDenied)
}
