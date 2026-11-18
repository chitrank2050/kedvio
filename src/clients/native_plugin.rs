//! Bounded native plugin removal behind the selected client adapter.

use super::PluginAddon;
use crate::{
    core::{error::KedvioError, paths::KedvioPaths},
    integrations::PonytailIntegration,
};
use std::{path::Path, sync::Arc, time::Duration};

pub(super) fn remove(
    home: &Path,
    receipts: &Path,
    client: &str,
    addon: &PluginAddon,
    executable: &Path,
    stop: Arc<dyn Fn() -> bool + Send + Sync>,
) -> Result<(), KedvioError> {
    if addon.id != "ponytail"
        || addon.client != client
        || addon.plugin_ref.as_deref() != Some(crate::integrations::ponytail::DEFAULT_PLUGIN_REF)
        || !executable.is_absolute()
    {
        return Err(KedvioError::InvalidConfig(
            "Unsupported native plugin removal intent".into(),
        ));
    }
    let root = receipts
        .parent()
        .ok_or_else(|| KedvioError::InvalidConfig("Missing selected receipt root".into()))?;
    let executable = executable
        .to_str()
        .ok_or_else(|| KedvioError::InvalidConfig("Client executable must be UTF-8".into()))?;
    PonytailIntegration::with_binaries(
        KedvioPaths::from_root(root.to_path_buf()),
        executable,
        executable,
    )
    .with_home(home.to_path_buf())
    .with_execution_limits(Duration::from_secs(120), move || stop())
    .remove_selected_plugin(client)
}
