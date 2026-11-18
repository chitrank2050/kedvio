//! Passive measurement summaries and independently reviewed output consent.

use super::{
    error::Error,
    plan::{Effect, Fingerprint, ManagementRequest, MeasurementTarget},
};
use crate::{core::paths::KedvioPaths, metrics::transcripts};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

pub(super) fn recording_fingerprint(paths: &KedvioPaths) -> Result<Vec<Fingerprint>, Error> {
    let relative = Path::new("metrics.enabled");
    let bytes = super::read::bounded(&paths.root, relative).map_err(|_| Error::UnsafePath)?;
    if bytes.as_deref().is_some_and(|bytes| bytes != b"enabled\n") {
        return Err(Error::Storage);
    }
    Ok(vec![Fingerprint {
        root: true,
        path: relative.into(),
        sha256: bytes.map(|bytes| hex::encode(Sha256::digest(bytes))),
    }])
}

pub(super) fn set_recording(
    paths: &KedvioPaths,
    enabled: bool,
    expected: &[Fingerprint],
) -> Result<(), Error> {
    crate::metrics::MetricsLedger::set_recording_enabled_checked(
        &paths.metrics,
        &paths.metrics_lock,
        enabled,
        || {
            if recording_fingerprint(paths).map_err(std::io::Error::other)? != expected {
                return Err(std::io::Error::other(
                    "recording consent changed after review",
                ));
            }
            Ok(())
        },
    )
    .map_err(|_| Error::StalePlan)
}

pub(super) fn snapshot(paths: &KedvioPaths, home: &Path) -> Result<Value, Error> {
    let recording = recording_fingerprint(paths)?[0].sha256.is_some();
    let report = |client| match transcripts::status_read_only_for(paths, client) {
        Ok(report) => {
            let history = transcripts::history_read_only_for(paths, client)
                .map_err(|_| Error::Storage)
                .ok()
                .flatten();
            let source = source_preference(paths, home, client, report.consent_at.as_deref())
                .ok()
                .flatten();
            json!({"report": report, "sourceRoot": source, "history": history, "error": null})
        }
        Err(_) => json!({"report": null, "sourceRoot": null, "error": "state_unavailable"}),
    };
    Ok(json!({
        "outputRecording": recording,
        "rtkResetAvailable": false,
        "rtkResetUnavailableReason": "RTK history reset requires a separately verified ownership and result contract; Kedvio resets do not touch RTK history",
        "claude": report(transcripts::Client::Claude),
        "codex": report(transcripts::Client::Codex)
    }))
}

pub(super) fn storage(paths: &KedvioPaths) -> Result<Value, Error> {
    super::artifact_actions::storage(paths)
}

fn provider(target: MeasurementTarget) -> Option<transcripts::Client> {
    match target {
        MeasurementTarget::Output => None,
        MeasurementTarget::Claude => Some(transcripts::Client::Claude),
        MeasurementTarget::Codex => Some(transcripts::Client::Codex),
    }
}
fn snapshot_path(client: transcripts::Client) -> std::path::PathBuf {
    Path::new(match client {
        transcripts::Client::Claude => "transcripts-claude",
        transcripts::Client::Codex => "transcripts",
    })
    .join("snapshot.json")
}
fn fingerprint(paths: &KedvioPaths, path: &Path, limit: u64) -> Result<Fingerprint, Error> {
    let bytes =
        super::read::bounded_with_limit(&paths.root, path, limit).map_err(|_| Error::UnsafePath)?;
    Ok(Fingerprint {
        root: true,
        path: path.into(),
        sha256: bytes.map(|bytes| hex::encode(Sha256::digest(bytes))),
    })
}
fn transcript_client(request: &ManagementRequest) -> Option<transcripts::Client> {
    match request {
        ManagementRequest::EnableTranscriptAccounting { client, .. }
        | ManagementRequest::DisableTranscriptAccounting { client }
        | ManagementRequest::RefreshTranscriptAccounting { client, .. } => Some(*client),
        ManagementRequest::ResetMeasurements { target, .. } => provider(*target),
        _ => None,
    }
}
pub(super) fn handles(request: &ManagementRequest) -> bool {
    matches!(
        request,
        ManagementRequest::SetOutputRecording { .. }
            | ManagementRequest::EnableTranscriptAccounting { .. }
            | ManagementRequest::DisableTranscriptAccounting { .. }
            | ManagementRequest::RefreshTranscriptAccounting { .. }
            | ManagementRequest::ResetMeasurements { .. }
            | ManagementRequest::PruneMeasurements { .. }
    )
}
pub(super) fn preflight(
    paths: &KedvioPaths,
    request: &ManagementRequest,
) -> Result<Vec<Fingerprint>, Error> {
    match request {
        ManagementRequest::SetOutputRecording { .. } => return recording_fingerprint(paths),
        ManagementRequest::EnableTranscriptAccounting {
            client,
            source_root,
            history,
        } => transcripts::review_source(paths, *client, source_root, Some(*history), false)
            .map_err(|_| Error::InvalidPlan)?,
        ManagementRequest::RefreshTranscriptAccounting {
            client,
            source_root,
        } => transcripts::review_source(paths, *client, source_root, None, true)
            .map_err(|_| Error::InvalidPlan)?,
        ManagementRequest::ResetMeasurements {
            include_rtk: true, ..
        } => return Err(Error::Unsupported),
        ManagementRequest::PruneMeasurements { before } => {
            crate::metrics::normalize_timestamp(before).map_err(|_| Error::InvalidPlan)?;
        }
        _ => (),
    }
    if let Some(client) = transcript_client(request) {
        transcripts::status_read_only_for(paths, client).map_err(|_| Error::Storage)?;
        return Ok(vec![fingerprint(
            paths,
            &snapshot_path(client),
            4 * 1024 * 1024,
        )?]);
    }
    Ok(vec![
        fingerprint(
            paths,
            Path::new("metrics.jsonl"),
            crate::metrics::MAX_METRICS_BYTES as u64,
        )?,
        fingerprint(
            paths,
            Path::new("metrics.json"),
            crate::metrics::MAX_METRICS_BYTES as u64,
        )?,
    ])
}
pub(super) fn effects(
    paths: &KedvioPaths,
    request: &ManagementRequest,
) -> Result<Vec<Effect>, Error> {
    let (path, change) = match request {
        ManagementRequest::SetOutputRecording { enabled } => (paths.metrics.with_extension("enabled"), format!("{} future local output recording; preserve observations and independent transcript consent", if *enabled { "Enable" } else { "Disable" })),
        ManagementRequest::EnableTranscriptAccounting { client, history, .. } => (paths.root.join(snapshot_path(*client)), format!("Enable only the selected provider's accounting with {history:?} history; New baselines existing source files without adding their counts. Source logs remain unchanged")),
        ManagementRequest::DisableTranscriptAccounting { client } => (paths.root.join(snapshot_path(*client)), "Stop selected provider ingestion; retain observations, source selection and history".into()),
        ManagementRequest::RefreshTranscriptAccounting { client, .. } => (paths.root.join(snapshot_path(*client)), "Read one bounded source slice for the consented provider; store aggregate observations only and leave source logs unchanged".into()),
        ManagementRequest::ResetMeasurements { target, include_rtk: false } => (provider(*target).map_or_else(|| paths.metrics.clone(), |client| paths.root.join(snapshot_path(client))), "Reset only selected measurements; preserve recording/transcript consent, checkpoints and original source logs. Previously counted response identities remain excluded from future counts".into()),
        ManagementRequest::PruneMeasurements { before } => (paths.metrics.clone(), format!("Prune output observations before {}; preserve consent and all transcript observations", crate::metrics::normalize_timestamp(before).map_err(|_| Error::InvalidPlan)?)),
        _ => return Err(Error::Unsupported),
    };
    let mut effects = vec![Effect {
        path,
        change,
        network: false,
    }];
    if let ManagementRequest::EnableTranscriptAccounting { client, .. }
    | ManagementRequest::RefreshTranscriptAccounting { client, .. } = request
    {
        effects.push(Effect { path: paths.root.join("management/installations").join(format!("{}.json", preference_id(*client))), change: "Remember this explicitly selected source path in authenticated private management preferences, bound to this home and consent. No source text is stored".into(), network: false });
    }
    Ok(effects)
}
pub(super) fn apply(
    paths: &KedvioPaths,
    home: &Path,
    request: &ManagementRequest,
    expected: &[Fingerprint],
) -> Result<(), Error> {
    if let ManagementRequest::SetOutputRecording { enabled } = request {
        return set_recording(paths, *enabled, expected);
    }
    if let Some(client) = transcript_client(request) {
        let hash = expected
            .first()
            .ok_or(Error::InvalidPlan)?
            .sha256
            .as_deref();
        let change = match request {
            ManagementRequest::EnableTranscriptAccounting {
                source_root,
                history,
                ..
            } => transcripts::ReviewedChange::Enable {
                root: source_root,
                history: *history,
            },
            ManagementRequest::DisableTranscriptAccounting { .. } => {
                transcripts::ReviewedChange::Disable
            }
            ManagementRequest::RefreshTranscriptAccounting { source_root, .. } => {
                transcripts::ReviewedChange::Refresh { root: source_root }
            }
            ManagementRequest::ResetMeasurements { .. } => transcripts::ReviewedChange::ResetCounts,
            _ => return Err(Error::Unsupported),
        };
        let report = transcripts::apply_reviewed(paths, client, hash, change)
            .map_err(|_| Error::StalePlan)?;
        if let ManagementRequest::EnableTranscriptAccounting { source_root, .. }
        | ManagementRequest::RefreshTranscriptAccounting { source_root, .. } = request
        {
            save_source(
                paths,
                home,
                client,
                source_root,
                report.consent_at.as_deref().ok_or(Error::Storage)?,
            )?;
        }
        return Ok(());
    }
    let cutoff = if let ManagementRequest::PruneMeasurements { before } = request {
        Some(before.as_str())
    } else {
        None
    };
    crate::metrics::MetricsLedger::edit_reviewed(&paths.metrics, cutoff, || {
        if preflight(paths, request).map_err(std::io::Error::other)? != expected {
            return Err(std::io::Error::other(
                "measurement state changed after review",
            ));
        }
        Ok(())
    })
    .map_err(|_| Error::StalePlan)?;
    Ok(())
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SourcePreference {
    home: std::path::PathBuf,
    source_root: std::path::PathBuf,
    consent_at: String,
}
fn preference_id(client: transcripts::Client) -> String {
    hex::encode(Sha256::digest(format!("transcript-source-v1:{client:?}")))[..32].into()
}
fn save_source(
    paths: &KedvioPaths,
    home: &Path,
    client: transcripts::Client,
    source_root: &Path,
    consent_at: &str,
) -> Result<(), Error> {
    let value = SourcePreference {
        home: home.canonicalize().map_err(|_| Error::UnsafePath)?,
        source_root: source_root.canonicalize().map_err(|_| Error::UnsafePath)?,
        consent_at: consent_at.into(),
    };
    super::storage::Store::open(paths)?.write("installations", &preference_id(client), &value)
}
fn source_preference(
    paths: &KedvioPaths,
    home: &Path,
    client: transcripts::Client,
    consent_at: Option<&str>,
) -> Result<Option<std::path::PathBuf>, Error> {
    if super::read::bounded(&paths.root, Path::new("management/key"))
        .map_err(|_| Error::Storage)?
        .is_none()
    {
        return Ok(None);
    }
    let store = super::storage::Store::read_only(paths)?;
    let preference: Option<SourcePreference> =
        store.read("installations", &preference_id(client))?;
    Ok(preference
        .filter(|value| {
            home.canonicalize().is_ok_and(|home| value.home == home)
                && Some(value.consent_at.as_str()) == consent_at
        })
        .map(|value| value.source_root))
}
