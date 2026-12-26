//! Test 19 of the plan's §4, inside the crate, where a test can stand a
//! failing store in for the keyring: a Secret row is refused while no store
//! takes it, and stored once the user accepts the weaker file store, which
//! the next start honours.

use std::sync::Arc;

use ensemblr_core::integrations::SecretScope;
use ensemblr_core::paths::Places;
use ensemblr_protocol::{
    Failure, IntegrationsFailure, IntegrationsRequest, IntegrationsResponse, Response, SecretValue,
};
#[cfg(target_os = "linux")]
use ensemblr_protocol::{KeyringProblem, KeyringState};
use ensemblr_secrets::{Store, StoreError};

use crate::config::Config;
use crate::integrations::handle;
use crate::integrations::local::keys;
use crate::shared::Shared;

fn set(value: &str) -> IntegrationsRequest {
    IntegrationsRequest::SetSecretRow {
        scope: SecretScope::App,
        name: "API_KEY".to_owned(),
        value: SecretValue::new(value.to_owned()),
        only_here: None,
    }
}

#[tokio::test(flavor = "multi_thread")]
#[cfg(target_os = "linux")]
async fn a_secret_row_waits_for_a_store_and_the_weaker_one_is_kept() {
    let temp = tempfile::tempdir().unwrap();
    let places = Places::under(temp.path());
    let shared: Arc<Shared> =
        Shared::open(Config::new(places.clone()).without_file_watching()).unwrap();
    shared
        .integrations
        .keyring
        .replace_for_tests(Store::memory_failing(StoreError::NoKeyring));

    let refused = handle(&shared, set("sk-live-19")).await;
    assert_eq!(
        refused,
        Err(Failure::Integrations(
            IntegrationsFailure::KeyringUnavailable {
                keyring: KeyringProblem::NoKeyring,
            }
        ))
    );
    let listed = handle(
        &shared,
        IntegrationsRequest::ListSecretRows {
            scope: SecretScope::App,
        },
    )
    .await;
    assert_eq!(
        listed,
        Ok(Response::Integrations(IntegrationsResponse::SecretRows {
            rows: Vec::new()
        }))
    );

    let accepted = handle(&shared, IntegrationsRequest::AcceptWeakSecretStore).await;
    let Ok(Response::Integrations(IntegrationsResponse::Info { info })) = accepted else {
        panic!("AcceptWeakSecretStore answered {accepted:?}");
    };
    assert_eq!(info.keyring, KeyringState::WeakFile);

    let stored = handle(&shared, set("sk-live-19")).await;
    let Ok(Response::Integrations(IntegrationsResponse::SecretRows { rows })) = stored else {
        panic!("SetSecretRow answered {stored:?}");
    };
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].name.as_str(), rows[0].length), ("API_KEY", 10));
    shared.close();

    // The next start opens the weaker store, not the OS keyring.
    assert!(super::super::keyring::accepted_weak(&places.database()));
    let keyring = places.data_dir.join("secrets");
    assert!(keyring.join("secrets.keyring").exists());
    let raw = std::fs::read(keyring.join("secrets.keyring")).unwrap();
    assert!(!raw.windows(10).any(|window| window == b"sk-live-19"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bad_or_reserved_name_is_refused_and_a_value_never_answers_back() {
    let temp = tempfile::tempdir().unwrap();
    let shared: Arc<Shared> =
        Shared::open(Config::new(Places::under(temp.path())).without_file_watching()).unwrap();
    for name in ["1PASSWORD", "ENSEMBLR_PORT", "API-KEY", ""] {
        let request = IntegrationsRequest::SetSecretRow {
            scope: SecretScope::App,
            name: name.to_owned(),
            value: SecretValue::new("value".to_owned()),
            only_here: None,
        };
        let answer = handle(&shared, request).await;
        assert!(
            matches!(
                answer,
                Err(Failure::Integrations(
                    IntegrationsFailure::InvalidEnvName { .. }
                ))
            ),
            "{name}: {answer:?}"
        );
    }
    let stored = handle(&shared, set("hunter2-hunter2")).await.unwrap();
    assert!(!format!("{stored:?}").contains("hunter2"));
    let removed = handle(
        &shared,
        IntegrationsRequest::DeleteSecretRow {
            scope: SecretScope::App,
            name: "API_KEY".to_owned(),
        },
    )
    .await;
    assert_eq!(
        removed,
        Ok(Response::Integrations(IntegrationsResponse::SecretRows {
            rows: Vec::new()
        }))
    );
    shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_row_insert_removes_the_provisional_keyring_value() {
    let temp = tempfile::tempdir().unwrap();
    let shared: Arc<Shared> =
        Shared::open(Config::new(Places::under(temp.path())).without_file_watching()).unwrap();
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute_batch(
                "CREATE TRIGGER fail_secret_insert BEFORE INSERT ON secret_rows \
                 BEGIN SELECT RAISE(ABORT, 'test insert failure'); END;",
            )?;
            Ok(())
        })
        .unwrap();

    assert_eq!(
        handle(&shared, set("provisional-secret")).await,
        Err(Failure::Internal)
    );
    assert_eq!(
        shared
            .integrations
            .keyring
            .get(&keys::secret_row(SecretScope::App, "API_KEY"))
            .await
            .unwrap(),
        None
    );
    shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_row_update_restores_the_previous_keyring_value() {
    let temp = tempfile::tempdir().unwrap();
    let shared: Arc<Shared> =
        Shared::open(Config::new(Places::under(temp.path())).without_file_watching()).unwrap();
    handle(&shared, set("previous-secret")).await.unwrap();
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute_batch(
                "CREATE TRIGGER fail_secret_update BEFORE UPDATE ON secret_rows \
                 BEGIN SELECT RAISE(ABORT, 'test update failure'); END;",
            )?;
            Ok(())
        })
        .unwrap();

    assert_eq!(
        handle(&shared, set("replacement-secret")).await,
        Err(Failure::Internal)
    );
    let kept = shared
        .integrations
        .keyring
        .get(&keys::secret_row(SecretScope::App, "API_KEY"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(kept.as_str(), Some("previous-secret"));
    shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_row_delete_restores_the_keyring_value() {
    let temp = tempfile::tempdir().unwrap();
    let shared: Arc<Shared> =
        Shared::open(Config::new(Places::under(temp.path())).without_file_watching()).unwrap();
    handle(&shared, set("kept-secret")).await.unwrap();
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute_batch(
                "CREATE TRIGGER fail_secret_delete BEFORE DELETE ON secret_rows \
                 BEGIN SELECT RAISE(ABORT, 'test delete failure'); END;",
            )?;
            Ok(())
        })
        .unwrap();

    let removed = handle(
        &shared,
        IntegrationsRequest::DeleteSecretRow {
            scope: SecretScope::App,
            name: "API_KEY".to_owned(),
        },
    )
    .await;
    assert_eq!(removed, Err(Failure::Internal));
    let kept = shared
        .integrations
        .keyring
        .get(&keys::secret_row(SecretScope::App, "API_KEY"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(kept.as_str(), Some("kept-secret"));
    let listed = handle(
        &shared,
        IntegrationsRequest::ListSecretRows {
            scope: SecretScope::App,
        },
    )
    .await
    .unwrap();
    let Response::Integrations(IntegrationsResponse::SecretRows { rows }) = listed else {
        panic!("ListSecretRows answered {listed:?}");
    };
    assert_eq!(rows.len(), 1);
    shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_keyring_delete_failure_keeps_the_row_for_retry() {
    let temp = tempfile::tempdir().unwrap();
    let shared: Arc<Shared> =
        Shared::open(Config::new(Places::under(temp.path())).without_file_watching()).unwrap();
    handle(&shared, set("kept-secret")).await.unwrap();
    shared
        .integrations
        .keyring
        .replace_for_tests(Store::memory_failing(StoreError::NoKeyring));

    let removed = handle(
        &shared,
        IntegrationsRequest::DeleteSecretRow {
            scope: SecretScope::App,
            name: "API_KEY".to_owned(),
        },
    )
    .await;
    assert!(matches!(
        removed,
        Err(Failure::Integrations(
            IntegrationsFailure::KeyringUnavailable { .. }
        ))
    ));
    let listed = handle(
        &shared,
        IntegrationsRequest::ListSecretRows {
            scope: SecretScope::App,
        },
    )
    .await
    .unwrap();
    let Response::Integrations(IntegrationsResponse::SecretRows { rows }) = listed else {
        panic!("ListSecretRows answered {listed:?}");
    };
    assert_eq!(rows.len(), 1);
    shared.close();
}
