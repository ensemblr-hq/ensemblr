//! UI language changes in tests hold the shared language guard.

use super::super::rust_files;
use std::path::Path;

/// Returns unguarded language setters in attributed test functions of rustfmt-formatted `source`.
fn unguarded(source: &str) -> Vec<usize> {
    let mut test = false;
    let mut body = None;
    let mut guarded = false;
    let mut found = Vec::new();
    for (line, text) in source.lines().enumerate() {
        let trimmed = text.trim_start();
        if ["#[test]", "#[gpui::test", "#[tokio::test"]
            .iter()
            .any(|attribute| trimmed.starts_with(attribute))
        {
            test = true;
        }
        if trimmed.starts_with("fn ") || trimmed.starts_with("async fn ") {
            body = test.then_some(text.len() - trimmed.len());
            guarded = false;
            test = false;
        }
        if let Some(indent) = body {
            if trimmed.starts_with("let ") && trimmed.contains("ensemblr_lang::serial()") {
                guarded = true;
            }
            if (trimmed.starts_with("ensemblr_lang::set(")
                || trimmed.starts_with("if ensemblr_lang::set("))
                && !guarded
            {
                found.push(line + 1);
            }
            if text == format!("{}{}", " ".repeat(indent), '}') {
                body = None;
            }
        }
    }
    found
}

/// Every attributed test in both desktop apps and their shared UI serializes language changes.
#[test]
fn language_setters_in_tests_hold_the_serial_guard() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = Vec::new();
    for directory in [
        "crates/ensemblr-ui/src",
        "apps/concierge/crates/concierge-app/src",
        "apps/ensemblr/crates/ensemblr-app/src",
    ] {
        for path in rust_files(&root.join(directory), &[], &[]).unwrap() {
            let source = std::fs::read_to_string(&path).unwrap();
            found.extend(
                unguarded(&source)
                    .into_iter()
                    .map(|line| format!("{}:{line}", path.display())),
            );
        }
    }
    assert!(
        found.is_empty(),
        "language setters without ensemblr_lang::serial():\n{}",
        found.join("\n")
    );
}

/// Setters in production and snapshot helpers do not count, and guards belong to each test.
#[test]
fn language_scan_distinguishes_test_functions_and_their_guards() {
    let source = "fn production() { ensemblr_lang::set(language); }\n\
        fn snapshot() { ensemblr_lang::set(language); }\n\
        #[test]\nfn guarded() {\n    let _language = ensemblr_lang::serial();\n    ensemblr_lang::set(language);\n}\n\
        #[gpui::test]\nfn missing() {\n    ensemblr_lang::set(language);\n}\n";
    assert_eq!(unguarded(source), [10]);
}
