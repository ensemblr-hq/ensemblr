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
mod installation;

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
