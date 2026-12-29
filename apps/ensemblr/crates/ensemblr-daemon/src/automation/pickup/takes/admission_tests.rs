//! Shared-domain admission and in-flight publication coverage.

use super::*;
use crate::config::Config;
use ensemblr_core::fleet::{Listen, ListenSetting};
use ensemblr_core::paths::Places;
use ensemblr_protocol::FleetRequest;

/// Checks committed publication coverage while an old pass has not opened a Session.
#[tokio::test]
async fn an_in_flight_pass_loses_coverage_when_its_sources_are_replaced() {
    let temp = tempfile::tempdir().unwrap();
    let shared = Shared::open(Config {
        harnesses: false,
        ..Config::new(Places::under(temp.path())).without_file_watching()
    })
    .unwrap();
    requests::handle(
        &shared,
        FleetRequest::SetListen {
            setting: ListenSetting {
                mode: Listen::Off,
                port: None,
            },
        },
    )
    .await
    .unwrap();
    requests::handle(&shared, FleetRequest::Join).await.unwrap();
    let project = ProjectId::from_uuid(uuid::Uuid::now_v7());
    let repository = "git.example/studio/clone";
    let old = BTreeSet::from([TakesFrom::Forge {
        repository: "git.example/studio/old".to_owned(),
    }]);
    let new = BTreeSet::from([TakesFrom::Forge {
        repository: "git.example/studio/new".to_owned(),
    }]);
    let named = || Some(repository.to_owned());
    for sources in [&old, &new] {
        tests::put(&shared, project, named(), sources.clone()).await;
        commit(
            &shared,
            &Arc::clone(&shared.fleet.change).lock_owned().await,
        )
        .await
        .unwrap();
        assert_eq!(covers(&shared, Some(repository), &old), sources == &old);
    }
    tests::put(&shared, project, named(), old.clone()).await;
    assert!(!covers(&shared, Some(repository), &old));
    assert!(covers(&shared, Some(repository), &new));
}
