//! The updater against a local server that plays GitHub, on the Linux target
//! (which runs on any host) and, on macOS, the Darwin one.

use std::fs;
use std::ops::ControlFlow;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// One virtual second, which a watchdog's wait passes in these tests.
const TICK: Duration = Duration::from_secs(1);

use super::*;
use crate::config::{Available, Step};
use crate::feed::FeedError;
use crate::fetch::FetchError;
use crate::install::Installed;
use crate::source::Source;
use crate::target::{App, Arch, Platform, Target};
use crate::test_support::{Reply, Stub, VirtualClock};
use crate::verify::VerifyError;
use crate::watchdog;

#[cfg(target_os = "macos")]
mod darwin;

const GOOD_KEY: &str = include_str!("../../tests/fixtures/minisign/good.pub");
const OTHER_KEY: &str = include_str!("../../tests/fixtures/minisign/other.pub");
const PAYLOAD: &[u8] = include_bytes!("../../tests/fixtures/minisign/payload.bin");
const SIGNATURE: &str = include_str!("../../tests/fixtures/minisign/ensemblr-0.3.0.minisig");
const OLD_VERSIONS_SIGNATURE: &str =
    include_str!("../../tests/fixtures/minisign/ensemblr-0.2.6.minisig");
const OTHER_APPS_SIGNATURE: &str =
    include_str!("../../tests/fixtures/minisign/concierge-0.3.0.minisig");
const LIST: &str = "/repos/o/r/releases?per_page=30";
const FEED: &str = "/o/r/releases/download/v0.3.0/update-linux-x64.json";
const ARTIFACT: &str = "/o/r/releases/download/v0.3.0/Ensemblr-0.3.0-x86_64.AppImage";
const SIGNATURE_PATH: &str = "/o/r/releases/download/v0.3.0/Ensemblr-0.3.0-x86_64.AppImage.minisig";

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

/// The public key on the last line of a `.pub` fixture.
fn key_of(pub_file: &str) -> &str {
    pub_file.lines().last().unwrap_or_default()
}

/// A callback that never cancels.
fn keep_going(_: Step) -> ControlFlow<()> {
    ControlFlow::Continue(())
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

/// Reads the file at `path`.
fn text(path: &Path) -> String {
    fs::read_to_string(path).expect("readable")
}

/// An updater running `current` in `folder`, reading releases from `stub` and
/// trusting the fixtures' key.
fn build(stub: &Stub, folder: &Path, current: &str) -> Updater {
    let config = Config::new(
        App::Ensemblr,
        current,
        linux(),
        &folder.join("Ensemblr.AppImage"),
        &folder.join("staging"),
    )
    .with_source(Source::custom(&stub.base, &stub.base, "o/r"))
    .with_public_key(key_of(GOOD_KEY));
    Updater::new(config).expect("updater")
}

impl Rig {
    /// A rig whose install path is a file called `Ensemblr.AppImage` saying
    /// `old`, running `current`, with the stub serving v0.3.0 whole: list,
    /// feed document, artifact and its signature.
    fn new(current: &str) -> Self {
        let stub = Stub::start();
        let folder = tempfile::tempdir().expect("scratch folder");
        fs::write(folder.path().join("Ensemblr.AppImage"), "old").expect("install path");
        stub.route(
            LIST,
            Reply::ok(list("v0.3.0", &["update-linux-x64.json"])).with_etag("\"list-1\""),
        );
        stub.route(ARTIFACT, Reply::ok(PAYLOAD));
        stub.route(SIGNATURE_PATH, Reply::ok(SIGNATURE));
        let updater = build(&stub, folder.path(), current);
        let rig = Self {
            stub,
            folder,
            updater,
        };
        let document = rig.feed_for("0.3.0");
        rig.stub.route(FEED, Reply::ok(document.to_json()));
        rig
    }

    /// An updater running `current` against this rig's server, trusting the
    /// fixtures' key.
    fn updater_at(&self, current: &str) -> Updater {
        build(&self.stub, self.folder.path(), current)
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

    /// Downloads the available update.
    fn staged(&self) -> Staged {
        self.updater
            .download(&self.available(), &mut keep_going)
            .expect("staged")
    }

    /// Where the install path is.
    fn install_path(&self) -> PathBuf {
        self.folder.path().join("Ensemblr.AppImage")
    }

    /// The staging folder's entries.
    fn staging_entries(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(self.folder.path().join("staging"))
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .filter(|name| !matches!(name.as_str(), "update.lock" | "download.lock"))
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    /// Installs the staged update: begin, commit.
    fn installed(&self, staged: &Staged) -> Installed {
        let pending = self
            .updater
            .begin_install(staged, Vec::new())
            .expect("begun");
        let _watchdog = acknowledge(&pending);
        pending.commit().expect("committed")
    }
}

/// Simulates a watchdog acknowledging `pending` in tests that do not run one.
fn acknowledge(pending: &PendingInstall) -> fs::File {
    let args = pending.watchdog_args();
    let layout = Layout::new(&args.staging, &args.install_path).expect("layout");
    let liveness = watchdog::lock_liveness(&layout).expect("watchdog lock");
    fs::write(layout.watchdog_ack(), &args.id).expect("acknowledged");
    liveness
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
fn a_rate_limited_answer_carries_the_reset_time() {
    let rig = Rig::new("0.2.6");
    for status in [403, 429] {
        rig.stub.route(
            LIST,
            Reply::status(status)
                .with_header("x-ratelimit-remaining", "0")
                .with_header("x-ratelimit-reset", "1800000000"),
        );
        assert!(
            matches!(
                rig.updater.check(None),
                Err(UpdateError::Fetch(FetchError::RateLimited {
                    reset: Some(1_800_000_000)
                }))
            ),
            "{status}"
        );
    }
}

#[test]
fn a_403_that_is_not_a_rate_limit_stays_a_status_error() {
    let rig = Rig::new("0.2.6");
    rig.stub.route(
        LIST,
        Reply::status(403).with_header("x-ratelimit-remaining", "12"),
    );
    assert!(matches!(
        rig.updater.check(None),
        Err(UpdateError::Fetch(FetchError::Status { status: 403, .. }))
    ));
}

#[test]
fn a_signed_download_is_staged_executable_with_its_signature_beside_it() {
    let rig = Rig::new("0.2.6");
    let mut steps = Vec::new();
    let staged = rig
        .updater
        .download(&rig.available(), &mut |step| {
            steps.push(step);
            ControlFlow::Continue(())
        })
        .expect("staged");
    assert_eq!(staged.version, "0.3.0");
    assert_eq!(fs::read(&staged.path).expect("artifact"), PAYLOAD);
    let mode = fs::metadata(&staged.path)
        .expect("meta")
        .permissions()
        .mode();
    assert_eq!(mode & 0o111, 0o111);
    assert_eq!(
        text(&staged.path.with_added_extension("minisig")),
        SIGNATURE
    );
    assert!(matches!(steps.last(), Some(Step::Unpacking)));
    assert!(
        steps
            .iter()
            .any(|s| matches!(s, Step::Downloading(p) if p.received == PAYLOAD.len() as u64))
    );
    assert_eq!(rig.updater.staged().expect("read"), Some(staged));
    assert!(!rig.staging_entries().contains(&"download".to_owned()));
}

#[test]
fn a_bad_signature_stages_nothing() {
    let rig = Rig::new("0.2.6");
    rig.stub.route(ARTIFACT, Reply::ok("tampered bytes"));
    let result = rig.updater.download(&rig.available(), &mut keep_going);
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
    rig.stub.route(SIGNATURE_PATH, Reply::status(404));
    let result = rig.updater.download(&rig.available(), &mut keep_going);
    assert!(matches!(
        result,
        Err(UpdateError::Verify(VerifyError::SignatureMissing { .. }))
    ));
    assert!(rig.stub.seen().iter().all(|s| s.path != ARTIFACT));
}

#[test]
fn a_malformed_signature_is_refused() {
    let rig = Rig::new("0.2.6");
    rig.stub
        .route(SIGNATURE_PATH, Reply::ok("<html>oops</html>"));
    assert!(matches!(
        rig.updater.download(&rig.available(), &mut keep_going),
        Err(UpdateError::Verify(VerifyError::SignatureMalformed(_)))
    ));
}

#[test]
fn a_signature_that_the_built_in_key_did_not_make_is_refused() {
    let mut rig = Rig::new("0.2.6");
    let config = Config::new(
        App::Ensemblr,
        "0.2.6",
        linux(),
        &rig.install_path(),
        &rig.folder.path().join("staging"),
    )
    .with_source(Source::custom(&rig.stub.base, &rig.stub.base, "o/r"))
    .with_public_key(key_of(OTHER_KEY));
    rig.updater = Updater::new(config).expect("updater");
    assert!(matches!(
        rig.updater.download(&rig.available(), &mut keep_going),
        Err(UpdateError::Verify(VerifyError::Mismatch(_)))
    ));
}

#[test]
fn an_older_versions_signed_artifact_published_under_the_new_name_is_refused() {
    let rig = Rig::new("0.2.6");
    rig.stub
        .route(SIGNATURE_PATH, Reply::ok(OLD_VERSIONS_SIGNATURE));
    let result = rig.updater.download(&rig.available(), &mut keep_going);
    assert!(
        matches!(
            result,
            Err(UpdateError::Verify(VerifyError::WrongFile { .. }))
        ),
        "{result:?}"
    );
    assert_eq!(rig.staging_entries(), Vec::<String>::new());
}

#[test]
fn the_other_apps_signed_artifact_published_as_this_apps_is_refused() {
    let rig = Rig::new("0.2.6");
    rig.stub
        .route(SIGNATURE_PATH, Reply::ok(OTHER_APPS_SIGNATURE));
    let result = rig.updater.download(&rig.available(), &mut keep_going);
    assert!(
        matches!(
            result,
            Err(UpdateError::Verify(VerifyError::WrongFile { .. }))
        ),
        "{result:?}"
    );
}

#[test]
fn a_downgrade_is_refused_at_download_even_when_handed_over_by_hand() {
    let rig = Rig::new("0.4.0");
    let available = Available {
        version: semver::Version::new(0, 3, 0),
        feed: rig.feed_for("0.3.0"),
        etag: None,
    };
    let result = rig.updater.download(&available, &mut keep_going);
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
        rig.updater.download(&available, &mut keep_going),
        Err(UpdateError::Feed(FeedError::WrongAsset { .. }))
    ));
}

#[test]
fn a_callback_that_breaks_cancels_the_download_and_leaves_nothing() {
    let rig = Rig::new("0.2.6");
    rig.stub.route(ARTIFACT, Reply::ok(vec![0u8; 700 * 1024]));
    let result = rig
        .updater
        .download(&rig.available(), &mut |step| match step {
            Step::Downloading(_) => ControlFlow::Break(()),
            _ => ControlFlow::Continue(()),
        });
    assert!(matches!(result, Err(UpdateError::Cancelled)), "{result:?}");
    assert_eq!(rig.staging_entries(), Vec::<String>::new());
}

#[test]
fn a_callback_that_breaks_before_unpacking_cancels_and_leaves_nothing() {
    let rig = Rig::new("0.2.6");
    let result = rig
        .updater
        .download(&rig.available(), &mut |step| match step {
            Step::Unpacking => ControlFlow::Break(()),
            _ => ControlFlow::Continue(()),
        });
    assert!(matches!(result, Err(UpdateError::Cancelled)), "{result:?}");
    assert_eq!(rig.staging_entries(), Vec::<String>::new());
}

#[test]
fn a_staged_update_whose_record_points_elsewhere_is_not_installed() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let outside = rig.folder.path().join("outside.AppImage");
    fs::copy(&staged.path, &outside).expect("copy");
    let forged = Staged {
        version: staged.version.clone(),
        path: outside,
    };
    assert!(matches!(
        rig.updater.begin_install(&forged, Vec::new()),
        Err(UpdateError::NothingStaged)
    ));
    let escaping = Staged {
        version: staged.version,
        path: rig
            .folder
            .path()
            .join("staging/ready/../../outside.AppImage"),
    };
    assert!(matches!(
        rig.updater.begin_install(&escaping, Vec::new()),
        Err(UpdateError::NothingStaged)
    ));
    assert_eq!(text(&rig.install_path()), "old");
}

#[test]
fn a_staged_update_swapped_for_a_symlink_is_not_installed() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let elsewhere = rig.folder.path().join("elsewhere.AppImage");
    fs::write(&elsewhere, "not the update").expect("elsewhere");
    fs::remove_file(&staged.path).expect("removed");
    symlink(&elsewhere, &staged.path).expect("symlink");
    assert!(matches!(
        rig.updater.begin_install(&staged, Vec::new()),
        Err(UpdateError::NothingStaged)
    ));
    assert_eq!(rig.updater.staged().expect("read"), None);
}

#[test]
fn a_staged_appimage_altered_after_download_fails_the_check_at_install() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    fs::write(&staged.path, "tampered after the download").expect("tampered");
    fs::set_permissions(&staged.path, fs::Permissions::from_mode(0o755)).expect("chmod");
    let result = rig.updater.begin_install(&staged, Vec::new());
    assert!(
        matches!(result, Err(UpdateError::Verify(VerifyError::Mismatch(_)))),
        "{result:?}"
    );
    assert_eq!(text(&rig.install_path()), "old");
    assert_eq!(
        marker::read(&rig.updater.layout.marker()).expect("read"),
        None
    );
}

#[test]
fn a_staged_appimage_with_another_releases_signature_beside_it_fails_the_check_at_install() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    fs::write(
        staged.path.with_added_extension("minisig"),
        OLD_VERSIONS_SIGNATURE,
    )
    .expect("swapped");
    let result = rig.updater.begin_install(&staged, Vec::new());
    assert!(
        matches!(
            result,
            Err(UpdateError::Verify(VerifyError::WrongFile { .. }))
        ),
        "{result:?}"
    );
}

#[test]
fn a_staged_appimage_whose_signature_was_deleted_fails_the_check_at_install() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    fs::remove_file(staged.path.with_added_extension("minisig")).expect("removed");
    assert!(matches!(
        rig.updater.begin_install(&staged, Vec::new()),
        Err(UpdateError::Io(_))
    ));
}

#[test]
fn begin_install_arms_the_marker_and_swaps_nothing_until_commit() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let pending = rig
        .updater
        .begin_install(&staged, vec!["true".into()])
        .expect("begun");
    assert_eq!(text(&rig.install_path()), "old");
    let marker = marker::read(&rig.updater.layout.marker())
        .expect("read")
        .expect("armed");
    assert_eq!(marker.id, pending.watchdog_args().id);
    assert_eq!(marker.version, "0.3.0");
    assert!(matches!(
        rig.updater.begin_install(&staged, Vec::new()),
        Err(UpdateError::InstallPending)
    ));
    let _watchdog = acknowledge(&pending);
    let installed = pending.commit().expect("committed");
    assert_eq!(fs::read(rig.install_path()).expect("new copy"), PAYLOAD);
    assert_eq!(text(&installed.backup()), "old");
    assert_eq!(rig.updater.staged().expect("read"), None);
}

#[test]
fn the_new_daemon_confirms_and_the_watchdog_deletes_the_backup() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let pending = rig
        .updater
        .begin_install(&staged, Vec::new())
        .expect("begun");
    let watching = pending.watchdog_args().clone();
    let pending = std::cell::Cell::new(Some(pending));
    let new_daemon = rig.updater_at("0.3.0");
    let clock = VirtualClock::new(TICK, |wait| {
        if wait == 1 {
            pending
                .take()
                .expect("armed")
                .commit()
                .expect("acknowledged and committed");
        }
        if wait == 2 {
            assert!(new_daemon.confirm_started().expect("confirmed"));
        }
    });
    assert_eq!(
        watchdog::watch_with(&watching, &clock).expect("watched"),
        Outcome::Confirmed
    );
    assert_eq!(fs::read(rig.install_path()).expect("new copy"), PAYLOAD);
    assert!(!rig.updater.layout.backup().exists());
}

#[test]
fn only_the_installed_version_confirms() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let _installed = rig.installed(&staged);
    assert!(!rig.updater.confirm_started().expect("old daemon"));
    assert!(
        marker::read(&rig.updater.layout.marker())
            .expect("read")
            .is_some()
    );
    assert!(
        rig.updater_at("0.3.0")
            .confirm_started()
            .expect("new daemon")
    );
}

#[test]
fn a_new_daemon_that_never_answers_is_rolled_back_and_that_version_is_not_offered_again() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let pending = rig
        .updater
        .begin_install(&staged, Vec::new())
        .expect("begun");
    let watching = pending.watchdog_args().clone();
    let _watchdog = acknowledge(&pending);
    let _installed = pending.commit().expect("committed");
    assert_eq!(
        watchdog::watch_with(&watching, &VirtualClock::idle(TICK)).expect("watched"),
        Outcome::RolledBack { restarted: false }
    );
    assert_eq!(text(&rig.install_path()), "old");
    assert!(
        marker::read(&rig.updater.layout.marker())
            .expect("read")
            .is_none()
    );

    let outcome = rig.updater.check(None).expect("checked");
    assert!(
        matches!(&outcome, CheckOutcome::RolledBack { version, .. } if version.to_string() == "0.3.0"),
        "{outcome:?}"
    );
    let offered = Available {
        version: semver::Version::new(0, 3, 0),
        feed: rig.feed_for("0.3.0"),
        etag: None,
    };
    assert!(matches!(
        rig.updater.download(&offered, &mut keep_going),
        Err(UpdateError::RolledBack { .. })
    ));
}

#[test]
fn a_failed_release_stays_blocked_after_a_newer_one_also_rolls_back() {
    let rig = Rig::new("0.2.5");
    let older = "0.2.6";
    let path = "/o/r/releases/download/v0.2.6";
    let artifact = format!("{path}/Ensemblr-0.2.6-x86_64.AppImage");
    let older_feed = format!("{path}/update-linux-x64.json");
    let older_list = list("v0.2.6", &["update-linux-x64.json"]);
    rig.stub
        .route(&older_feed, Reply::ok(rig.feed_for(older).to_json()));
    rig.stub.route(&artifact, Reply::ok(PAYLOAD));
    rig.stub.route(
        &format!("{artifact}.minisig"),
        Reply::ok(OLD_VERSIONS_SIGNATURE),
    );
    rig.stub.route(LIST, Reply::ok(older_list.clone()));
    rig.installed(&rig.staged())
        .roll_back()
        .expect("older rollback");
    rig.stub
        .route(LIST, Reply::ok(list("v0.3.0", &["update-linux-x64.json"])));
    rig.installed(&rig.staged())
        .roll_back()
        .expect("newer rollback");

    rig.stub.route(LIST, Reply::ok(older_list));
    assert!(matches!(
        rig.updater.check(None).expect("checked"),
        CheckOutcome::RolledBack { version, .. } if version == semver::Version::new(0, 2, 6)
    ));
}

#[test]
fn a_caller_that_cannot_wait_rolls_back_at_once() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let installed = rig.installed(&staged);
    assert_eq!(
        installed.roll_back().expect("rolled back"),
        Outcome::RolledBack { restarted: false }
    );
    assert_eq!(text(&rig.install_path()), "old");
    assert_eq!(installed.roll_back().expect("again"), Outcome::Superseded);
}

#[test]
fn a_commit_after_the_watchdog_gave_up_swaps_nothing() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let pending = rig
        .updater
        .begin_install(&staged, Vec::new())
        .expect("begun");
    let outcome = watchdog::watch_with(pending.watchdog_args(), &VirtualClock::idle(TICK));
    assert_eq!(outcome.expect("watched"), Outcome::Aborted);
    assert!(matches!(
        pending.commit(),
        Err(UpdateError::InstallSuperseded)
    ));
    assert_eq!(text(&rig.install_path()), "old");
}

#[test]
fn an_aborted_install_clears_its_marker_and_swaps_nothing() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let pending = rig
        .updater
        .begin_install(&staged, Vec::new())
        .expect("begun");
    let args = pending.watchdog_args().clone();
    pending.abort().expect("aborted");
    assert_eq!(
        watchdog::watch_with(&args, &VirtualClock::idle(TICK)).expect("watched"),
        Outcome::Aborted
    );
    assert!(
        marker::read(&rig.updater.layout.marker())
            .expect("read")
            .is_none()
    );
    assert_eq!(text(&rig.install_path()), "old");
    rig.updater
        .begin_install(&staged, Vec::new())
        .expect("a new install may begin");
}

#[test]
fn start_up_recovery_settles_a_stale_install_by_what_is_on_disk() {
    let rig = Rig::new("0.2.6");
    assert_eq!(
        rig.updater.recover_at(0).expect("recovered"),
        Recovery::Idle
    );
    let staged = rig.staged();
    let _installed = rig.installed(&staged);
    let armed_at = marker::read(&rig.updater.layout.marker())
        .expect("read")
        .expect("armed")
        .armed_at;
    assert_eq!(
        rig.updater.recover_at(armed_at + 10).expect("recovered"),
        Recovery::InFlight
    );
    assert_eq!(
        rig.updater.recover_at(armed_at + 1000).expect("recovered"),
        Recovery::Settled(Outcome::RolledBack { restarted: false })
    );
    assert_eq!(text(&rig.install_path()), "old");
}

#[test]
fn start_up_recovery_confirms_the_stale_install_of_the_running_candidate() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let _installed = rig.installed(&staged);
    let armed_at = marker::read(&rig.updater.layout.marker())
        .expect("read")
        .expect("armed")
        .armed_at;
    let new_daemon = rig.updater_at("0.3.0");
    assert_eq!(
        new_daemon.recover_at(armed_at + 1000).expect("recovered"),
        Recovery::Settled(Outcome::Confirmed)
    );
    assert_eq!(fs::read(rig.install_path()).expect("new copy"), PAYLOAD);
    assert!(!rig.updater.layout.backup().exists());
}

#[test]
fn an_unacknowledged_install_times_out_without_swapping() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let pending = rig
        .updater
        .begin_install(&staged, Vec::new())
        .expect("armed");
    fs::write(rig.updater.layout.watchdog_ack(), "another-transaction").expect("stale ack");
    let result = pending.commit_with(&VirtualClock::idle(TICK), TICK);
    assert!(matches!(result, Err(UpdateError::WatchdogNotReady)));
    assert_eq!(text(&rig.install_path()), "old");
    assert!(!rig.updater.layout.marker().exists());
}

#[test]
fn a_watchdog_that_exits_after_acknowledging_cannot_authorize_a_swap() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let pending = rig
        .updater
        .begin_install(&staged, Vec::new())
        .expect("armed");
    drop(acknowledge(&pending));
    let result = pending.commit_with(&VirtualClock::idle(TICK), TICK);
    assert!(matches!(result, Err(UpdateError::WatchdogNotReady)));
    assert_eq!(text(&rig.install_path()), "old");
    assert!(!rig.updater.layout.marker().exists());
}

#[test]
fn a_candidate_replaced_after_verification_is_not_installed() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let pending = rig
        .updater
        .begin_install(&staged, Vec::new())
        .expect("armed");
    fs::rename(&staged.path, staged.path.with_extension("other")).expect("move verified file");
    fs::write(&staged.path, PAYLOAD).expect("replacement with same size");
    let _watchdog = acknowledge(&pending);
    assert!(matches!(pending.commit(), Err(UpdateError::NothingStaged)));
    assert_eq!(text(&rig.install_path()), "old");
}

#[test]
fn cleanup_and_a_new_download_cannot_remove_an_interrupted_installs_old_copy() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let _pending = rig
        .updater
        .begin_install(&staged, Vec::new())
        .expect("armed");
    swap::exchange(&rig.install_path(), &staged.path).expect("interrupted after exchange");
    rig.updater.discard_staged().expect("cleanup");
    let offered = rig.available();
    assert!(matches!(
        rig.updater.download(&offered, &mut keep_going),
        Err(UpdateError::InstallPending)
    ));
    assert_eq!(text(&staged.path), "old");
    let marker = marker::read(&rig.updater.layout.marker())
        .expect("read")
        .expect("armed");
    assert_eq!(
        rig.updater
            .recover_at(marker.armed_at + 1000)
            .expect("recovered"),
        Recovery::Settled(Outcome::RolledBack { restarted: false })
    );
    assert_eq!(text(&rig.install_path()), "old");
}

#[test]
fn cleanup_keeps_the_backup_of_a_committed_install() {
    let rig = Rig::new("0.2.6");
    let installed = rig.installed(&rig.staged());
    rig.updater.discard_staged().expect("cleanup");
    assert_eq!(text(&installed.backup()), "old");
}

#[test]
fn quit_records_a_request_for_the_next_daemon_without_swapping() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    rig.updater.defer_install(&staged).expect("deferred");
    assert_eq!(text(&rig.install_path()), "old");
    assert!(!rig.updater.layout.marker().exists());
    let next = rig.updater_at("0.2.6");
    assert_eq!(
        next.deferred_install().expect("read request"),
        Some(staged.clone())
    );
    let _installed = rig.installed(&staged);
    assert_eq!(next.deferred_install().expect("request settled"), None);
}

#[test]
fn a_matching_live_watchdog_keeps_an_old_marker_in_flight() {
    let rig = Rig::new("0.2.6");
    let pending = rig
        .updater
        .begin_install(&rig.staged(), Vec::new())
        .expect("armed");
    let liveness = acknowledge(&pending);
    let _installed = pending.commit().expect("committed");
    let marker = marker::read(&rig.updater.layout.marker())
        .expect("read")
        .expect("armed");
    assert!(marker.armed_at > 0);
    let started = rig.updater_at("0.3.0");
    assert_eq!(
        started
            .recover_at(marker.armed_at + 1000)
            .expect("watchdog alive"),
        Recovery::InFlight
    );
    drop(liveness);
    assert_eq!(
        started
            .recover_at(marker.armed_at + 1000)
            .expect("watchdog gone"),
        Recovery::Settled(Outcome::Confirmed)
    );
}

#[test]
fn a_symlink_to_an_appimage_survives_install_and_rollback() {
    let mut rig = Rig::new("0.2.6");
    let alias = rig.install_path();
    let target = alias.with_extension("real");
    fs::rename(&alias, &target).expect("original target");
    symlink(&target, &alias).expect("AppImage link");
    rig.updater = rig.updater_at("0.2.6");
    rig.updater.preflight().expect("target is writable");
    let installed = rig.installed(&rig.staged());
    assert!(alias.symlink_metadata().expect("link").is_symlink());
    assert_eq!(fs::read(&target).expect("updated target"), PAYLOAD);
    installed.roll_back().expect("rolled back");
    assert_eq!(text(&alias), "old");
    assert!(alias.symlink_metadata().expect("link").is_symlink());
}

#[test]
fn a_dangling_appimage_alias_chain_resolves_to_its_missing_install_target() {
    let rig = Rig::new("0.2.6");
    let alias = rig.install_path();
    let intermediate = alias.with_extension("current");
    let target = alias.with_extension("target");
    fs::remove_file(&alias).expect("missing installed copy");
    symlink(&target, &intermediate).expect("intermediate link");
    symlink(&intermediate, &alias).expect("launch link");
    let updater = rig.updater_at("0.2.6");
    assert_eq!(
        updater.layout.install_path(),
        fs::canonicalize(rig.folder.path())
            .expect("parent")
            .join(target.file_name().expect("target leaf"))
    );
}

#[test]
fn a_second_download_cannot_delete_an_active_transfer() {
    let rig = Rig::new("0.2.6");
    let offered = rig.available();
    let staged = rig
        .updater
        .download(&offered, &mut |step| {
            if step == Step::Unpacking {
                assert!(matches!(
                    rig.updater.download(&offered, &mut keep_going),
                    Err(UpdateError::DownloadPending)
                ));
            }
            ControlFlow::Continue(())
        })
        .expect("first download still has its artifact");
    assert_eq!(fs::read(staged.path).expect("artifact"), PAYLOAD);
}

#[test]
fn a_leftover_download_is_removed_before_transfer_and_on_discard() {
    let rig = Rig::new("0.2.6");
    let leftover = rig.updater.layout.download_dir().join("interrupted");
    fs::create_dir_all(&leftover).expect("interrupted transfer");
    fs::write(leftover.join("artifact.part"), "partial").expect("partial artifact");
    let staged = rig.staged();
    assert_eq!(fs::read(staged.path).expect("verified artifact"), PAYLOAD);
    assert!(!leftover.exists());
    fs::create_dir_all(&leftover).expect("another interruption");
    rig.updater.discard_staged().expect("discarded");
    assert!(!leftover.exists());
}

#[test]
fn a_deferred_attempt_leaves_the_staged_update_but_consumes_the_request() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    rig.updater.defer_install(&staged).expect("queued");
    let pending = rig
        .updater
        .begin_install(&staged, Vec::new())
        .expect("armed");
    assert!(matches!(
        pending.commit_with(&VirtualClock::idle(TICK), TICK),
        Err(UpdateError::WatchdogNotReady)
    ));
    assert_eq!(
        rig.updater.deferred_install().expect("request consumed"),
        None
    );
    assert_eq!(rig.updater.staged().expect("still staged"), Some(staged));
}

#[test]
fn the_watchdog_preserves_an_appimage_overwritten_in_place() {
    let rig = Rig::new("0.2.6");
    let pending = rig
        .updater
        .begin_install(&rig.staged(), Vec::new())
        .expect("armed");
    let args = pending.watchdog_args().clone();
    let pending = std::cell::Cell::new(Some(pending));
    let clock = VirtualClock::new(TICK, |wait| {
        if wait == 1 {
            let pending = pending.take().expect("armed");
            pending.commit().expect("committed");
            let path = rig.install_path();
            let inode = marker::inode(&path).expect("candidate inode");
            let modified = fs::metadata(&path)
                .expect("candidate metadata")
                .modified()
                .expect("mtime");
            let replacement = vec![0x42; PAYLOAD.len()];
            fs::write(&path, &replacement).expect("overwrite without replacing inode");
            fs::File::options()
                .write(true)
                .open(&path)
                .expect("open replacement")
                .set_times(fs::FileTimes::new().set_modified(modified + Duration::from_secs(2)))
                .expect("distinct mtime");
            assert_eq!(marker::inode(&path).expect("replacement inode"), inode);
        }
    });
    assert_eq!(
        watchdog::watch_with(&args, &clock).expect("watchdog outcome"),
        Outcome::Superseded
    );
    assert_eq!(
        fs::read(rig.install_path()).expect("manual install retained"),
        vec![0x42; PAYLOAD.len()]
    );
}

#[test]
fn a_different_copy_at_the_install_path_cannot_confirm_the_same_version() {
    let rig = Rig::new("0.2.6");
    let _installed = rig.installed(&rig.staged());
    let install = rig.install_path();
    fs::rename(&install, install.with_extension("moved")).expect("move candidate");
    fs::write(&install, "manual replacement").expect("replacement");
    let new_daemon = rig.updater_at("0.3.0");
    assert!(!new_daemon.confirm_started().expect("identity mismatch"));
    let marker = marker::read(&rig.updater.layout.marker())
        .expect("read")
        .expect("armed");
    assert_eq!(
        new_daemon
            .recover_at(marker.armed_at + 1000)
            .expect("recovered"),
        Recovery::Settled(Outcome::Superseded)
    );
    assert_eq!(text(&install), "manual replacement");
    assert!(!rig.updater.layout.marker().exists());
}

#[test]
fn a_restored_commit_is_reported_as_aborted_by_its_watchdog() {
    let rig = Rig::new("0.2.6");
    let pending = rig
        .updater
        .begin_install(&rig.staged(), Vec::new())
        .expect("armed");
    let args = pending.watchdog_args().clone();
    let backup = rig.updater.layout.backup();
    let backup_parent = backup.parent().expect("backup parent");
    let pending = std::cell::Cell::new(Some(pending));
    let clock = VirtualClock::new(TICK, |_| {
        fs::set_permissions(backup_parent, fs::Permissions::from_mode(0o500)).expect("read-only");
        let result = pending.take().expect("armed").commit();
        fs::set_permissions(backup_parent, fs::Permissions::from_mode(0o700)).expect("writable");
        assert!(
            matches!(
                result,
                Err(UpdateError::Swap(swap::SwapError::Restored { .. }))
            ),
            "{result:?}"
        );
    });
    assert_eq!(
        watchdog::watch_with(&args, &clock).expect("watched"),
        Outcome::Aborted
    );
    assert_eq!(text(&rig.install_path()), "old");
}

#[test]
fn an_unwritable_copy_is_blocked_before_anything_is_armed() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let blocked_folder = rig.folder.path();
    fs::set_permissions(blocked_folder, fs::Permissions::from_mode(0o555)).expect("chmod");
    let result = rig.updater.begin_install(&staged, Vec::new());
    fs::set_permissions(blocked_folder, fs::Permissions::from_mode(0o755)).expect("chmod");
    if rustix::process::geteuid().is_root() {
        return;
    }
    assert!(
        matches!(result, Err(UpdateError::Blocked(Blocked::NotWritable(_)))),
        "{result:?}"
    );
    assert_eq!(text(&rig.install_path()), "old");
    assert!(
        marker::read(&rig.updater.layout.marker())
            .expect("read")
            .is_none()
    );
}

#[test]
fn a_staged_update_that_is_no_longer_newer_is_dropped() {
    let rig = Rig::new("0.2.6");
    rig.staged();
    let updated = rig.updater_at("0.3.0");
    assert_eq!(updated.staged().expect("read"), None);
    assert_eq!(rig.staging_entries(), Vec::<String>::new());
}

#[test]
fn the_running_version_must_be_strict_and_the_install_path_must_have_a_name() {
    let strict = Config::new(
        App::Ensemblr,
        "v0.2.6",
        linux(),
        Path::new("/tmp/x"),
        Path::new("/tmp/y"),
    );
    assert!(matches!(Updater::new(strict), Err(UpdateError::Version(_))));
    let nameless = Config::new(
        App::Ensemblr,
        "0.2.6",
        linux(),
        Path::new("/"),
        Path::new("/tmp/y"),
    );
    assert!(matches!(
        Updater::new(nameless),
        Err(UpdateError::BadInstallPath)
    ));
}
