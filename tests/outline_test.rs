//! Integration tests for lexical-structural symbol outline mode (`kedvio outline`).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use tempfile::TempDir;

use kedvio::commands::outline::{SourceLanguage, SymbolKind, extract_outline, run};
use kedvio::core::paths::KedvioPaths;

#[test]
fn test_outline_rust_multi_symbol_spans_and_docstrings() {
    let rust_code = r#"//! Module documentation for service manager.

use std::collections::HashMap;
use std::sync::Arc;

/// Service configuration parameters.
#[derive(Debug, Clone)]
pub struct ServiceConfig {
    pub name: String,
    pub port: u16,
    pub enabled: bool,
}

/// Operational state of a service instance.
pub enum ServiceState {
    Starting,
    Running,
    Stopped,
}

/// Core service manager trait.
pub trait ServiceManager {
    fn start(&mut self) -> Result<(), String>;
    fn stop(&mut self) -> Result<(), String>;
}

impl ServiceConfig {
    /// Creates a new default configuration.
    pub fn new(name: &str, port: u16) -> Self {
        Self {
            name: name.to_string(),
            port,
            enabled: true,
        }
    }
}

pub async fn run_service(config: ServiceConfig) -> Result<(), String> {
    println!("Running {}", config.name);
    Ok(())
}
"#;

    let outline = extract_outline("src/service.rs", rust_code);
    assert_eq!(outline.language, SourceLanguage::Rust);
    assert_eq!(outline.total_lines, 41);

    // Verify symbols
    let symbols = &outline.symbols;
    assert!(symbols.iter().any(|s| s.kind == SymbolKind::Import));

    let struct_item = symbols
        .iter()
        .find(|s| s.signature == "pub struct ServiceConfig")
        .unwrap();
    assert_eq!(struct_item.kind, SymbolKind::Type);
    assert_eq!(struct_item.visibility.as_deref(), Some("pub"));
    assert_eq!(
        struct_item.doc.as_deref(),
        Some("Service configuration parameters.")
    );
    assert_eq!(struct_item.start_line, 8);
    assert_eq!(struct_item.end_line, 12);

    let enum_item = symbols
        .iter()
        .find(|s| s.signature == "pub enum ServiceState")
        .unwrap();
    assert_eq!(enum_item.kind, SymbolKind::Enum);
    assert_eq!(enum_item.start_line, 15);
    assert_eq!(enum_item.end_line, 19);

    let trait_item = symbols
        .iter()
        .find(|s| s.signature == "pub trait ServiceManager")
        .unwrap();
    assert_eq!(trait_item.kind, SymbolKind::Trait);
    assert_eq!(trait_item.start_line, 22);
    assert_eq!(trait_item.end_line, 25);

    let fn_item = symbols
        .iter()
        .find(|s| s.signature.starts_with("pub async fn run_service"))
        .unwrap();
    assert_eq!(fn_item.kind, SymbolKind::Function);
    assert_eq!(fn_item.start_line, 38);
    assert_eq!(fn_item.end_line, 41);

    // Verify text representation
    let text = outline.render_text();
    assert!(text.contains("Outline for src/service.rs (41 lines"));
    assert!(text.contains("L008-L012: pub struct ServiceConfig"));
    assert!(text.contains("L015-L019: pub enum ServiceState"));
    assert!(text.contains("L022-L025: pub trait ServiceManager"));
    assert!(text.contains("L038-L041: pub async fn run_service"));
}

#[test]
fn test_outline_typescript_signatures_and_interfaces() {
    let ts_code = r#"import { Request, Response } from 'express';

/** User account interface. */
export interface UserAccount {
    id: string;
    email: string;
    roles: string[];
}

export type AccountStatus = 'active' | 'suspended' | 'deleted';

export class UserManager {
    private users: Map<string, UserAccount> = new Map();

    public getUser(id: string): UserAccount | undefined {
        return this.users.get(id);
    }
}

export async function authenticate(token: string): Promise<UserAccount | null> {
    if (!token) return null;
    return null;
}
"#;

    let outline = extract_outline("services/user.ts", ts_code);
    assert_eq!(outline.language, SourceLanguage::TypeScript);

    let iface = outline
        .symbols
        .iter()
        .find(|s| s.signature == "export interface UserAccount")
        .unwrap();
    assert_eq!(iface.kind, SymbolKind::Interface);
    assert_eq!(iface.doc.as_deref(), Some("User account interface."));
    assert_eq!(iface.start_line, 4);
    assert_eq!(iface.end_line, 8);

    let typ = outline
        .symbols
        .iter()
        .find(|s| s.signature.starts_with("export type AccountStatus"))
        .unwrap();
    assert_eq!(typ.kind, SymbolKind::Type);

    let cls = outline
        .symbols
        .iter()
        .find(|s| s.signature == "export class UserManager")
        .unwrap();
    assert_eq!(cls.kind, SymbolKind::Type);
    assert_eq!(cls.start_line, 12);
    assert_eq!(cls.end_line, 18);

    let fn_sym = outline
        .symbols
        .iter()
        .find(|s| {
            s.signature
                .starts_with("export async function authenticate")
        })
        .unwrap();
    assert_eq!(fn_sym.kind, SymbolKind::Function);
    assert_eq!(fn_sym.start_line, 20);
    assert_eq!(fn_sym.end_line, 23);
}

#[test]
fn test_outline_python_classes_and_methods() {
    let py_code = r#"import asyncio
from typing import List, Optional

class TaskQueue:
    def __init__(self, max_concurrency: int = 5):
        self.max_concurrency = max_concurrency
        self._queue = []

    async def enqueue(self, task: dict) -> None:
        self._queue.append(task)

    def size(self) -> int:
        return len(self._queue)

async def worker_loop(queue: TaskQueue) -> None:
    while True:
        await asyncio.sleep(1)
"#;

    let outline = extract_outline("queue_worker.py", py_code);
    assert_eq!(outline.language, SourceLanguage::Python);

    let cls = outline
        .symbols
        .iter()
        .find(|s| s.signature == "class TaskQueue")
        .unwrap();
    assert_eq!(cls.kind, SymbolKind::Type);
    assert_eq!(cls.start_line, 4);
    assert!(cls.end_line >= 13);

    let fn_sym = outline
        .symbols
        .iter()
        .find(|s| s.signature == "async def worker_loop(queue: TaskQueue) -> None")
        .unwrap();
    assert_eq!(fn_sym.kind, SymbolKind::Function);
    assert_eq!(fn_sym.start_line, 15);
    assert_eq!(fn_sym.end_line, 17);
}

#[test]
fn test_outline_cli_run_text_and_json() {
    let temp = TempDir::new().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("kedvio"));
    paths.ensure_dirs().unwrap();

    let sample_file = temp.path().join("calculator.rs");
    let sample_code = r#"pub struct Calculator;

impl Calculator {
    pub fn add(a: i32, b: i32) -> i32 {
        a + b
    }
}
"#;
    fs::write(&sample_file, sample_code).unwrap();

    // 1. Text mode
    let res = run(&paths, &sample_file, false, false);
    assert!(res.is_ok());

    // 2. Types-only mode
    let res_types = run(&paths, &sample_file, true, false);
    assert!(res_types.is_ok());

    // 3. JSON mode
    let res_json = run(&paths, &sample_file, false, true);
    assert!(res_json.is_ok());

    // 4. Non-existent file
    let missing_file = temp.path().join("non_existent.rs");
    let err = run(&paths, &missing_file, false, false);
    assert!(err.is_err());
}

#[test]
fn test_outline_types_only_filter() {
    let rust_code = r#"pub struct Account {
    pub id: u64,
}

pub enum Role {
    Admin,
    User,
}

pub fn create_account() -> Account {
    Account { id: 1 }
}
"#;

    let outline = extract_outline("src/account.rs", rust_code);
    assert_eq!(outline.symbols.len(), 3);

    let types_only: Vec<_> = outline
        .symbols
        .into_iter()
        .filter(|s| {
            matches!(
                s.kind,
                SymbolKind::Type | SymbolKind::Enum | SymbolKind::Interface | SymbolKind::Trait
            )
        })
        .collect();

    assert_eq!(types_only.len(), 2);
    assert_eq!(types_only[0].signature, "pub struct Account");
    assert_eq!(types_only[1].signature, "pub enum Role");
}

/// Each `impl` used to repeat every following line, so 48 KB of them needed 435 MB.
#[test]
fn unfinished_impl_lines_do_not_multiply_the_outline() {
    for ending in ["", "{}\n", "{\n"] {
        let source = format!("{}{ending}", "impl<\n".repeat(8_000));
        let outline = extract_outline("src/lib.rs", &source);
        let size: usize = outline.symbols.iter().map(|s| s.signature.len()).sum();
        assert!(size <= source.len(), "{size} bytes from {}", source.len());
    }

    let source = "impl<T> Store<T>\nwhere\n    T: Clone,\n{\n    pub fn get(&self) {}\n}\n";
    let outline = extract_outline("src/lib.rs", source);
    let found: Vec<_> = outline
        .symbols
        .iter()
        .map(|s| (s.start_line, s.end_line, s.signature.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (1, 6, "impl<T> Store<T> where T: Clone,"),
            (5, 5, "pub fn get(&self)")
        ]
    );
}

/// A source-named link to an endless or huge file must not be read into memory.
#[test]
fn outline_refuses_oversized_and_special_files() {
    let temp = TempDir::new().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));

    let huge = temp.path().join("huge.rs");
    let file = fs::File::create(&huge).unwrap();
    file.set_len(17 * 1024 * 1024).unwrap();
    let error = run(&paths, &huge, false, false).unwrap_err().to_string();
    assert!(error.contains("larger than 16 MiB"), "{error}");

    let endless = temp.path().join("lib.rs");
    std::os::unix::fs::symlink("/dev/zero", &endless).unwrap();
    let error = run(&paths, &endless, false, false).unwrap_err().to_string();
    assert!(error.contains("not a regular file"), "{error}");

    // A link to an ordinary source file still works.
    let source = temp.path().join("real.rs");
    fs::write(&source, "pub fn a() {}\n").unwrap();
    let link = temp.path().join("link.rs");
    std::os::unix::fs::symlink(&source, &link).unwrap();
    run(&paths, &link, false, false).unwrap();
}
