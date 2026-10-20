//! Private stdio credentials, separate from client configuration and install receipts.

use crate::core::{error::KedvioError, paths::KedvioPaths};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Returns the private dotenv path consumed by the managed Node runtime.
pub fn credential_path(paths: &KedvioPaths) -> PathBuf {
    paths.root.join("credentials/context7.env")
}

/// Stores one validated Context7 API key without placing it in process arguments or receipts.
pub fn store_key(paths: &KedvioPaths, input: &str) -> Result<(), KedvioError> {
    let key = input.trim();
    if !(16..=4096).contains(&key.len())
        || !key.starts_with("ctx7")
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err(KedvioError::Other(
            "Invalid Context7 API key format; credential was not stored".into(),
        ));
    }
    let path = credential_path(paths);
    let parent = path
        .parent()
        .ok_or_else(|| KedvioError::Other("Invalid credential directory".into()))?;
    if !parent.exists() {
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(parent)?;
    }
    verify_private(parent, true)?;
    match std::fs::symlink_metadata(&path) {
        Ok(_) => verify_private(&path, false)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    writeln!(file, "CONTEXT7_API_KEY={key}")?;
    file.as_file().sync_all()?;
    file.persist(path)
        .map_err(|_| KedvioError::Other("Cannot replace Context7 credential file".into()))?;
    Ok(())
}

fn verify_private(path: &Path, directory: bool) -> Result<(), KedvioError> {
    let metadata = std::fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink()
        || (directory && !metadata.is_dir())
        || (!directory && !metadata.is_file())
    {
        return Err(KedvioError::Other(
            "Refusing non-regular Context7 credential location".into(),
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(KedvioError::Other(
                "Context7 credential location must be private (directory 0700, file 0600)".into(),
            ));
        }
    }
    Ok(())
}

/// Configures a private key and migrates the owned entry to the credential-file launcher.
pub fn configure(
    paths: &KedvioPaths,
    adapter: &dyn crate::clients::ClientAdapter,
    input: &str,
) -> Result<(), KedvioError> {
    adapter.verify_mcp_entry("context7")?;
    let integration = super::Context7Integration::new(
        paths.clone(),
        crate::runtime::NodeRuntime::new(paths.clone()),
    );
    let target = std::fs::read_link(integration.current_symlink())?;
    let version = target
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| KedvioError::Other("Invalid active Context7 version".into()))?;
    let original = crate::state::receipt::Receipt::load(&paths.receipts, "context7", version)?;
    let mut updated = original.clone();
    let change = updated.clients.get_mut(adapter.id()).ok_or_else(|| {
        KedvioError::Other("Context7 install receipt has no owned client entry".into())
    })?;
    let entry = integration.mcp_entry();
    change.entry_content = serde_json::to_value(&entry)?;
    // Persist the recovery source before changing the client. A retry is idempotent.
    // Receipts contain only the credential path, never its contents.
    store_key(paths, input)?;
    updated.save(&paths.receipts)?;
    if let Err(error) = adapter.write_mcp_entry("context7", &entry) {
        original.save(&paths.receipts)?;
        return Err(error);
    }
    Ok(())
}
