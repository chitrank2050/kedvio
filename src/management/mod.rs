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
