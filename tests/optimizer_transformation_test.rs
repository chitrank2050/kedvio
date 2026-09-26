//! Tests for output transformation usefulness, fact preservation, and byte reduction.
//!
//! Validates that the experimental repetition folding preserves critical diagnostic
//! facts (file paths, line numbers, test results, error messages) across common Bash
//! output types while measuring byte reduction independently of output quality.

use kedvio::optimizer::fold_repeated_lines;

/// A corpus sample representing a common Bash command output category.
struct CorpusCase {
    name: &'static str,
    input: &'static str,
    critical_facts: &'static [&'static str],
    expect_folded: bool,
}

#[test]
fn test_corpus_preserves_facts_and_measures_reduction() {
    let cases = [
        CorpusCase {
            name: "build_log_with_consecutive_repeated_warnings",
            input: "\
   Compiling libc v0.2.155
   Compiling serde v1.0.200
src/core.rs:42:9: warning: unused variable `temp` [-Wunused-variable]
src/core.rs:42:9: warning: unused variable `temp` [-Wunused-variable]
src/core.rs:42:9: warning: unused variable `temp` [-Wunused-variable]
src/core.rs:42:9: warning: unused variable `temp` [-Wunused-variable]
   Compiling kedvio v0.2.0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.45s
",
            critical_facts: &[
                "Compiling libc v0.2.155",
                "Compiling serde v1.0.200",
                "Compiling kedvio v0.2.0",
                "Finished `dev` profile",
                "src/core.rs:42:9: warning: unused variable `temp`",
                "[repeated 4 times]",
            ],
            expect_folded: true,
        },
        CorpusCase {
            name: "build_log_multiline_block_warnings_preserved_without_alteration",
            input: "\
   Compiling libc v0.2.155
warning: unused variable: `temp`
  --> src/core.rs:42:9
warning: unused variable: `temp`
  --> src/core.rs:42:9
   Compiling kedvio v0.2.0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.45s
",
            critical_facts: &[
                "Compiling libc v0.2.155",
                "warning: unused variable: `temp`",
                "--> src/core.rs:42:9",
                "Compiling kedvio v0.2.0",
                "Finished `dev` profile",
            ],
            expect_folded: false,
        },
        CorpusCase {
            name: "test_runner_output",
            input: "\
running 5 tests
test tests::test_alpha ... ok
test tests::test_beta ... ok
test tests::test_gamma ... FAILED
test tests::test_delta ... ok
test tests::test_epsilon ... ok

failures:

---- tests::test_gamma stdout ----
thread 'tests::test_gamma' panicked at tests/common.rs:88:9:
assertion `left == right` failed
  left: 404
 right: 200

failures:
    tests::test_gamma

test result: FAILED. 4 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s
",
            critical_facts: &[
                "running 5 tests",
                "test tests::test_alpha ... ok",
                "test tests::test_beta ... ok",
                "test tests::test_gamma ... FAILED",
                "assertion `left == right` failed",
                "left: 404",
                "right: 200",
                "tests/common.rs:88:9",
                "test result: FAILED. 4 passed; 1 failed",
            ],
            expect_folded: false,
        },
        CorpusCase {
            name: "repetitive_runtime_warnings",
            input: "\
[WARN] Connection pool exhausted, retrying in 500ms...
[WARN] Connection pool exhausted, retrying in 500ms...
[WARN] Connection pool exhausted, retrying in 500ms...
[WARN] Connection pool exhausted, retrying in 500ms...
[WARN] Connection pool exhausted, retrying in 500ms...
[WARN] Connection pool exhausted, retrying in 500ms...
[WARN] Connection pool exhausted, retrying in 500ms...
[WARN] Connection pool exhausted, retrying in 500ms...
[INFO] Connection established successfully to postgres://db.internal:5432/kedvio
",
            critical_facts: &[
                "[WARN] Connection pool exhausted, retrying in 500ms...",
                "[INFO] Connection established successfully to postgres://db.internal:5432/kedvio",
                "[repeated 8 times]",
            ],
            expect_folded: true,
        },
        CorpusCase {
            name: "unique_lines_git_status",
            input: "\
On branch feat/v2-metrics
Your branch is up to date with 'origin/feat/v2-metrics'.

Changes not staged for commit:
  (use \"git add <file>...\" to update what will be committed)
  (use \"git restore <file>...\" to discard changes in working directory)
\tmodified:   Cargo.toml
\tmodified:   src/lib.rs

Untracked files:
  (use \"git add <file>...\" to include in what will be committed)
\ttests/optimizer_transformation_test.rs

no changes added to commit (use \"git add\" to track)
",
            critical_facts: &[
                "On branch feat/v2-metrics",
                "modified:   Cargo.toml",
                "modified:   src/lib.rs",
                "tests/optimizer_transformation_test.rs",
                "no changes added to commit",
            ],
            expect_folded: false,
        },
        CorpusCase {
            name: "compiler_error",
            input: "\
error[E0425]: cannot find value `unresolved_symbol` in this scope
  --> src/main.rs:18:5
   |
18 |     unresolved_symbol();
   |     ^^^^^^^^^^^^^^^^^ not found in this scope
   |
help: a function with a similar name exists: `resolved_symbol`
   |
18 |     resolved_symbol();
   |     ~~~~~~~~~~~~~~~

error: could not compile `kedvio` (bin \"kedvio\") due to 1 previous error
",
            critical_facts: &[
                "error[E0425]: cannot find value `unresolved_symbol` in this scope",
                "src/main.rs:18:5",
                "unresolved_symbol();",
                "help: a function with a similar name exists: `resolved_symbol`",
                "could not compile `kedvio`",
            ],
            expect_folded: false,
        },
        CorpusCase {
            name: "mixed_build_and_diagnostics",
            input: "\
   Compiling kedvio-core v0.1.0
   Compiling kedvio-cli v0.1.0
DEBUG: polling background service on port 8080...
DEBUG: polling background service on port 8080...
DEBUG: polling background service on port 8080...
DEBUG: polling background service on port 8080...
DEBUG: polling background service on port 8080...
DEBUG: polling background service on port 8080...
DEBUG: background service is ready
    Finished `release` profile [optimized] target(s) in 3.12s
",
            critical_facts: &[
                "Compiling kedvio-core v0.1.0",
                "Compiling kedvio-cli v0.1.0",
                "DEBUG: polling background service on port 8080...",
                "DEBUG: background service is ready",
                "Finished `release` profile [optimized]",
                "[repeated 6 times]",
            ],
            expect_folded: true,
        },
    ];

    for case in &cases {
        let transformed = fold_repeated_lines(case.input);

        // Quality check: ensure all critical facts an agent relies on are preserved
        for fact in case.critical_facts {
            assert!(
                transformed.contains(fact),
                "Quality failure in case '{}': missing fact '{}'\nTransformed output:\n{}",
                case.name,
                fact,
                transformed
            );
        }

        // Byte reduction check: separate measure from quality
        let original_bytes = case.input.len();
        let transformed_bytes = transformed.len();
        if case.expect_folded {
            assert!(
                transformed_bytes < original_bytes,
                "Case '{}' expected byte reduction: original {} vs transformed {}",
                case.name,
                original_bytes,
                transformed_bytes
            );
        } else {
            assert_eq!(
                transformed_bytes, original_bytes,
                "Case '{}' expected unchanged bytes: original {} vs transformed {}",
                case.name, original_bytes, transformed_bytes
            );
            assert_eq!(
                transformed, case.input,
                "Case '{}' expected identical content",
                case.name
            );
        }
    }
}

#[test]
fn safety_bails_out_on_carriage_return_progress_bars() {
    let input = "Downloading 10%\rDownloading 20%\rDownloading 100%\nDone\n";
    let output = fold_repeated_lines(input);
    assert_eq!(output, input, "must not alter carriage-return output");
}

#[test]
fn does_not_fold_when_replacement_is_not_smaller() {
    // If a short line repeats only twice, replacing it with ` [repeated 2 times]`
    // might be longer than the original lines. The transformation must preserve
    // original text unless byte count strictly decreases.
    let input = "a\na\n";
    let output = fold_repeated_lines(input);
    assert_eq!(output, input);
}
