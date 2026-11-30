//! `ensemblr-feed`'s output is a document the parser accepts, written in
//! Ensemblr 0.2.6's key order and layout.
#![expect(
    clippy::expect_used,
    reason = "the helper outside #[test] functions fails the test on a broken fixture"
)]

use std::process::Command;

use ensemblr_update::{App, Arch, FeedDocument, Platform, Source, Target};

const ELECTRON_LINUX: &str = include_str!("fixtures/update-linux-x64.json");

/// Runs the writer in a scratch folder with `notes` and the extra `options`.
fn run(notes: &str, options: &[&str]) -> std::process::Output {
    let folder = tempfile::tempdir().expect("scratch folder");
    let notes_file = folder.path().join("notes.md");
    std::fs::write(&notes_file, notes).expect("notes written");
    Command::new(env!("CARGO_BIN_EXE_ensemblr-feed"))
        .args(["--version", "0.3.0", "--notes-file"])
        .arg(&notes_file)
        .args(options)
        .output()
        .expect("writer runs")
}

/// Checks that the Concierge feed names the release zip and survives parsing unchanged.
#[test]
fn its_output_round_trips_through_the_parser() {
    let output = run(
        "Needs macOS 14 or later.\n\n- one\n- two\n",
        &[
            "--app",
            "concierge",
            "--platform",
            "darwin",
            "--arch",
            "x64",
            "--pub-date",
            "2026-12-01T10:00:00Z",
        ],
    );
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8(output.stdout).expect("utf-8");
    let document = FeedDocument::parse(text.as_bytes()).expect("parses");
    assert_eq!(document.name, "0.3.0");
    assert_eq!(document.notes, "Needs macOS 14 or later.\n\n- one\n- two");
    assert_eq!(document.pub_date, "2026-12-01T10:00:00Z");
    assert_eq!(
        document.url,
        "https://github.com/ensemblr-hq/ensemblr/releases/download/v0.3.0/EnsemblrConcierge-0.3.0-darwin-x64.zip"
    );
    assert_eq!(document.to_json(), text);
    let target = Target::new(Platform::Darwin, Arch::X64).expect("shipped");
    assert_eq!(
        document.check_asset(&Source::github(), App::Concierge, target),
        Ok(())
    );
}

#[test]
fn its_layout_matches_electron_zero_two_six() {
    let output = run(
        "x",
        &["--app", "ensemblr", "--platform", "linux", "--arch", "x64"],
    );
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8(output.stdout).expect("utf-8");
    let layout = |json: &str| {
        json.lines()
            .map(|line| line.split(':').next().unwrap_or_default().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(layout(&text), layout(ELECTRON_LINUX));
}

#[test]
fn a_bad_version_or_date_fails_with_a_message_and_no_document() {
    let bad_version = Command::new(env!("CARGO_BIN_EXE_ensemblr-feed"))
        .args([
            "--app",
            "ensemblr",
            "--version",
            "v0.3.0",
            "--platform",
            "linux",
            "--arch",
            "x64",
            "--notes-file",
            "/nonexistent",
        ])
        .output()
        .expect("writer runs");
    assert!(!bad_version.status.success());
    assert_eq!(bad_version.stdout, Vec::<u8>::new());

    let bad_date = run(
        "x",
        &[
            "--app",
            "ensemblr",
            "--platform",
            "linux",
            "--arch",
            "x64",
            "--pub-date",
            "tomorrow",
        ],
    );
    assert!(!bad_date.status.success());
    assert_eq!(bad_date.stdout, Vec::<u8>::new());
}
