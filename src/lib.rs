//! Kedvio: Local-first tool manager for AI coding agents.
//!
//! This library is internal: it exists so the `kedvio` program and its tests can share code.
//! It is not a stable API, and any item can change or disappear in any release.

pub mod catalog;
pub mod cli;
pub mod clients;
pub mod commands;
pub mod config;
pub mod core;
pub mod dashboard;
pub mod download;
pub mod health;
pub mod integrations;
pub mod management;
pub mod metrics;
pub mod optimizer;
pub mod platform;
pub mod runtime;
pub mod state;
