//! Command implementations for the Kedvio CLI.

pub mod benchmark;
/// Where the money goes, estimated at list prices.
#[cfg(unix)]
pub mod bill;
/// Observed prompt-cache reports, separate from compression estimates.
#[cfg(unix)]
pub mod cache;
pub mod clients;
pub mod doctor;
pub mod expand;
pub mod inspect;
pub mod learn;
pub mod licenses;
#[cfg(unix)]
pub mod manage;
pub mod map;
pub mod mcp;
pub mod metrics;
pub mod optimize;
pub mod outline;
pub mod pack;
pub mod plan;
pub(crate) mod prompt;
pub mod repair;
pub mod rollback;
pub mod rtk_commands;
pub mod savings;
pub mod setup;
pub mod status;
pub mod tool_calls;
pub mod tools;
pub mod uninstall;
pub mod update;

/// Explicitly scoped, session-bound stdio MCP tools.
#[cfg(unix)]
pub mod serve;
