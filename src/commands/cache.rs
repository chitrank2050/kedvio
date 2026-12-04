//! Aggregate-only prompt-cache reports with explicit coverage and unknown states.
use crate::{
    core::{error::KedvioError, paths::KedvioPaths},
    metrics::transcripts::{self, Client, Report},
};
/// Offline pricing assumptions and checked decimal cost calculations.
pub mod pricing;
use serde::Serialize;
use std::path::Path;

/// One client snapshot; a failed read is unavailable rather than zero usage.
#[derive(Debug, Serialize)]
pub struct ClientReport {
    /// Selected client, without joining potentially overlapping observations.
    pub client: Client,
    /// Snapshot availability and consent, independent of ordinary metrics.
    pub status: &'static str,
    /// Bounded-refresh outcome, or snapshot-only reporting.
    pub refresh_status: &'static str,
    /// Sanitized failure classification; never a source path or record.
    pub error: Option<String>,
    /// Aggregate observations, absent when the private snapshot cannot be read.
    pub observations: Option<Report>,
    /// Known reads divided by corresponding known input; null for no denominator.
    pub cache_read_share_percent: Option<f64>,
    /// Whether some accepted observations lack the share's paired counts.
    pub partial_denominator: bool,
    /// Source event interval is not retained by the current ingestion schema.
    pub observation_interval: Option<String>,
    /// Snapshot timestamps describe collection only, never source event times.
    pub interval_note: &'static str,
    /// Net input cost estimate, unavailable without explicit assumptions.
    pub estimated_net_usd: Option<String>,
    /// Baseline input cost under the explicit profile.
    pub estimated_baseline_usd: Option<String>,
    /// Ordinary/read/write input cost under the explicit profile.
    pub estimated_observed_usd: Option<String>,
    /// Pricing availability; source model/TTL evidence is never inferred.
    pub pricing_status: &'static str,
}
/// Versioned export independent of the compression report schema.
#[derive(Debug, Serialize)]
pub struct CacheReport {
    /// Cache report schema version.
    pub schema: u32,
    /// Covered cache-read token share, not a request hit rate or invoice metric.
    pub metric: &'static str,
    /// Client-specific reports; observations are never summed across clients.
    pub clients: Vec<ClientReport>,
    /// User-supplied whole-selection assumptions, distinct from observed model facts.
    pub pricing_assumptions: Option<pricing::Profile>,
}

/// Reads one private aggregate snapshot; never discovers or opens source logs.
pub fn snapshot(paths: &KedvioPaths, client: Client) -> ClientReport {
    match transcripts::status_for(paths, client) {
        Ok(report) => from_observations(client, report),
        Err(error) => ClientReport {
            client,
            status: "unavailable",
            refresh_status: "not_requested",
            error: Some(error.to_string()),
            observations: None,
            cache_read_share_percent: None,
            partial_denominator: false,
            observation_interval: None,
            interval_note: INTERVAL_NOTE,
            estimated_net_usd: None,
            estimated_baseline_usd: None,
            estimated_observed_usd: None,
            pricing_status: "no_profile",
        },
    }
}
const INTERVAL_NOTE: &str =
    "source event times unavailable; consent_at/refreshed_at are collection timestamps";
fn from_observations(client: Client, report: Report) -> ClientReport {
    let partial =
        report.accepted > 0 && (report.counts.input.is_none() || report.counts.read.is_none());
    let share = (report.covered_input > 0)
        .then(|| report.covered_read as f64 * 100.0 / report.covered_input as f64);
    ClientReport {
        client,
        status: if report.enabled {
            "enabled"
        } else if report.consent_at.is_some() {
            "disabled"
        } else {
            "not_enabled"
        },
        refresh_status: "not_requested",
        error: None,
        observations: Some(report),
        cache_read_share_percent: share,
        partial_denominator: partial,
        observation_interval: None,
        interval_note: INTERVAL_NOTE,
        estimated_net_usd: None,
        estimated_baseline_usd: None,
        estimated_observed_usd: None,
        pricing_status: "no_profile",
    }
}
/// Loads client-separated reports; refresh requires an explicit client and root.
pub fn load(paths: &KedvioPaths, client: Option<Client>, root: Option<&Path>) -> CacheReport {
    let clients = client.map_or_else(|| vec![Client::Codex, Client::Claude], |c| vec![c]);
    let clients = clients
        .into_iter()
        .map(|client| {
            let mut report = snapshot(paths, client);
            if let Some(root) = root {
                if report.status == "enabled" {
                    match transcripts::refresh_for(paths, root, client) {
                        Ok(observations) => {
                            report = from_observations(client, observations);
                            report.refresh_status = "refreshed";
                        }
                        Err(error) => {
                            report.refresh_status = "failed_snapshot_retained";
                            report.error = Some(error.to_string());
                        }
                    }
                } else {
                    report.refresh_status = "skipped_no_consent";
                }
            }
            report
        })
        .collect();
    CacheReport {
        schema: 1,
        metric: "covered_cache_read_input_token_share",
        clients,
        pricing_assumptions: None,
    }
}
impl ClientReport {
    /// Compact label shared by terminal reports and the dashboard.
    pub fn share_label(&self) -> String {
        match self.cache_read_share_percent {
            Some(value) => format!(
                "{value:.1}%{}",
                if self.partial_denominator {
                    " partial"
                } else {
                    ""
                }
            ),
            None => "unavailable".into(),
        }
    }
}
impl CacheReport {
    /// Human-readable cache report; never merged into compression savings.
    pub fn render_text(&self) -> String {
        let mut output = String::from(
            "Observed Prompt Cache Report (best effort; token share, not request hit rate)\n",
        );
        for client in &self.clients {
            output.push_str(&format!(
                "  {:?}: {} | cache-read share: {} | refresh: {}\n",
                client.client,
                client.status,
                client.share_label(),
                client.refresh_status
            ));
            if let Some(r) = &client.observations {
                output.push_str(&format!("    Adapter: {} | accepted: {} | conflicts: {}\n    Counts: input={} read={} write={} output={}\n    Covered input={} reads={} | coverage={}\n    Consent: {} | refreshed: {}\n    Last scan: rejected={} unsupported={} untested={} oversized={} partial={} uncertain={} skipped={} backlog={}\n", r.adapter, r.accepted, r.conflicts,
                    count(r.counts.input), count(r.counts.read), count(r.counts.write), count(r.counts.output),
                    r.covered_input, r.covered_read, r.coverage_kind,
                    r.consent_at.as_deref().unwrap_or("unavailable"), r.refreshed_at.as_deref().unwrap_or("unavailable"),
                    r.coverage.rejected, r.coverage.unsupported, r.coverage.untested, r.coverage.oversized, r.coverage.partial, r.coverage.uncertain, r.coverage.skipped, r.coverage.backlog));
            }
            output.push_str(&format!(
                "    Interval: {}\n    Net USD estimate: {}\n",
                client.interval_note,
                client
                    .estimated_net_usd
                    .as_deref()
                    .unwrap_or("unavailable (no qualified pricing)")
            ));
            output.push_str(&format!(
                "    Pricing: {} | baseline USD: {} | observed USD: {}\n",
                client.pricing_status,
                client
                    .estimated_baseline_usd
                    .as_deref()
                    .unwrap_or("unavailable"),
                client
                    .estimated_observed_usd
                    .as_deref()
                    .unwrap_or("unavailable")
            ));
            if let Some(error) = &client.error {
                output.push_str(&format!("    Unavailable detail: {error}\n"));
            }
        }
        if let Some(profile) = &self.pricing_assumptions {
            if let Ok(json) = serde_json::to_string_pretty(profile) {
                output.push_str(&format!(
                    "  Explicit assumptions (not observed model/TTL facts):\n{json}\n"
                ));
            }
        }
        output.push_str(
            "  Estimates are input-only, not invoice savings or Kedvio-attributed savings.\n",
        );
        output
    }
    /// Applies one explicitly selected client's whole-selection assumptions.
    pub fn with_pricing(mut self, profile: pricing::Profile) -> Result<Self, pricing::Error> {
        if self.clients.len() != 1 {
            return Err(pricing::Error::Profile);
        }
        for client in &mut self.clients {
            client.pricing_status = "unknown_counts_or_unavailable_snapshot";
            if let Some(observations) = &client.observations {
                if observations.accepted > 0 {
                    if let Some(estimate) = profile.estimate(&observations.counts)? {
                        client.estimated_net_usd = Some(estimate.net);
                        client.estimated_baseline_usd = Some(estimate.baseline);
                        client.estimated_observed_usd = Some(estimate.observed);
                        client.pricing_status = "explicit_whole_selection_assumptions";
                    }
                }
            }
        }
        self.pricing_assumptions = Some(profile);
        Ok(self)
    }
}
fn count(value: Option<u64>) -> String {
    value.map_or_else(|| "unknown".into(), |v| v.to_string())
}
/// Emits a report after validating client selection; ordinary savings is unaffected.
pub fn run(
    paths: &KedvioPaths,
    json: bool,
    client: Option<&str>,
    root: Option<&Path>,
    pricing_path: Option<&Path>,
) -> Result<(), KedvioError> {
    let client = match client {
        None => None,
        Some("codex") => Some(Client::Codex),
        Some("claude") => Some(Client::Claude),
        Some(_) => {
            return Err(KedvioError::Other(
                "cache client must be codex or claude".into(),
            ));
        }
    };
    // Validate explicit assumptions before any requested refresh can mutate state.
    let profile = pricing_path
        .map(pricing::Profile::read)
        .transpose()
        .map_err(|e| KedvioError::Other(e.to_string()))?;
    let mut report = load(paths, client, root);
    if let Some(profile) = profile {
        report = report
            .with_pricing(profile)
            .map_err(|e| KedvioError::Other(e.to_string()))?;
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        print!("{}", report.render_text());
    }
    Ok(())
}
