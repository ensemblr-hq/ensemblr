//! Checks a crate's catalogue as its `catalogue_tests` does, without
//! building the crate: every language of `Language::ALL`, every file its
//! English folder holds (ADR 0212). For translators, who change only the
//! `.ftl` files and would otherwise rebuild a whole app for each check.
//!
//! `cargo run -p ensemblr-lang --example check_catalogue -- <crate dir>...`
//! prints each problem on a line of its own and exits 1 when there is any.

use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

use ensemblr_lang::Language;

/// Checks each crate directory named on the command line.
///
/// Returns failure when any catalogue has a problem, or no directory was
/// named.
fn main() -> ExitCode {
    let crates: Vec<String> = env::args().skip(1).collect();
    if crates.is_empty() {
        eprintln!("usage: check_catalogue <crate dir>...");
        return ExitCode::FAILURE;
    }
    let languages: Vec<&str> = Language::ALL
        .iter()
        .map(|language| language.code())
        .collect();
    let mut problems = 0_usize;
    for dir in &crates {
        let files = english_files(Path::new(dir));
        let file_refs: Vec<&str> = files.iter().map(String::as_str).collect();
        for problem in ensemblr_lang::check::catalogue(dir, &languages, &file_refs) {
            println!("{dir}: {problem}");
            problems += 1;
        }
    }
    if problems == 0 {
        ExitCode::SUCCESS
    } else {
        eprintln!("{problems} problems");
        ExitCode::FAILURE
    }
}

/// The stems of the `.ftl` files in `dir`'s English folder, sorted.
fn english_files(dir: &Path) -> Vec<String> {
    let mut files: Vec<String> = fs::read_dir(dir.join("locales").join("en"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "ftl"))
        .filter_map(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .collect();
    files.sort();
    files
}
