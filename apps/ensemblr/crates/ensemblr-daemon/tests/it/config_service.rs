//! `config.json`'s service through the socket (phase 15 §2.2, plan §5 A1–A4
//! and A6–A10): field-level fallback, the managed layer, live reload after
//! the debounce, a file that doesn't parse never written, the daemon's own
//! write published once, and a patch racing an external edit keeping both.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::support::PATIENCE;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use ensemblr_client::settings::{
    ConfigEvent, ConfigSnapshot, ConfigSubscription, FileState, Followed, SettingsFailure,
};
use ensemblr_client::{Client, ClientError};
use ensemblr_core::DiagnosticCode;
use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::config::resolve::Source;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::paths::Places;
use ensemblr_core::product::{Channel, Product, UpdatePolicy};
use ensemblr_daemon::{Config, Daemon};
use ensemblr_protocol::Failure;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::time::timeout;

/// How long to listen for an update that must not come: past the
/// watcher's and the service's debounces.
const QUIET: Duration = Duration::from_millis(900);

/// A daemon on places under a temporary directory, with `config.json`
/// holding `text` before it starts, and a client of it.
async fn daemon(text: Option<&str>) -> (TempDir, Daemon, Client, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let places = Places::under(directory.path());
    let file = places.config_file();
    if let Some(text) = text {
        fs::create_dir_all(&places.config_dir).unwrap();
        fs::write(&file, text).unwrap();
    }
    let daemon = Daemon::start(Config {
        harnesses: false,
        ..Config::new(places)
    })
    .await
    .unwrap();
    let client = Client::connect(daemon.socket(), "config tests")
        .await
        .unwrap();
    (directory, daemon, client, file)
}

fn value(snapshot: &ConfigSnapshot, id: SettingId) -> (Value, Source, bool) {
    let resolved = snapshot
        .values
        .iter()
        .find(|resolved| resolved.id == id)
        .unwrap();
    (resolved.value.clone(), resolved.source, resolved.locked)
}

fn set(id: SettingId, value: Value) -> Vec<ConfigChange> {
    vec![ConfigChange {
        id,
        value: Some(value),
    }]
}

async fn next(subscription: &mut ConfigSubscription) -> Box<ConfigSnapshot> {
    match timeout(PATIENCE, subscription.next())
        .await
        .unwrap()
        .unwrap()
    {
        ConfigEvent::Changed(snapshot) | Followed::Resubscribed(snapshot) => snapshot,
        Followed::Disconnected => panic!("the daemon went"),
    }
}

/// The first snapshot `wanted` takes.
async fn until(
    subscription: &mut ConfigSubscription,
    wanted: impl Fn(&ConfigSnapshot) -> bool,
) -> Box<ConfigSnapshot> {
    loop {
        let snapshot = next(subscription).await;
        if wanted(&snapshot) {
            return snapshot;
        }
    }
}

/// Whether anything comes within [`QUIET`].
async fn nothing_more(subscription: &mut ConfigSubscription) -> bool {
    timeout(QUIET, subscription.next()).await.is_err()
}

fn refused(error: ClientError) -> SettingsFailure {
    match error {
        ClientError::Daemon(Failure::Settings(failure)) => failure,
        other => panic!("not a settings refusal: {other:?}"),
    }
}

#[tokio::test]
async fn a_bad_field_falls_back_alone() {
    let (_directory, daemon, client, _) = daemon(Some(
        r#"{ "app": { "appearance": { "theme": "blue", "terminalFontSize": 14 } } }"#,
    ))
    .await;

    let subscription = client.subscribe_config().await.unwrap();
    let snapshot = subscription.start();

    assert_eq!(snapshot.file, FileState::Parsed);
    assert_eq!(
        value(snapshot, SettingId::Theme),
        (json!("system"), Source::BuiltIn, false)
    );
    assert_eq!(
        value(snapshot, SettingId::TerminalFontSize),
        (json!(14), Source::Config, false)
    );
    let diagnostic = &snapshot.diagnostics[0];
    assert_eq!(
        (
            diagnostic.setting,
            diagnostic.found.clone(),
            &diagnostic.diagnostic.code
        ),
        (
            Some(SettingId::Theme),
            Some(json!("blue")),
            &DiagnosticCode::InvalidValue
        )
    );
    daemon.shutdown().await;
}

#[tokio::test]
async fn schema_version_2_falls_back_whole_file() {
    let (_directory, daemon, client, _) = daemon(Some(
        r#"{ "schemaVersion": 2, "app": { "appearance": { "theme": "dark" } } }"#,
    ))
    .await;

    let subscription = client.subscribe_config().await.unwrap();
    let snapshot = subscription.start();

    assert_eq!(
        value(snapshot, SettingId::Theme),
        (json!("system"), Source::BuiltIn, false)
    );
    assert_eq!(
        snapshot.diagnostics[0].diagnostic.code,
        DiagnosticCode::UnsupportedSchemaVersion { found: json!(2) }
    );
    daemon.shutdown().await;
}

#[tokio::test]
async fn managed_lock_wins_and_refuses_a_patch() {
    let text = r#"{
        "app": { "general": { "language": "ru" } },
        "managed": { "locked": { "general": { "language": true } }, "values": { "general": { "language": "en" } } }
    }"#;
    let (_directory, daemon, client, file) = daemon(Some(text)).await;

    let subscription = client.subscribe_config().await.unwrap();
    let refusal = client
        .patch_config(set(SettingId::Language, json!("el")))
        .await
        .unwrap_err();

    assert_eq!(
        value(subscription.start(), SettingId::Language),
        (json!("en"), Source::Managed, true)
    );
    assert_eq!(
        refused(refusal),
        SettingsFailure::SettingLocked {
            id: SettingId::Language
        }
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
    daemon.shutdown().await;
}

#[tokio::test]
async fn managed_lock_without_value_uses_app_value() {
    let (_directory, daemon, client, _) = daemon(Some(
        r#"{ "app": { "general": { "language": "ru" } }, "managed": { "locked": { "general": { "language": true } } } }"#,
    ))
    .await;

    let subscription = client.subscribe_config().await.unwrap();
    let snapshot = subscription.start();

    assert_eq!(
        value(snapshot, SettingId::Language),
        (json!("ru"), Source::Managed, true)
    );
    assert_eq!(
        (
            snapshot.diagnostics[0].setting,
            &snapshot.diagnostics[0].diagnostic.code
        ),
        (
            Some(SettingId::Language),
            &DiagnosticCode::LockedWithoutValue
        )
    );
    daemon.shutdown().await;
}

#[tokio::test]
async fn an_external_edit_reaches_subscribers_after_debounce() {
    let (_directory, daemon, client, file) = daemon(None).await;
    let mut subscription = client.subscribe_config().await.unwrap();
    assert_eq!(subscription.start().file, FileState::Missing);

    // An editor's save: a temporary file renamed over the real one.
    let staged = file.with_extension("json.tmp");
    fs::write(
        &staged,
        r#"{ "app": { "appearance": { "theme": "dark" } } }"#,
    )
    .unwrap();
    fs::rename(&staged, &file).unwrap();
    let snapshot = next(&mut subscription).await;

    assert_eq!(snapshot.file, FileState::Parsed);
    assert_eq!(
        value(&snapshot, SettingId::Theme),
        (json!("dark"), Source::Config, false)
    );
    assert!(snapshot.last_good_at_ms.is_some());
    daemon.shutdown().await;
}

#[tokio::test]
async fn an_unparseable_file_is_never_overwritten() {
    let (_directory, daemon, client, file) =
        daemon(Some(r#"{ "app": { "appearance": { "theme": "dark" } } }"#)).await;
    let mut subscription = client.subscribe_config().await.unwrap();
    let broken = b"{\n  \"app\": { \"appearance\": { \"theme\": \"light\" \n";
    fs::write(&file, broken).unwrap();
    let snapshot = next(&mut subscription).await;

    let refusal = client
        .patch_config(set(SettingId::CodeLigatures, json!(false)))
        .await
        .unwrap_err();

    assert!(
        matches!(snapshot.file, FileState::Unparseable { line: 3, .. }),
        "{:?}",
        snapshot.file
    );
    assert_eq!(
        value(&snapshot, SettingId::Theme),
        (json!("dark"), Source::Config, false),
        "the last good copy's"
    );
    assert!(
        matches!(&refusal, ClientError::Daemon(Failure::SettingsUnparseable { path }) if *path == file),
        "{refusal:?}"
    );
    assert_eq!(fs::read(&file).unwrap(), broken);
    daemon.shutdown().await;
}

#[tokio::test]
async fn our_own_write_is_published_once() {
    let (_directory, daemon, client, file) = daemon(None).await;
    let mut subscription = client.subscribe_config().await.unwrap();

    let revision = client
        .patch_config(set(SettingId::Theme, json!("light")))
        .await
        .unwrap();
    let snapshot = next(&mut subscription).await;

    assert_eq!(snapshot.revision, revision);
    assert_eq!(
        value(&snapshot, SettingId::Theme),
        (json!("light"), Source::Config, false)
    );
    assert!(
        nothing_more(&mut subscription).await,
        "the watcher's echo was published"
    );
    let written: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(written["schemaVersion"], json!(1));
    daemon.shutdown().await;
}

#[tokio::test]
async fn a_patch_racing_an_external_edit_keeps_both() {
    let (_directory, daemon, client, file) = daemon(Some("{}")).await;
    let mut subscription = client.subscribe_config().await.unwrap();

    // The edit lands before the watcher's debounce lets the service read
    // it; the patch reads the file afresh and keeps it.
    fs::write(
        &file,
        r#"{ "app": { "git": { "branchPrefixCustom": "mine/" } } }"#,
    )
    .unwrap();
    client
        .patch_config(set(SettingId::Theme, json!("dark")))
        .await
        .unwrap();
    let snapshot = until(&mut subscription, |snapshot| {
        value(snapshot, SettingId::Theme).0 == json!("dark")
    })
    .await;

    let written: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(written["app"]["git"]["branchPrefixCustom"], json!("mine/"));
    assert_eq!(written["app"]["appearance"]["theme"], json!("dark"));
    assert_eq!(
        value(&snapshot, SettingId::BranchPrefixCustom).0,
        json!("mine/")
    );
    daemon.shutdown().await;
}

/// A release build whose config folder is the one Ensemblr 0.2 used, as on
/// Linux, writes `config.json` and no copy of it.
#[tokio::test]
async fn changing_a_setting_writes_no_copy_of_the_old_file() {
    let directory = tempfile::tempdir().unwrap();
    let home = directory.path().canonicalize().unwrap().join("home");
    let places = Places {
        root: home.join("Ensemblr"),
        config_dir: home.join(".config/ensemblr"),
        data_dir: directory.path().join("data"),
        socket: directory.path().join("d.sock"),
    };
    fs::create_dir_all(&places.config_dir).unwrap();
    fs::write(places.config_file(), "{}").unwrap();
    let data = places.data_dir.clone();
    let mut config = Config::new(places);
    config.product = Product {
        channel: Channel::Release,
        update_policy: UpdatePolicy::SelfUpdating,
    };
    config.harnesses = false;
    config.harness_homes.codex = home.join(".codex");
    config.harness_homes.pi = home.join(".pi/agent");
    config.harness_homes.home = home;
    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "config tests")
        .await
        .unwrap();

    client
        .patch_config(set(SettingId::Theme, json!("dark")))
        .await
        .unwrap();

    assert!(!data.join("electron-config.json").exists());
    daemon.shutdown().await;
}

#[tokio::test]
async fn finishing_onboarding_writes_the_daemons_now() {
    let (_directory, daemon, client, file) = daemon(None).await;

    client.finish_onboarding().await.unwrap();

    let written: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    let at = written["app"]["onboarding"]["completedAt"]
        .as_str()
        .unwrap();
    assert!(at.len() == 20 && at.ends_with('Z'), "{at}");
    daemon.shutdown().await;
}

#[tokio::test]
async fn the_update_feed_observes_a_local_preference_change_and_external_edit() {
    let (_directory, daemon, client, config) = daemon(None).await;
    let mut feed = client.subscribe_updates().await.unwrap();
    assert!(feed.snapshot().automatic_updates);
    client.set_automatic_updates(false).await.unwrap();
    let off = timeout(PATIENCE, feed.next()).await.unwrap().unwrap();
    assert!(!off.automatic_updates);

    fs::write(&config, r#"{"app":{"general":{"automaticUpdates":true}}}"#).unwrap();
    let on = timeout(PATIENCE, feed.next()).await.unwrap().unwrap();
    assert!(on.automatic_updates);
    daemon.shutdown().await;
}

/// Checks a listed Config recheck reloads an external symlink target that other listed checks leave alone.
#[tokio::test]
async fn a_listed_config_recheck_reloads_a_changed_symlink_target() {
    use ensemblr_core::setup::CheckId;
    use std::os::unix::fs::symlink;

    let directory = tempfile::tempdir().unwrap();
    let places = Places::under(&directory.path().join("places"));
    let external = directory.path().join("external/config.json");
    fs::create_dir_all(external.parent().unwrap()).unwrap();
    fs::create_dir_all(&places.config_dir).unwrap();
    fs::write(&external, r#"{"app":{"appearance":{"theme":"dark"}}}"#).unwrap();
    symlink(&external, places.config_file()).unwrap();
    let daemon = Daemon::start(Config {
        harnesses: false,
        gh: directory.path().join("missing-gh"),
        glab: directory.path().join("missing-glab"),
        ..Config::new(places)
    })
    .await
    .unwrap();
    let client = Client::connect(daemon.socket(), "listed config recheck test")
        .await
        .unwrap();
    let mut subscription = client.subscribe_config().await.unwrap();
    assert_eq!(
        value(subscription.start(), SettingId::Theme).0,
        json!("dark")
    );
    assert!(nothing_more(&mut subscription).await);
    fs::write(&external, r#"{"app":{"appearance":{"theme":"light"}}}"#).unwrap();
    client
        .recheck_setup(Some(vec![CheckId::Git]))
        .await
        .unwrap();
    let unchanged = client.subscribe_config().await.unwrap();
    assert_eq!(value(unchanged.start(), SettingId::Theme).0, json!("dark"));
    client
        .recheck_setup(Some(vec![CheckId::Config]))
        .await
        .unwrap();
    let updated = until(&mut subscription, |snapshot| {
        value(snapshot, SettingId::Theme).0 == json!("light")
    })
    .await;
    assert_eq!(value(&updated, SettingId::Theme).1, Source::Config);
    daemon.shutdown().await;
}
