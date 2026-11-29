//! The updater against a local server that plays GitHub, on the Linux target
//! (which runs on any host) and, on macOS, the Darwin one.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use super::*;
use crate::feed::FeedError;
use crate::fetch::FetchError;
use crate::source::Source;
use crate::target::{App, Arch, Platform, Target};
use crate::test_support::{Reply, Stub};
use crate::verify::VerifyError;
use crate::watchdog::{self, Outcome};

const GOOD_KEY: &str = "RWRU43gPV+KovkPLzvFi8ZKq+dX4+Ah2mSLdASkRuBts2ZQ7arYtV5Kn";
const OTHER_KEY: &str = "RWQalKgbDYp9fCHt7c5ZcZm4NMOLhRG6raaFvYcBIkcaPKCTtRUtD814";
const PAYLOAD: &[u8] = include_bytes!("../../tests/fixtures/minisign/payload.bin");
const SIGNATURE: &str = include_str!("../../tests/fixtures/minisign/payload.bin.minisig");
const LIST: &str = "/repos/o/r/releases?per_page=30";
const FEED: &str = "/o/r/releases/download/v0.3.0/update-linux-x64.json";
const ARTIFACT: &str = "/o/r/releases/download/v0.3.0/Ensemblr-0.3.0-x86_64.AppImage";

/// Tells whether an error is the one a case expects.
type Check = fn(&UpdateError) -> bool;

/// A running server, a folder, and an updater at `current` pointed at them.
struct Rig {
    stub: Stub,
    folder: tempfile::TempDir,
    updater: Updater,
}

/// The Linux x64 target.
fn linux() -> Target {
    Target::new(Platform::Linux, Arch::X64).expect("shipped")
}

/// A release list with one release, `tag`, with the assets in `assets`.
fn list(tag: &str, assets: &[&str]) -> String {
    let assets: Vec<_> = assets
        .iter()
        .map(|name| format!(r#"{{"name":"{name}"}}"#))
        .collect();
    format!(
        r#"[{{"tag_name":"{tag}","draft":false,"prerelease":false,"assets":[{}]}}]"#,
        assets.join(",")
    )
}

impl Rig {
    /// A rig whose install path is a file called `Ensemblr.AppImage` saying
    /// `old`, running `current`, with the stub serving v0.3.0 whole: list,
    /// feed document, artifact and its signature.
    fn new(current: &str) -> Self {
        let stub = Stub::start();
        let folder = tempfile::tempdir().expect("scratch folder");
        let install = folder.path().join("Ensemblr.AppImage");
        fs::write(&install, "old").expect("install path");
        let source = Source::custom(&stub.base, &stub.base, "o/r");
        let document =
            FeedDocument::for_release(&source, App::Ensemblr, "0.3.0", linux(), "notes", None)
                .expect("document");
        stub.route(
            LIST,
            Reply::ok(list("v0.3.0", &["update-linux-x64.json"])).with_etag("\"list-1\""),
        );
        stub.route(FEED, Reply::ok(document.to_json()));
        stub.route(ARTIFACT, Reply::ok(PAYLOAD));
        stub.route(&format!("{ARTIFACT}.minisig"), Reply::ok(SIGNATURE));
        let mut config = Config::new(
            App::Ensemblr,
            current,
            linux(),
            &install,
            &folder.path().join("staging"),
        );
        config.source = source;
        config.public_key = GOOD_KEY.to_owned();
        let updater = Updater::new(config).expect("updater");
        Self {
            stub,
            folder,
            updater,
        }
    }

    /// The feed document `version`'s release would carry, on the stub.
    fn feed_for(&self, version: &str) -> FeedDocument {
        let source = Source::custom(&self.stub.base, &self.stub.base, "o/r");
        FeedDocument::for_release(&source, App::Ensemblr, version, linux(), "n", None)
            .expect("document")
    }

    /// The update `check` finds.
    fn available(&self) -> Available {
        match self.updater.check(None).expect("checked") {
            CheckOutcome::Available(available) => available,
            other => panic!("expected an update, got {other:?}"),
        }
    }

    /// Where the install path is.
    fn install_path(&self) -> PathBuf {
        self.folder.path().join("Ensemblr.AppImage")
    }

    /// What is staged, as a list of what the staging folder holds.
    fn staging_entries(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(self.folder.path().join("staging"))
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }
}

/// Reads the file at `path`.
fn text(path: &Path) -> String {
    fs::read_to_string(path).expect("readable")
}

#[test]
fn a_newer_release_is_found_and_its_etag_is_sent_next_time() {
    let rig = Rig::new("0.2.6");
    let available = rig.available();
    assert_eq!(available.version.to_string(), "0.3.0");
    assert_eq!(available.etag.as_deref(), Some("\"list-1\""));
    let again = rig
        .updater
        .check(available.etag.as_deref())
        .expect("checked");
    assert_eq!(again, CheckOutcome::NotModified);
    let sent: Vec<_> = rig
        .stub
        .seen()
        .into_iter()
        .filter(|s| s.path == LIST)
        .collect();
    assert_eq!(sent[1].if_none_match.as_deref(), Some("\"list-1\""));
}

#[test]
fn the_same_version_and_a_downgrade_are_no_update() {
    for current in ["0.3.0", "0.4.0"] {
        let rig = Rig::new(current);
        assert!(
            matches!(rig.updater.check(None), Ok(CheckOutcome::UpToDate { .. })),
            "{current}"
        );
        assert!(
            rig.stub.seen().iter().all(|s| s.path != FEED),
            "no feed document is read for {current}"
        );
    }
}

#[test]
fn a_release_without_its_feed_document_is_a_typed_error() {
    let rig = Rig::new("0.2.6");
    rig.stub
        .route(LIST, Reply::ok(list("v0.3.0", &["something-else.zip"])));
    assert!(matches!(
        rig.updater.check(None),
        Err(UpdateError::Feed(FeedError::Missing { .. }))
    ));
}

#[test]
fn a_feed_document_that_cannot_be_used_is_a_typed_error() {
    let rig = Rig::new("0.2.6");
    let cases: [(Reply, Check); 3] = [
        (Reply::status(404), |error| {
            matches!(error, UpdateError::Feed(FeedError::Missing { .. }))
        }),
        (Reply::ok("<html>not json</html>"), |error| {
            matches!(error, UpdateError::Feed(FeedError::Malformed(_)))
        }),
        (Reply::ok(rig.feed_for("0.9.0").to_json()), |error| {
            matches!(error, UpdateError::Feed(FeedError::NameMismatch { .. }))
        }),
    ];
    for (reply, expected) in cases {
        rig.stub.route(FEED, reply);
        let error = rig.updater.check(None).expect_err("refused");
        assert!(expected(&error), "{error:?}");
    }
}

#[test]
fn a_server_error_is_a_fetch_error() {
    let rig = Rig::new("0.2.6");
    rig.stub.route(LIST, Reply::status(503));
    assert!(matches!(
        rig.updater.check(None),
        Err(UpdateError::Fetch(FetchError::Status { status: 503, .. }))
    ));
}

#[test]
fn a_signed_download_is_staged_executable_and_remembered() {
    let rig = Rig::new("0.2.6");
    let mut reports = Vec::new();
    let staged = rig
        .updater
        .download(&rig.available(), &mut |progress| reports.push(progress))
        .expect("staged");
    assert_eq!(staged.version, "0.3.0");
    assert_eq!(fs::read(&staged.path).expect("artifact"), PAYLOAD);
    assert_eq!(
        fs::metadata(&staged.path)
            .expect("meta")
            .permissions()
            .mode()
            & 0o111,
        0o111
    );
    assert!(
        reports
            .last()
            .is_some_and(|last| last.received == PAYLOAD.len() as u64)
    );
    assert_eq!(rig.updater.staged().expect("read"), Some(staged));
    assert!(!rig.staging_entries().contains(&"download".to_owned()));
}

#[test]
fn a_bad_signature_stages_nothing() {
    let rig = Rig::new("0.2.6");
    rig.stub.route(ARTIFACT, Reply::ok("tampered bytes"));
    let result = rig.updater.download(&rig.available(), &mut |_| {});
    assert!(matches!(
        result,
        Err(UpdateError::Verify(VerifyError::Mismatch(_)))
    ));
    assert_eq!(rig.updater.staged().expect("read"), None);
    assert_eq!(rig.staging_entries(), Vec::<String>::new());
}

#[test]
fn a_missing_signature_stops_before_the_artifact_is_fetched() {
    let rig = Rig::new("0.2.6");
    rig.stub
        .route(&format!("{ARTIFACT}.minisig"), Reply::status(404));
    let result = rig.updater.download(&rig.available(), &mut |_| {});
    assert!(matches!(
        result,
        Err(UpdateError::Verify(VerifyError::SignatureMissing { .. }))
    ));
    assert!(rig.stub.seen().iter().all(|s| s.path != ARTIFACT));
}

#[test]
fn a_malformed_signature_is_refused() {
    let rig = Rig::new("0.2.6");
    rig.stub.route(
        &format!("{ARTIFACT}.minisig"),
        Reply::ok("<html>oops</html>"),
    );
    assert!(matches!(
        rig.updater.download(&rig.available(), &mut |_| {}),
        Err(UpdateError::Verify(VerifyError::SignatureMalformed(_)))
    ));
}

#[test]
fn a_signature_that_the_built_in_key_did_not_make_is_refused() {
    let mut rig = Rig::new("0.2.6");
    let mut config = Config::new(
        App::Ensemblr,
        "0.2.6",
        linux(),
        &rig.install_path(),
        &rig.folder.path().join("staging"),
    );
    config.source = Source::custom(&rig.stub.base, &rig.stub.base, "o/r");
    config.public_key = OTHER_KEY.to_owned();
    rig.updater = Updater::new(config).expect("updater");
    assert!(matches!(
        rig.updater.download(&rig.available(), &mut |_| {}),
        Err(UpdateError::Verify(VerifyError::Mismatch(_)))
    ));
}

#[test]
fn a_downgrade_is_refused_at_download_even_when_handed_over_by_hand() {
    let rig = Rig::new("0.4.0");
    let available = Available {
        version: semver::Version::new(0, 3, 0),
        feed: rig.feed_for("0.3.0"),
        etag: None,
    };
    let result = rig.updater.download(&available, &mut |_| {});
    assert!(
        matches!(result, Err(UpdateError::NotNewer { .. })),
        "{result:?}"
    );
}

#[test]
fn a_feed_pointing_at_another_host_is_refused_at_download() {
    let rig = Rig::new("0.2.6");
    let mut available = rig.available();
    available.feed.url =
        "https://evil.test/o/r/releases/download/v0.3.0/Ensemblr-0.3.0-x86_64.AppImage".to_owned();
    assert!(matches!(
        rig.updater.download(&available, &mut |_| {}),
        Err(UpdateError::Feed(FeedError::WrongAsset { .. }))
    ));
}

#[test]
fn install_swaps_in_the_new_copy_and_keeps_the_old_one_until_the_marker_clears() {
    let rig = Rig::new("0.2.6");
    let staged = rig
        .updater
        .download(&rig.available(), &mut |_| {})
        .expect("staged");
    let installed = rig
        .updater
        .install(&staged, vec!["true".to_owned()])
        .expect("installed");
    assert_eq!(fs::read(rig.install_path()).expect("new copy"), PAYLOAD);
    assert_eq!(text(&installed.backup), "old");
    assert!(marker::is_armed(&rig.updater.marker_path()));
    assert_eq!(rig.updater.staged().expect("read"), None);

    let mut watchdog = installed.watchdog.clone();
    watchdog.deadline = std::time::Duration::from_secs(10);
    let marker_path = rig.updater.marker_path();
    let clear = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        marker::confirm(&marker_path).expect("cleared");
    });
    assert_eq!(
        watchdog::watch(&watchdog).expect("watched"),
        Outcome::Confirmed
    );
    clear.join().expect("thread");
    assert_eq!(fs::read(rig.install_path()).expect("new copy"), PAYLOAD);
    assert!(!installed.backup.exists());
}

#[test]
fn a_new_daemon_that_never_answers_is_rolled_back_to_the_old_copy() {
    let rig = Rig::new("0.2.6");
    let staged = rig
        .updater
        .download(&rig.available(), &mut |_| {})
        .expect("staged");
    let installed = rig.updater.install(&staged, Vec::new()).expect("installed");
    let mut watchdog = installed.watchdog;
    watchdog.deadline = std::time::Duration::from_millis(300);
    assert_eq!(
        watchdog::watch(&watchdog).expect("watched"),
        Outcome::RolledBack { restarted: false }
    );
    assert_eq!(text(&rig.install_path()), "old");
    assert!(!marker::is_armed(&rig.updater.marker_path()));
}

#[test]
fn a_staged_copy_that_went_missing_is_not_installed() {
    let rig = Rig::new("0.2.6");
    let staged = rig
        .updater
        .download(&rig.available(), &mut |_| {})
        .expect("staged");
    fs::remove_file(&staged.path).expect("staged copy lost");
    assert!(matches!(
        rig.updater.install(&staged, Vec::new()),
        Err(UpdateError::NothingStaged)
    ));
    assert_eq!(text(&rig.install_path()), "old");
    assert!(!marker::is_armed(&rig.updater.marker_path()));
}

#[test]
fn an_unwritable_copy_is_blocked_before_anything_is_swapped() {
    let rig = Rig::new("0.2.6");
    let staged = rig
        .updater
        .download(&rig.available(), &mut |_| {})
        .expect("staged");
    let blocked_folder = rig.folder.path();
    fs::set_permissions(blocked_folder, fs::Permissions::from_mode(0o555)).expect("chmod");
    let result = rig.updater.install(&staged, Vec::new());
    fs::set_permissions(blocked_folder, fs::Permissions::from_mode(0o755)).expect("chmod");
    if rustix::process::geteuid().is_root() {
        return;
    }
    assert!(
        matches!(result, Err(UpdateError::Blocked(Blocked::NotWritable(_)))),
        "{result:?}"
    );
    assert_eq!(text(&rig.install_path()), "old");
}

#[test]
fn a_staged_update_that_is_no_longer_newer_is_dropped() {
    let rig = Rig::new("0.2.6");
    rig.updater
        .download(&rig.available(), &mut |_| {})
        .expect("staged");
    let mut config = Config::new(
        App::Ensemblr,
        "0.3.0",
        linux(),
        &rig.install_path(),
        &rig.folder.path().join("staging"),
    );
    config.source = Source::custom(&rig.stub.base, &rig.stub.base, "o/r");
    let updated = Updater::new(config).expect("updater");
    assert_eq!(updated.staged().expect("read"), None);
    assert_eq!(rig.staging_entries(), Vec::<String>::new());
}

#[test]
fn the_running_version_must_be_strict() {
    let config = Config::new(
        App::Ensemblr,
        "v0.2.6",
        linux(),
        Path::new("/tmp/x"),
        Path::new("/tmp/y"),
    );
    assert!(matches!(Updater::new(config), Err(UpdateError::Version(_))));
}

#[cfg(target_os = "macos")]
mod darwin;
