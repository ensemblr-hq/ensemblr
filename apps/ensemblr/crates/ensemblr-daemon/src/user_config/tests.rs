use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::paths::Places;
use ensemblr_harness::ContributorMode;
use ensemblr_protocol::Failure;
use ensemblr_protocol::settings::SettingsFailure;
use serde_json::json;

use super::{patch_as_agent, resolved};
use crate::config::Config;
use crate::shared::Shared;

/// A missing preference defaults on only when the file is usable or absent.
#[test]
fn startup_reads_the_update_preference_safely() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("config.json");
    assert!(super::startup_updates_enabled(&file));
    for (bytes, enabled) in [
        (b"{}".as_slice(), true),
        (br#"{"app":{"general":{"automaticUpdates":false}}}"#, false),
        (
            br#"{"app":{"general":{"automaticUpdates":"false"}}}"#,
            false,
        ),
        (br#"{"app":{"general":false}}"#, false),
        (br#"{"schemaVersion":2}"#, false),
        (b"{", false),
        (b"{\"x\":\"\xff\"}", false),
    ] {
        std::fs::write(&file, bytes).unwrap();
        assert_eq!(super::startup_updates_enabled(&file), enabled, "{bytes:?}");
    }
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    assert!(!super::startup_updates_enabled(&file));
    std::fs::remove_dir(&file).unwrap();
    std::os::unix::fs::symlink(temp.path().join("missing"), &file).unwrap();
    assert!(!super::startup_updates_enabled(&file));
}

/// A read or parse failure disables updates until a successful reload.
#[tokio::test]
async fn update_preference_stays_off_until_the_file_can_be_read_again() {
    let temp = tempfile::tempdir().unwrap();
    let places = Places::under(temp.path());
    let file = places.config_file();
    let shared = Shared::open(Config {
        harnesses: false,
        ..Config::new(places)
    })
    .unwrap();
    let enabled = || shared.updates.snapshot().automatic_updates;

    std::fs::write(&file, "{}").unwrap();
    super::reload(&shared);
    assert!(enabled());
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    super::reload(&shared);
    assert!(!enabled());
    std::fs::remove_dir(&file).unwrap();
    std::fs::write(&file, "{}").unwrap();
    super::reload(&shared);
    assert!(enabled());
    std::fs::write(&file, "{").unwrap();
    super::reload(&shared);
    assert!(!enabled());
    std::fs::remove_file(&file).unwrap();
    super::reload(&shared);
    assert!(enabled());
    shared.close();
}

fn change(id: SettingId, value: serde_json::Value) -> ConfigChange {
    ConfigChange {
        id,
        value: Some(value),
    }
}

#[tokio::test]
async fn an_agent_cant_change_the_compute_queue() {
    let temp = tempfile::tempdir().unwrap();
    let places = Places::under(temp.path());
    let file = places.config_file();
    let shared = Shared::open(Config {
        harnesses: false,
        ..Config::new(places)
    })
    .unwrap();

    let refused = patch_as_agent(
        &shared,
        vec![
            change(SettingId::Theme, json!("dark")),
            change(SettingId::QueueConcurrency, json!(4)),
        ],
    )
    .await;
    let allowed = patch_as_agent(&shared, vec![change(SettingId::Theme, json!("dark"))]).await;

    assert_eq!(
        refused,
        Err(Failure::Settings(SettingsFailure::SettingNotWritable {
            id: SettingId::QueueConcurrency
        }))
    );
    assert!(allowed.is_ok(), "{allowed:?}");
    let values = resolved(&shared);
    let value = |id| {
        values
            .iter()
            .find(|resolved| resolved.id == id)
            .map(|resolved| resolved.value.clone())
    };
    assert_eq!(value(SettingId::Theme), Some(json!("dark")));
    assert_eq!(value(SettingId::QueueConcurrency), Some(json!(1)));
    assert!(file.exists());
    for id in [
        SettingId::QueueEnabled,
        SettingId::ClaudeReadOnlyTools,
        SettingId::PiReadOnlyTools,
        SettingId::MuseReadOnlyTools,
        SettingId::MuseContributorMode,
        SettingId::Environment,
    ] {
        assert!(!super::agent_may_write(id), "{id:?}");
    }
    shared.close();
}

#[tokio::test]
async fn contributor_mode_follows_muse_code_until_the_user_turns_it_off() {
    let temp = tempfile::tempdir().unwrap();
    let places = Places::under(temp.path());
    let file = places.config_file();
    std::fs::create_dir_all(&places.config_dir).unwrap();
    let shared = Shared::open(Config {
        harnesses: false,
        ..Config::new(places)
    })
    .unwrap();

    let untouched = crate::sessions::contributor_mode(&shared, None);
    std::fs::write(
        &file,
        r#"{"app": {"providers": {"museContributorMode": "off"}}}"#,
    )
    .unwrap();
    super::reload(&shared);
    let turned_off = crate::sessions::contributor_mode(&shared, None);

    assert_eq!(untouched, ContributorMode::AsInMuse);
    assert_eq!(turned_off, ContributorMode::Off);
    shared.close();
}

#[tokio::test]
async fn checking_the_setup_again_reads_a_mended_config_file() {
    let temp = tempfile::tempdir().unwrap();
    let places = Places::under(temp.path());
    let file = places.config_file();
    let shared = Shared::open(Config {
        harnesses: false,
        ..Config::new(places)
    })
    .unwrap();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "{ not json").unwrap();
    super::reload(&shared);
    let state = || crate::state::lock(&shared.settings.config.now).file;
    assert!(
        matches!(
            state(),
            ensemblr_protocol::settings::FileState::Unparseable { .. }
        ),
        "{:?}",
        state()
    );

    std::fs::write(&file, "{}").unwrap();
    let _done = crate::setup::recheck(&shared, None);

    assert_eq!(state(), ensemblr_protocol::settings::FileState::Parsed);
    shared.close();
}

#[tokio::test]
async fn a_subscriber_whose_queue_was_full_hears_the_latest_snapshot_later() {
    use ensemblr_protocol::settings::SettingsUpdate;
    use ensemblr_protocol::{RequestId, ServerFrame, Update};

    use crate::outbox::{ConnectionId, Outbox, Subscriber};

    let temp = tempfile::tempdir().unwrap();
    let shared = Shared::open(Config {
        harnesses: false,
        ..Config::new(Places::under(temp.path()))
    })
    .unwrap();
    let (frames, mut received) = tokio::sync::mpsc::channel(1);
    let subscriber = Subscriber::new(RequestId(7), Outbox::new(ConnectionId(1), frames));
    super::subscribe(&shared, subscriber).unwrap();

    // The first change fills the one-frame queue; the second finds it full.
    patch_as_agent(&shared, vec![change(SettingId::Theme, json!("dark"))])
        .await
        .unwrap();
    let revision = patch_as_agent(&shared, vec![change(SettingId::Theme, json!("light"))])
        .await
        .unwrap();
    assert!(received.try_recv().is_ok());
    tokio::time::sleep(super::RETRY * 3).await;

    let Ok(ServerFrame::Update {
        update: Update::Settings(SettingsUpdate::ConfigChanged { snapshot }),
        ..
    }) = received.try_recv()
    else {
        panic!("the retry sent nothing");
    };
    assert_eq!(snapshot.revision, revision);
    shared.close();
}
