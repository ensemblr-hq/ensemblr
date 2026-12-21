//! Linear's shared authorization against the loopback fake and memory keyrings.

use super::*;
use crate::integrations::linear::{accounts, problem::Problem, tokens};
use ensemblr_core::integrations::LinearAccountId;
use ensemblr_linear::fake::{Failure as LinearFailure, FakeLinear, Organization};

/// Starts `fake`'s Machine, with `other_client` selecting a different local client.
async fn node(fake: &FakeLinear, other_client: bool) -> Node {
    let mut endpoints = fake.endpoints();
    if other_client {
        endpoints.client_id = Some("another-client".into());
    }
    Node::configured(|config| config.integrations.linear = Some(endpoints)).await
}

/// Seeds one organization in a new loopback fake and returns it.
async fn fake() -> FakeLinear {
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
async fn connect(node: &Node, fake: &FakeLinear) -> LinearAccountId {
    crate::integrations::linear::tests::sign_in(node.shared(), fake, "org").await
}

/// Stops a node's periodic gossip, leaving explicit exchanges available.
fn stop(node: &Node) {
    lock(&node.shared().fleet.tasks)[0].abort();
    node.shared().fleet.gossip.clear();
}

/// Two members holding one authorization, with background gossip stopped.
async fn world() -> (FakeLinear, Node, Node, LinearAccountId, LinearAccountId) {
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
fn expire(node: &Node, id: LinearAccountId) {
    accounts::set_expiry(node.shared(), id, 0).unwrap();
}

/// The stored access or refresh token for `id` on `node`.
async fn token(node: &Node, id: LinearAccountId, refresh: bool) -> String {
    let key = if refresh {
        keys::linear_refresh(id)
    } else {
        keys::linear_access(id)
    };
    node.shared()
        .integrations
        .keyring
        .get(&key)
        .await
        .unwrap()
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned()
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
    let key = ItemKey::Linear {
        organization: "org".into(),
    };
    let stamp = super::super::version(a.shared(), &key).unwrap().unwrap();
    assert_eq!((stamp.revision, stamp.renewal), (1, 1));
}

#[tokio::test]
async fn two_members_refreshing_at_once_end_with_one_pair() {
    let (fake, a, b, a_id, b_id) = world().await;
    expire(&a, a_id);
    expire(&b, b_id);
    let (one, two) = tokio::time::timeout(Duration::from_secs(3), async {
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
    let result = tokio::time::timeout(Duration::from_secs(3), async {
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

#[tokio::test]
async fn a_refused_refresh_waits_while_a_member_is_off_and_asks_linear_nothing_more() {
    let (fake, a, b, a_id, _b_id) = world().await;
    b.listen(Listen::Off).await;
    fake.fail("org", LinearFailure::Auth);
    expire(&a, a_id);
    assert_eq!(
        tokens::access(a.shared(), a_id).await,
        Err(Problem::WaitingForFleet)
    );
    let requests = fake.requests().len();
    assert_eq!(
        tokens::access(a.shared(), a_id).await,
        Err(Problem::WaitingForFleet)
    );
    assert_eq!(fake.requests().len(), requests);
    assert!(accounts::get(a.shared(), a_id).unwrap().waiting);
}

#[tokio::test]
async fn a_waiting_account_works_again_when_a_newer_pair_arrives() {
    let (fake, a, b, a_id, b_id) = world().await;
    b.listen(Listen::Off).await;
    fake.fail("org", LinearFailure::Auth);
    expire(&a, a_id);
    assert_eq!(
        tokens::access(a.shared(), a_id).await,
        Err(Problem::WaitingForFleet)
    );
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
    let (fake, a, b, a_id, _b_id) = world().await;
    b.listen(Listen::Off).await;
    fake.fail("org", LinearFailure::Auth);
    expire(&a, a_id);
    assert_eq!(
        tokens::access(a.shared(), a_id).await,
        Err(Problem::WaitingForFleet)
    );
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
    tokio::time::timeout(Duration::from_secs(3), arrived.notified())
        .await
        .unwrap();
    a.client.fleet_remove(a.key()).await.unwrap();
    release.notify_one();
    assert_eq!(refreshing.await.unwrap(), Err(Problem::NotConnected));
    assert_eq!(accounts::all(a.shared()).len(), 0);
    assert!(
        a.shared()
            .integrations
            .keyring
            .get(&keys::linear_access(a_id))
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        a.shared()
            .integrations
            .keyring
            .get(&keys::linear_refresh(a_id))
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(accounts::all(b.shared()).len(), 1);
}

#[tokio::test]
async fn a_refresh_never_raises_revision_or_restores_a_disconnect() {
    let (fake, a, b, a_id, b_id) = world().await;
    expire(&a, a_id);
    let (arrived, release) = fake.pause_refresh();
    let shared = Arc::clone(a.shared());
    let refreshing = tokio::spawn(async move { tokens::access(&shared, a_id).await });
    tokio::time::timeout(Duration::from_secs(3), arrived.notified())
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

#[tokio::test]
async fn a_new_authorization_waits_for_credentials_outside_the_exchange() {
    let (fake, a, b, a_id, b_id) = world().await;
    let reader = accounts::credentials(b.shared(), b_id).read_owned().await;
    let old = token(&b, b_id, true).await;
    connect(&a, &fake).await;
    let asked = tokio::time::timeout(Duration::from_secs(3), gossip::ask_members(b.shared()))
        .await
        .unwrap();
    assert_eq!(asked.completed, 1);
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
