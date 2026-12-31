//! Shared inspection and reviewed operations for terminal and native interfaces.

pub mod inspect;
pub mod models;
pub mod optimizer;

mod mechanisms;
mod read;

#[cfg(unix)]
pub mod error;
#[cfg(unix)]
mod private;
#[cfg(unix)]
mod storage;
pub(crate) use storage::BUCKETS;

#[cfg(unix)]
pub mod apply;
#[cfg(unix)]
pub mod plan;

#[cfg(unix)]
mod bootstrap;

#[cfg(unix)]
mod mcp;

#[cfg(unix)]
mod setup;

#[cfg(unix)]
mod release_http;
#[cfg(unix)]
pub mod releases;

#[cfg(unix)]
mod release_probe;

#[cfg(unix)]
mod release_install;

/// Bounded passive native reports.
#[cfg(unix)]
pub mod query;
/// Catalog and local installation evidence.
#[cfg(unix)]
pub mod tools;

#[cfg(unix)]
mod tool_apply;
#[cfg(unix)]
pub(crate) mod tool_plan;
/// Reviewed batch tool update reports.
#[cfg(unix)]
pub mod update_all;

#[cfg(unix)]
mod remove_all;

#[cfg(unix)]
mod measurement_settings;

#[cfg(unix)]
mod artifact_actions;

#[cfg(unix)]
mod workspace;
