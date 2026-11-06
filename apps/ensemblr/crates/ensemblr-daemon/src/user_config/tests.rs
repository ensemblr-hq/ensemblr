use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::paths::Places;
use ensemblr_protocol::Failure;
use ensemblr_protocol::settings::SettingsFailure;
use serde_json::json;

use super::{patch_as_agent, resolved};
use crate::config::Config;
use crate::shared::Shared;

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
        SettingId::Environment,
    ] {
        assert!(!super::agent_may_write(id), "{id:?}");
    }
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
