//! Tool integrations for AI agent clients.
//!
//! Handles installation, configuration, health checks, updates, and removal
//! for managed tools such as Context7, MarkItDown, Serena, etc.

pub mod codebase_memory;
pub mod context7;
pub mod markitdown;
pub mod ponytail;
pub mod rtk;
pub mod schema;
pub mod serena;

pub use codebase_memory::CodebaseMemoryIntegration;
pub use context7::Context7Integration;
pub use markitdown::MarkItDownIntegration;
pub use ponytail::PonytailIntegration;
pub use rtk::RtkIntegration;
pub use serena::SerenaIntegration;

use std::path::Path;

use crate::catalog::schema::McpEntry;
use crate::clients::{Capability, ClientAdapter, HookSpec, HookState};
use crate::core::error::KedvioError;
use crate::state::receipt::Receipt;

/// Atomically creates or replaces a symlink pointing `link` to `target`.
#[cfg(unix)]
pub(crate) fn create_atomic_symlink(target: &Path, link: &Path) -> Result<(), KedvioError> {
    if let Some(parent) = link.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let tmp_link = link.with_extension("tmp");
    if tmp_link.exists() || std::fs::symlink_metadata(&tmp_link).is_ok() {
        let _ = std::fs::remove_file(&tmp_link);
    }

    std::os::unix::fs::symlink(target, &tmp_link)?;
    std::fs::rename(&tmp_link, link)?;
    crate::platform::clear_quarantine(link).ok();

    Ok(())
}

#[cfg(not(unix))]
pub(crate) fn create_atomic_symlink(_target: &Path, _link: &Path) -> Result<(), KedvioError> {
    Ok(())
}

/// Switches `current` to `version` and runs `check`. If the check fails, the version that worked
/// before, if there was one, is put back and the new one is deleted.
pub(crate) fn activate(
    version: &Path,
    current: &Path,
    check: impl FnOnce() -> Result<String, KedvioError>,
) -> Result<(), KedvioError> {
    let previous = std::fs::read_link(current).ok();
    create_atomic_symlink(version, current)?;
    if let Err(error) = check() {
        match previous {
            // The version that was in use already is all there is.
            Some(previous) if !previous.exists() || same_folder(&previous, version) => {}
            Some(previous) => {
                create_atomic_symlink(&previous, current)?;
                let _ = std::fs::remove_dir_all(version);
            }
            None => {
                let _ = std::fs::remove_file(current);
                let _ = std::fs::remove_dir_all(version);
            }
        }
        return Err(error);
    }
    Ok(())
}

/// Whether two paths that exist lead to the same folder, also through a link.
fn same_folder(a: &Path, b: &Path) -> bool {
    std::fs::canonicalize(a).ok() == std::fs::canonicalize(b).ok()
}

/// Replaces an executable script in one step, so a copy that is running never reads half of it.
pub(crate) fn write_script(path: &Path, content: &str) -> Result<(), KedvioError> {
    crate::config::atomic_write(path, content.as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

/// What an installation does for a client where the user switched the MCP server off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SwitchedOff {
    /// Register it again: the user selected the tool in setup.
    #[default]
    Enable,
    /// Leave the client alone: an update or repair is not a request to switch the tool on.
    Keep,
}

impl SwitchedOff {
    /// Registers `tool` with the client unless it is off there and must stay off. Returns
    /// whether the client was written.
    ///
    /// OpenCode keeps its own off switch in the entry, so its entry is still refreshed.
    pub(crate) fn register(
        self,
        adapter: &dyn ClientAdapter,
        tool: &str,
        entry: &McpEntry,
    ) -> Result<bool, KedvioError> {
        if self == Self::Keep && adapter.is_mcp_disabled(tool)? {
            tracing::info!(
                client = adapter.id(),
                tool,
                "Leaving MCP server switched off"
            );
            return Ok(false);
        }
        adapter.write_mcp_entry(tool, entry)?;
        Ok(true)
    }

    /// Installs `hook`, unless the user deleted it and it must stay off. It stays recorded, so
    /// repair can restore it.
    pub(crate) fn install_hook(
        self,
        adapter: &dyn ClientAdapter,
        hook: &HookSpec,
    ) -> Result<(), KedvioError> {
        if self == Self::Keep && adapter.hook_state(hook)? == HookState::Missing {
            tracing::info!(client = adapter.id(), hook = %hook.id, "Leaving deleted hook out");
            return Ok(());
        }
        adapter.install_hook(hook)
    }
}

/// Runs every removal and reports all that failed, so that one does not stop the others.
pub(crate) fn remove_all(
    removals: impl IntoIterator<Item = Result<(), KedvioError>>,
) -> Result<(), KedvioError> {
    let failed: Vec<String> = removals
        .into_iter()
        .filter_map(|removal| removal.err().map(|error| error.to_string()))
        .collect();
    if failed.is_empty() {
        Ok(())
    } else {
        Err(KedvioError::Other(failed.join("; ")))
    }
}

fn for_client(adapter: &dyn ClientAdapter, error: KedvioError) -> KedvioError {
    KedvioError::Other(format!("{}: {error}", adapter.name()))
}

/// Removes `hook` during an uninstall. One the user edited stays; uninstall names every hook that
/// still runs a command of Kedvio's once all tools are done.
pub(crate) fn remove_hook(adapter: &dyn ClientAdapter, hook: &HookSpec) -> Result<(), KedvioError> {
    adapter
        .remove_hook(hook)
        .map_err(|error| for_client(adapter, error))
}

/// The file `adapter` keeps command hooks in, for a client that has them.
pub(crate) fn hook_file(adapter: &dyn ClientAdapter) -> Option<std::path::PathBuf> {
    let files = adapter.managed_files();
    match adapter.id() {
        "claude" => files
            .into_iter()
            .find(|path| path.ends_with("settings.json")),
        "codex" => files
            .first()
            .map(|config| config.with_file_name("hooks.json")),
        _ => None,
    }
}

/// Removes the MCP server `tool` during an uninstall. One that differs from what Kedvio recorded
/// stays, is named and keeps its records; otherwise the records go too.
pub(crate) fn remove_mcp(
    adapter: &dyn ClientAdapter,
    tool: &str,
    receipts: &std::path::Path,
) -> Result<(), KedvioError> {
    let recorded = Receipt::all(receipts, tool)
        .iter()
        .flatten()
        .any(|receipt| receipt.has_client(adapter.id()));
    let remove = || {
        adapter.remove_mcp_entry(tool)?;
        let record = adapter.mcp_record(tool);
        if !recorded && record.is_none() {
            return Ok(false);
        }
        if adapter.read_mcp_entry(tool)?.is_some() {
            return Ok(true);
        }
        if let Some(record) = record {
            std::fs::remove_file(record)?;
        }
        Receipt::forget_client(receipts, tool, adapter.id())?;
        Ok(false)
    };
    if remove().map_err(|error| for_client(adapter, error))? {
        let file = adapter.managed_files().into_iter().next();
        println!(
            "{}: the \"{tool}\" MCP server is not as Kedvio recorded it, so it was kept in {}. Remove it there; what it runs is being uninstalled.",
            adapter.name(),
            file.unwrap_or_default().display()
        );
    }
    Ok(())
}

/// The Markdown file `adapter` reads instructions from.
pub(crate) fn instructions_file(adapter: &dyn ClientAdapter) -> Option<std::path::PathBuf> {
    adapter
        .managed_files()
        .into_iter()
        .find(|path| path.extension().is_some_and(|extension| extension == "md"))
}

/// Whether `tool`'s guidance is there but no longer as Kedvio wrote it.
pub(crate) fn instructions_edited(text: &str, tool: &str, expected: &str) -> bool {
    use crate::clients::instructions::{read_all_managed_instructions, update_tool_instructions};
    text.contains(&format!("KEDVIO TOOL {tool} "))
        && read_all_managed_instructions(text)
            .is_none_or(|body| update_tool_instructions(&body, tool, expected, true).is_err())
}

/// Removes `tool`'s guidance during an uninstall. What the user edited stays; uninstall names
/// every file that still holds guidance once all tools are done.
pub(crate) fn remove_instructions(
    adapter: &dyn ClientAdapter,
    tool: &str,
    expected: &str,
) -> Result<(), KedvioError> {
    let Some(path) = instructions_file(adapter) else {
        return Ok(());
    };
    let text = match std::fs::read(&path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            let error = KedvioError::Other(format!("{}: {error}", path.display()));
            return Err(for_client(adapter, error));
        }
    };
    let balanced = crate::clients::instructions::find_managed_blocks(&text).is_some();
    let ours = text.contains(&format!("KEDVIO TOOL {tool} ")) || text.contains(expected.trim());
    if !ours || !balanced || instructions_edited(&text, tool, expected) {
        return Ok(());
    }
    adapter
        .remove_tool_instructions(tool, expected)
        .map_err(|error| for_client(adapter, error))
}

/// Fails when a client's record of whether `tool` is switched off cannot be read, so that an
/// update stops before it changes anything.
///
/// # Errors
///
/// Returns [`KedvioError`] naming the client whose configuration or record is unreadable.
pub fn check_switched_off_records(
    adapters: &[&dyn ClientAdapter],
    tool: &str,
) -> Result<(), KedvioError> {
    for adapter in adapters {
        if adapter.capabilities().contains(&Capability::Mcp) {
            adapter.is_mcp_disabled(tool).map_err(|error| {
                KedvioError::Other(format!(
                    "Cannot tell whether {tool} is switched off for {}: {error}. Nothing was changed; run `kedvio mcp enable {tool}` or `kedvio mcp disable {tool}` for that client, then retry",
                    adapter.name()
                ))
            })?;
        }
    }
    Ok(())
}

/// What Kedvio keeps in a tool's folder.
pub(crate) const TOOL_ENTRIES: [&str; 4] = ["current", "current.tmp", "versions", "hooks"];

/// Removes what Kedvio put in a tool's folder, and the folder if nothing else is in it. Kedvio
/// never makes that folder a link, so what a link leads to stays.
pub(crate) fn remove_tool_dir(folder: &std::path::Path) -> std::io::Result<()> {
    if folder.is_symlink() {
        return Ok(());
    }
    for name in TOOL_ENTRIES.into_iter().chain([".DS_Store"]) {
        let path = folder.join(name);
        match path.symlink_metadata() {
            Ok(found) if found.is_dir() => std::fs::remove_dir_all(&path)?,
            Ok(_) => std::fs::remove_file(&path)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    // Fails when something else is there, which stays.
    let _ = std::fs::remove_dir(folder);
    Ok(())
}

#[cfg(all(test, unix))]
mod activate_tests {
    #![allow(clippy::unwrap_used)]

    #[test]
    fn a_failed_reinstall_keeps_the_version_in_use() {
        let root = tempfile::tempdir().unwrap();
        let real = root.path().join("real");
        std::fs::create_dir_all(real.join("1.0")).unwrap();
        let linked = root.path().join("linked");
        std::os::unix::fs::symlink(&real, &linked).unwrap();
        let current = root.path().join("current");
        std::os::unix::fs::symlink(linked.join("1.0"), &current).unwrap();

        let failed = || Err(crate::core::error::KedvioError::Other("broken".into()));
        assert!(super::activate(&real.join("1.0"), &current, failed).is_err());
        assert!(current.exists());
    }

    #[test]
    fn a_failed_first_install_leaves_nothing_behind() {
        let root = tempfile::tempdir().unwrap();
        let version = root.path().join("1.0");
        std::fs::create_dir(&version).unwrap();
        let current = root.path().join("current");

        let failed = || Err(crate::core::error::KedvioError::Other("broken".into()));
        assert!(super::activate(&version, &current, failed).is_err());
        assert!(std::fs::symlink_metadata(&current).is_err());
        assert!(!version.exists());
    }
}
