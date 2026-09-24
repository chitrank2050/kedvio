//! Internal metrics recording command used by managed hooks.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::metrics::{MetricEvent, MetricsLedger};

/// Records one aggregate event for a managed hook.
#[allow(clippy::too_many_arguments)]
pub fn record(
    paths: &KedvioPaths,
    source: &str,
    tool: &str,
    client: &str,
    category: &str,
    input_bytes: u64,
    output_bytes: u64,
    failed_open: bool,
) -> Result<(), KedvioError> {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| KedvioError::Other(format!("clock error: {error}")))?
        .as_secs()
        .to_string();
    MetricsLedger::record_best_effort_if_enabled(
        &paths.metrics,
        &paths.metrics_lock,
        MetricEvent {
            timestamp,
            client: client.to_string(),
            source: source.to_string(),
            tool: Some(tool.to_string()),
            command_category: Some(category.to_string()),
            input_bytes,
            output_bytes,
            measured_input_tokens: None,
            measured_output_tokens: None,
            failed_open,
        },
    );
    Ok(())
}
