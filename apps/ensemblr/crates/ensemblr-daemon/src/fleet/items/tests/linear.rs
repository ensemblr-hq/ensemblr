//! Linear's shared authorization against the loopback fake and memory keyrings.

use super::*;
use crate::integrations::linear::{accounts, problem::Problem, tokens};
use ensemblr_client::integrations::IntegrationsEvent;
use ensemblr_core::integrations::LinearAccountId;
use ensemblr_linear::fake::{Failure as LinearFailure, FakeLinear, Organization};

/// Starts `fake`'s Machine, with `other_client` selecting a different local client.
pub(super) async fn node(fake: &FakeLinear, other_client: bool) -> Node {
    let mut endpoints = fake.endpoints();
    if other_client {
        endpoints.client_id = Some("another-client".into());
    }
    Node::configured(|config| config.integrations.linear = Some(endpoints)).await
}

/// Seeds one organization in a new loopback fake and returns it.
pub(super) async fn fake() -> FakeLinear {
    let fake = FakeLinear::start().await.unwrap();
    fake.seed(Organization {
        id: "org".into(),
        name: "Organization".into(),
        url_key: "org".into(),
        viewer: ("person".into(), "Person".into()),
        ..Default::default()
    });
    fake
}

/// Signs `node` into `fake` and waits for its cache warm-up, returning its id.
pub(super) async fn connect(node: &Node, fake: &FakeLinear) -> LinearAccountId {
    crate::integrations::linear::tests::sign_in(node.shared(), fake, "org").await
}

/// Two members holding one authorization, with background gossip stopped.
pub(super) async fn world() -> (FakeLinear, Node, Node, LinearAccountId, LinearAccountId) {
    let fake = fake().await;
    let (a, b) = (node(&fake, false).await, node(&fake, true).await);
    let a_id = connect(&a, &fake).await;
    pair(&a, &b).await;
    quiet(&[&a, &b]).await;
    let b_id = accounts::all(b.shared())[0].id;
    stop(&a);
    stop(&b);
    (fake, a, b, a_id, b_id)
}

/// Forces `id`'s next token use on `node` to refresh.
pub(super) fn expire(node: &Node, id: LinearAccountId) {
    accounts::set_expiry(node.shared(), id, 0).unwrap();
}

/// The stored access or refresh token for `id` on `node`.
pub(super) async fn token(node: &Node, id: LinearAccountId, refresh: bool) -> String {
    let pair = tokens::pair(&node.shared().integrations.keyring, id)
        .await
        .unwrap();
    let token = if refresh { pair.refresh } else { pair.access };
    token.unwrap().expose().to_owned()
}

/// What the Fleet calls the fake's organization.
pub(super) fn organization() -> ItemKey {
    ItemKey::Linear {
        organization: "org".into(),
    }
}

/// Number of actual OAuth refresh requests, including refused ones.
fn refresh_requests(fake: &FakeLinear) -> usize {
    fake.requests()
        .iter()
        .filter(|r| r.operation.as_deref() == Some("refresh_token"))
        .count()
}

#[tokio::test]
async fn a_newer_pair_from_a_member_is_used_without_asking_linear() {
    let (fake, a, b, a_id, b_id) = world().await;
    b.listen(Listen::Off).await;
    expire(&a, a_id);
    tokens::access(a.shared(), a_id).await.unwrap();
    let requests = refresh_requests(&fake);
    expire(&b, b_id);
    let used = tokens::access(b.shared(), b_id).await.unwrap();
    assert_eq!(used.expose(), token(&a, a_id, false).await);
    assert_eq!(refresh_requests(&fake), requests);
}

#[tokio::test]
async fn a_refreshed_pair_reaches_the_other_members_at_once() {
    let (fake, a, b, a_id, b_id) = world().await;
    expire(&a, a_id);
    tokens::access(a.shared(), a_id).await.unwrap();
    assert_eq!(fake.refreshes(), 1);
    until("the new pair to reach the other member", || async {
        token(&a, a_id, true).await == token(&b, b_id, true).await
    })
    .await;
    let key = organization();
    let stamp = super::super::version(a.shared(), &key).unwrap().unwrap();
    assert_eq!((stamp.revision, stamp.renewal), (1, 1));
}

#[tokio::test]
async fn two_members_refreshing_at_once_end_with_one_pair() {
    let (fake, a, b, a_id, b_id) = world().await;
    expire(&a, a_id);
    expire(&b, b_id);
    let (one, two) = tokio::time::timeout(PATIENCE, async {
        tokio::join!(
            tokens::access(a.shared(), a_id),
            tokens::access(b.shared(), b_id)
        )
    })
    .await
    .unwrap();
    assert_eq!(one.unwrap(), two.unwrap());
    assert_eq!(fake.refreshes(), 1);
    assert_eq!(token(&a, a_id, true).await, token(&b, b_id, true).await);
}

#[tokio::test]
async fn two_members_asking_each_other_dont_wait_for_each_other() {
    let (_fake, a, b, a_id, b_id) = world().await;
    expire(&a, a_id);
    expire(&b, b_id);
    let _a_reader = accounts::credentials(a.shared(), a_id).read_owned().await;
    let _b_reader = accounts::credentials(b.shared(), b_id).read_owned().await;
    let result = tokio::time::timeout(gossip::EACH, async {
        tokio::join!(
            tokens::access(a.shared(), a_id),
            tokens::access(b.shared(), b_id)
        )
    })
    .await
    .unwrap();
    assert!(result.0.is_ok() && result.1.is_ok());
}

#[tokio::test]
async fn a_refresh_uses_the_client_id_the_account_was_connected_with() {
    let (_fake, _a, b, _a_id, b_id) = world().await;
    assert_eq!(
        crate::integrations::linear::client_id(b.shared()).as_deref(),
        Some("another-client")
    );
    expire(&b, b_id);
    assert!(tokens::access(b.shared(), b_id).await.is_ok());
    assert_eq!(
        accounts::get(b.shared(), b_id)
            .unwrap()
            .client_id
            .as_deref(),
        Some(ensemblr_linear::fake::CLIENT_ID)
    );
}

/// [`world`] with `b` off and `a`'s refused refresh waiting for it.
///
/// # Returns
///
/// The fake, both members and their local account ids.
async fn waiting_world() -> (FakeLinear, Node, Node, LinearAccountId, LinearAccountId) {
    let (fake, a, b, a_id, b_id) = world().await;
    b.listen(Listen::Off).await;
    fake.fail("org", LinearFailure::Auth);
    expire(&a, a_id);
    assert_eq!(
        tokens::access(a.shared(), a_id).await,
        Err(Problem::WaitingForFleet)
    );
    (fake, a, b, a_id, b_id)
}

#[tokio::test]
async fn a_refused_refresh_waits_while_a_member_is_off_and_asks_linear_nothing_more() {
    let (fake, a, _b, a_id, _b_id) = waiting_world().await;
    let requests = fake.requests().len();
    assert_eq!(
        tokens::access(a.shared(), a_id).await,
        Err(Problem::WaitingForFleet)
    );
    assert_eq!(fake.requests().len(), requests);
    assert!(accounts::get(a.shared(), a_id).unwrap().waiting);
}

/// An open Settings reads the links again each time the feed says something, so
/// a read that has it say something would never end.
#[tokio::test]
async fn reading_the_links_of_a_waiting_account_tells_the_apps_nothing() {
    let (_fake, a, _b, _a_id, _b_id) = waiting_world().await;
    let (project, _) = a.project(None).await;
    let forget = |sql: &rusqlite::Transaction<'_>| {
        sql.execute("DELETE FROM linear_metadata", [])?;
        Ok(())
    };
    a.shared().state.store().local(forget).unwrap();
    let mut feed = a.client.subscribe_integrations().await.unwrap();

    for _ in 0..2 {
        let info = a.client.issue_links(project).await.unwrap();
        assert!(matches!(
            info.linear.accounts[0].listed,
            ensemblr_protocol::Listed::Failed { .. }
        ));
    }

    crate::integrations::feed::linear_changed(a.shared(), None);
    let said = tokio::time::timeout(PATIENCE, feed.next()).await;
    assert!(
        matches!(said, Ok(Ok(IntegrationsEvent::LinearChanged(_)))),
        "the reads said something: {said:?}"
    );
}

#[tokio::test]
async fn a_waiting_account_works_again_when_a_newer_pair_arrives() {
    let (fake, a, b, a_id, b_id) = waiting_world().await;
    fake.heal("org");
    expire(&b, b_id);
    let used = tokens::access(b.shared(), b_id).await.unwrap();
    until("the new pair to end the wait", || async {
        !accounts::get(a.shared(), a_id).unwrap().waiting
    })
    .await;
    assert_eq!(tokens::access(a.shared(), a_id).await.unwrap(), used);
}

#[tokio::test]
async fn a_waiting_account_needs_reconnecting_once_every_member_was_asked() {
    let (fake, a, b, a_id, _b_id) = waiting_world().await;
    let requests = fake.requests().len();
    b.listen(Listen::Addresses(vec![Ipv4Addr::LOCALHOST.into()]))
        .await;
    a.client.fleet_merge(b.shared().fleet.list()).await.unwrap();
    share_soon(a.shared());
    gossip::pass_on(a.shared(), true).await;
    assert_eq!(
        tokens::access(a.shared(), a_id).await,
        Err(Problem::ReconnectRequired)
    );
    assert_eq!(fake.requests().len(), requests);
}

#[tokio::test]
async fn connecting_again_on_one_member_repairs_every_member() {
    let (fake, a, b, a_id, b_id) = world().await;
    accounts::require_reconnect(a.shared(), a_id);
    accounts::require_reconnect(b.shared(), b_id);
    assert_eq!(connect(&a, &fake).await, a_id);
    gossip::ask_members(a.shared()).await;
    assert!(!accounts::get(b.shared(), b_id).unwrap().reconnect);
    assert_eq!(token(&a, a_id, true).await, token(&b, b_id, true).await);
}

#[tokio::test]
async fn a_replaced_authorization_is_never_revoked() {
    let (fake, a, b, a_id, b_id) = world().await;
    connect(&a, &fake).await;
    gossip::ask_members(a.shared()).await;
    assert_eq!(token(&a, a_id, true).await, token(&b, b_id, true).await);
    assert!(!fake.requests().iter().any(|r| r.path == "/oauth/revoke"));
}

#[tokio::test]
async fn a_disconnect_revokes_once_on_the_member_that_asked() {
    let (fake, a, b, a_id, _b_id) = world().await;
    a.client.linear_sign_out(a_id).await.unwrap();
    gossip::ask_members(a.shared()).await;
    assert_eq!(accounts::all(b.shared()).len(), 0);
    assert_eq!(
        fake.requests()
            .iter()
            .filter(|r| r.path == "/oauth/revoke")
            .count(),
        1
    );
}

#[tokio::test]
async fn a_refresh_that_ends_after_leaving_stores_nothing() {
    let (fake, a, b, a_id, _b_id) = world().await;
    expire(&a, a_id);
    let (arrived, release) = fake.pause_refresh();
    let shared = Arc::clone(a.shared());
    let refreshing = tokio::spawn(async move { tokens::access(&shared, a_id).await });
    tokio::time::timeout(PATIENCE, arrived.notified())
        .await
        .unwrap();
    a.client.fleet_remove(a.key()).await.unwrap();
    release.notify_one();
    assert_eq!(refreshing.await.unwrap(), Err(Problem::NotConnected));
    assert_eq!(accounts::all(a.shared()).len(), 0);
    let left = tokens::pair(&a.shared().integrations.keyring, a_id).await;
    assert_eq!(left.unwrap(), tokens::Pair::default());
    assert_eq!(accounts::all(b.shared()).len(), 1);
}

#[tokio::test]
async fn a_refresh_never_raises_revision_or_restores_a_disconnect() {
    let (fake, a, b, a_id, b_id) = world().await;
    expire(&a, a_id);
    let (arrived, release) = fake.pause_refresh();
    let shared = Arc::clone(a.shared());
    let refreshing = tokio::spawn(async move { tokens::access(&shared, a_id).await });
    tokio::time::timeout(PATIENCE, arrived.notified())
        .await
        .unwrap();
    b.client.linear_sign_out(b_id).await.unwrap();
    gossip::ask_members(b.shared()).await;
    release.notify_one();
    assert_eq!(refreshing.await.unwrap(), Err(Problem::NotConnected));
    assert_eq!(accounts::all(a.shared()).len(), 0);
}

#[tokio::test]
async fn a_legacy_account_uses_and_keeps_this_machines_client_id() {
    let fake = fake().await;
    let a = node(&fake, false).await;
    let id = connect(&a, &fake).await;
    a.shared()
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "UPDATE linear_accounts SET client_id = NULL WHERE id = ?1",
                [id.to_string()],
            )?;
            Ok(())
        })
        .unwrap();
    expire(&a, id);
    tokens::access(a.shared(), id).await.unwrap();
    assert_eq!(refresh_requests(&fake), 1);
    assert_eq!(
        accounts::get(a.shared(), id).unwrap().client_id.as_deref(),
        Some(ensemblr_linear::fake::CLIENT_ID)
    );
    assert!(a.shared().fleet.list().members.is_empty());
}

/// Verifies a new authorization waits for credentials outside the exchange.
#[tokio::test]
async fn a_new_authorization_waits_for_credentials_outside_the_exchange() {
    let (fake, a, b, a_id, b_id) = world().await;
    let reader = accounts::credentials(b.shared(), b_id).read_owned().await;
    let old = token(&b, b_id, true).await;
    connect(&a, &fake).await;
    let asked = tokio::time::timeout(PATIENCE, gossip::ask_members(b.shared()))
        .await
        .unwrap();
    assert_eq!(asked.about(&organization()).completed, 0);
    assert_eq!(asked.completed.len(), 1, "only this account waits");
    assert_eq!(token(&b, b_id, true).await, old);
    drop(reader);
    until("the deferred authorization is applied", || async {
        token(&b, b_id, true).await == token(&a, a_id, true).await
    })
    .await;
}

#[tokio::test]
async fn independently_connected_viewers_of_one_organization_keep_the_winners_identity() {
    let fake = fake().await;
    let (a, b) = (node(&fake, false).await, node(&fake, false).await);
    connect(&a, &fake).await;
    fake.seed(Organization {
        id: "org".into(),
        name: "Organization".into(),
        url_key: "org".into(),
        viewer: ("other-person".into(), "Other Person".into()),
        ..Default::default()
    });
    connect(&b, &fake).await;
    pair(&a, &b).await;
    quiet(&[&a, &b]).await;
    for node in [&a, &b] {
        assert_eq!(accounts::all(node.shared())[0].viewer_id, "other-person");
    }
}

/// Verifies a never shared refreshed account survives leaving.
#[tokio::test]
async fn a_never_shared_refreshed_account_survives_leaving() {
    let fake = fake().await;
    let a = node(&fake, false).await;
    let id = connect(&a, &fake).await;
    a.client.fleet_join().await.unwrap();
    stop(&a);
    expire(&a, id);
    tokens::access(a.shared(), id).await.unwrap();
    a.client.fleet_remove(a.key()).await.unwrap();
    assert!(accounts::get(a.shared(), id).is_some());
    assert_ne!(token(&a, id, true).await, "");
}

/// Verifies a joining account beats an old tombstone while credentials are read.
#[tokio::test]
async fn a_joining_account_beats_an_old_tombstone_while_credentials_are_read() {
    let fake = fake().await;
    let a = node(&fake, false).await;
    let id = connect(&a, &fake).await;
    a.client.fleet_join().await.unwrap();
    stop(&a);
    let reader = accounts::credentials(a.shared(), id).read_owned().await;
    let item = FleetItem {
        key: organization(),
        stamp: Stamp {
            revision: 2,
            deleted: true,
            renewal: 0,
            fresh: 0,
            by: a.key(),
        },
        value: None,
    };
    apply(a.shared(), a.key(), vec![item.clone()]).await;
    share_all(a.shared(), a.key()).await;
    assert_eq!(
        super::super::version(a.shared(), &item.key)
            .unwrap()
            .unwrap()
            .revision,
        3
    );
    drop(reader);
    assert!(accounts::get(a.shared(), id).is_some());
}

/// Verifies failed authorization metadata restores both tokens.
#[tokio::test]
async fn failed_authorization_metadata_restores_both_tokens() {
    let (_fake, a, b, _a_id, b_id) = world().await;
    let old_access = token(&b, b_id, false).await;
    let old_refresh = token(&b, b_id, true).await;
    let mut items = everything(&a).await;
    let item = &mut items[0];
    item.stamp.revision += 1;
    if let Some(ItemValue::Linear {
        viewer_id,
        access_token,
        refresh_token,
        ..
    }) = &mut item.value
    {
        *viewer_id = "replacement-viewer".into();
        *access_token = SecretValue::new("replacement-access".into());
        *refresh_token = SecretValue::new("replacement-refresh".into());
    }
    whole_fleet::refuse(&b, "INSERT", "linear_accounts");
    apply(b.shared(), b.key(), items).await;
    assert_eq!(token(&b, b_id, false).await, old_access);
    assert_eq!(token(&b, b_id, true).await, old_refresh);
    let row = accounts::get(b.shared(), b_id).unwrap();
    assert!(
        !row.reconnect,
        "the account that still works stays connected"
    );
}

/// Verifies that a stop between a received pair and its row leaves no account
/// disabled, and that the next exchange completes the receipt.
#[tokio::test]
async fn a_stop_between_a_received_pair_and_its_row_is_repaired_by_the_next_exchange() {
    let (fake, a, b, a_id, b_id) = world().await;
    connect(&a, &fake).await;
    let received = tokens::pair(&a.shared().integrations.keyring, a_id)
        .await
        .unwrap();
    tokens::keep_pair(&b.shared().integrations.keyring, b_id, &received, || Ok(()))
        .await
        .unwrap();
    assert!(tokens::access(b.shared(), b_id).await.is_ok());
    gossip::ask_members(b.shared()).await;
    let version = |node: &Node| super::super::version(node.shared(), &organization()).unwrap();
    assert_eq!(version(&a), version(&b));
    assert_eq!(token(&a, a_id, true).await, token(&b, b_id, true).await);
}

/// Verifies a revision raise during refresh does not discard the rotated pair.
#[tokio::test]
async fn a_revision_raise_during_refresh_does_not_discard_the_rotated_pair() {
    let (fake, a, _b, a_id, _b_id) = world().await;
    expire(&a, a_id);
    let old = token(&a, a_id, true).await;
    let (arrived, release) = fake.pause_refresh();
    let shared = Arc::clone(a.shared());
    let refreshing = tokio::spawn(async move { tokens::access(&shared, a_id).await });
    arrived.notified().await;
    let key = organization();
    let stamp = super::super::version(a.shared(), &key).unwrap().unwrap();
    a.shared()
        .state
        .store()
        .local(|sql| {
            super::super::put(
                sql,
                &key,
                &Stamp {
                    revision: stamp.revision + 1,
                    ..stamp
                },
                Some(&a_id.to_string()),
            )
        })
        .unwrap();
    release.notify_one();
    refreshing.await.unwrap().unwrap();
    assert_ne!(token(&a, a_id, true).await, old);
}

/// Verifies that a first stamp filed during a refresh doesn't discard the
/// rotated pair either.
#[tokio::test]
async fn a_first_raise_during_refresh_does_not_discard_the_rotated_pair() {
    let fake = fake().await;
    let a = node(&fake, false).await;
    let id = connect(&a, &fake).await;
    a.client.fleet_join().await.unwrap();
    stop(&a);
    expire(&a, id);
    let old = token(&a, id, true).await;
    let (arrived, release) = fake.pause_refresh();
    let shared = Arc::clone(a.shared());
    let refreshing = tokio::spawn(async move { tokens::access(&shared, id).await });
    arrived.notified().await;
    share_all(a.shared(), a.key()).await;
    release.notify_one();
    let used = refreshing.await.unwrap().unwrap();
    assert_ne!(token(&a, id, true).await, old);
    assert_eq!(token(&a, id, false).await, used.expose());
}

/// Verifies an interrupted new receipt is not mistaken for an own joining account.
#[tokio::test]
async fn a_tombstone_repairs_an_interrupted_new_authorization() {
    let fake = fake().await;
    let a = node(&fake, false).await;
    connect(&a, &fake).await;
    a.client.fleet_join().await.unwrap();
    stop(&a);
    let b = node(&fake, false).await;
    b.client.fleet_join().await.unwrap();
    stop(&b);
    let items = everything(&a).await;
    let original = items[0].clone();
    b.shared()
        .integrations
        .keyring
        .replace_for_tests(Store::memory_failing(StoreError::Denied));
    apply(b.shared(), b.key(), items).await;
    assert_eq!(accounts::all(b.shared()), []);
    b.shared()
        .integrations
        .keyring
        .replace_for_tests(Store::memory());
    share_all(b.shared(), b.key()).await;
    apply(
        b.shared(),
        b.key(),
        vec![FleetItem {
            stamp: Stamp {
                revision: 3,
                deleted: true,
                ..original.stamp
            },
            value: None,
            ..original
        }],
    )
    .await;
    assert_eq!(accounts::all(b.shared()), []);
}
