//! The Fleet between daemons (phase 19, D2): a Machine that finds itself
//! removed deletes its key, and a changed list is passed on once. Every
//! daemon listens on loopback at port 0, its secrets in memory.

use std::future::Future;
use std::net::{Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};

use ensemblr_client::Client;
use ensemblr_core::fleet::{Listen, ListenSetting};
use ensemblr_core::paths::Places;
use tempfile::TempDir;
use tokio::net::TcpStream;

use super::key;
use crate::config::Config;
use crate::daemon::Daemon;

struct Node {
    daemon: Daemon,
    client: Client,
    _top: TempDir,
}

async fn node() -> Node {
    let top = tempfile::tempdir().unwrap();
    let config = Config {
        harnesses: false,
        ..Config::new(Places::under(&top.path().join("dirs")))
    };
    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "fleet-test")
        .await
        .unwrap();
    client
        .fleet_set_listen(ListenSetting {
            mode: Listen::Addresses(vec![Ipv4Addr::LOCALHOST.into()]),
            port: Some(0),
        })
        .await
        .unwrap();
    Node {
        daemon,
        client,
        _top: top,
    }
}

/// Both join and each takes the other's list, as an app does.
async fn pair(a: &Node, b: &Node) {
    a.client.fleet_join().await.unwrap();
    b.client.fleet_join().await.unwrap();
    let from_a = a.client.fleet_view().await.unwrap().list;
    let from_b = b.client.fleet_view().await.unwrap().list;
    a.client.fleet_merge(from_b).await.unwrap();
    b.client.fleet_merge(from_a).await.unwrap();
}

/// Polls `check` for up to 5 s.
async fn until<F, Fut>(what: &str, mut check: F)
where
    F: FnMut() -> Fut,
    Fut: Future<Output = bool>,
{
    let start = Instant::now();
    while !check().await {
        assert!(start.elapsed() < Duration::from_secs(5), "{what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Waits until neither daemon has passed anything on for a while.
async fn quiet(a: &Node, b: &Node) {
    let counts = || {
        (
            a.daemon.shared().fleet.passed_on(),
            b.daemon.shared().fleet.passed_on(),
        )
    };
    loop {
        let before = counts();
        tokio::time::sleep(Duration::from_millis(1500)).await;
        if counts() == before {
            return;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_that_finds_itself_removed_deletes_its_key_and_stops_listening() {
    let (a, b) = (node().await, node().await);
    pair(&a, &b).await;
    let old = b.client.fleet_view().await.unwrap().me.unwrap();
    let address = SocketAddr::new(old.addresses[0], old.port);
    assert!(key::held(b.daemon.shared()).await.is_some());
    TcpStream::connect(address).await.unwrap();

    a.client.fleet_remove(old.key).await.unwrap();

    until("B never learned it was removed", || async {
        b.client.fleet_view().await.unwrap().me.is_none()
    })
    .await;
    let view = b.client.fleet_view().await.unwrap();
    assert!(view.list.members.is_empty() && view.listening.is_empty());
    assert!(key::held(b.daemon.shared()).await.is_none());
    assert!(TcpStream::connect(address).await.is_err());

    // Joining again makes a new key; the old one stays refused.
    let again = b.client.fleet_join().await.unwrap();
    assert_ne!(again.key, old.key);
    assert!(
        a.client
            .fleet_view()
            .await
            .unwrap()
            .list
            .removed
            .contains_key(&old.key)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_changed_list_is_passed_on_once_and_an_unchanged_one_is_not() {
    let (a, b) = (node().await, node().await);
    pair(&a, &b).await;
    quiet(&a, &b).await;
    let (sent_a, sent_b) = (
        a.daemon.shared().fleet.passed_on(),
        b.daemon.shared().fleet.passed_on(),
    );
    let key = a.client.fleet_view().await.unwrap().me.unwrap().key;

    a.client
        .fleet_set_hostnames(vec!["a.example.test".to_owned()])
        .await
        .unwrap();

    until("B never heard of A's hostname", || async {
        b.client.fleet_view().await.unwrap().list.members[&key].hostnames
            == ["a.example.test".to_owned()]
    })
    .await;
    quiet(&a, &b).await;
    // A told B; B's list changed, so it told A; A's didn't, so it stopped.
    assert_eq!(a.daemon.shared().fleet.passed_on(), sent_a + 1);
    assert_eq!(b.daemon.shared().fleet.passed_on(), sent_b + 1);

    let list = a.client.fleet_view().await.unwrap().list;
    a.client.fleet_merge(list).await.unwrap();
    quiet(&a, &b).await;
    assert_eq!(a.daemon.shared().fleet.passed_on(), sent_a + 1);
    assert_eq!(b.daemon.shared().fleet.passed_on(), sent_b + 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn revocation_survives_its_own_connection_closing_while_the_keyring_is_blocked() {
    let (a, b) = (node().await, node().await);
    pair(&a, &b).await;
    quiet(&a, &b).await;
    let shared = std::sync::Arc::clone(b.daemon.shared());
    let old = b.client.fleet_view().await.unwrap().me.unwrap();
    let barrier = shared.integrations.keyring.change_barrier().await;
    a.client.fleet_remove(old.key).await.unwrap();
    until("revocation never reached the keyring barrier", || async {
        shared.fleet.secret().is_none()
    })
    .await;
    // Let the aborted connection drop its request JoinSet before unblocking cleanup.
    tokio::task::yield_now().await;
    drop(barrier);
    until(
        "revocation was cancelled before durable cleanup",
        || async {
            super::store::load(&shared.state)
                .unwrap()
                .0
                .members
                .is_empty()
        },
    )
    .await;
    assert!(key::held(&shared).await.is_none());
    b.daemon.shutdown().await;
    let restarted = Daemon::start(shared.config.clone()).await.unwrap();
    let client = Client::connect(restarted.socket(), "revocation-restart")
        .await
        .unwrap();
    let view = client.fleet_view().await.unwrap();
    assert!(view.me.is_none() && view.list.members.is_empty() && view.listening.is_empty());
    assert_ne!(client.fleet_join().await.unwrap().key, old.key);
    restarted.shutdown().await;
    a.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subscriber_hears_of_a_change_gossip_made_to_its_daemons_list() {
    use ensemblr_client::WorkspacesEvent;

    let (a, b) = (node().await, node().await);
    pair(&a, &b).await;
    quiet(&a, &b).await;
    let mut subscription = b.client.subscribe_workspaces().await.unwrap();

    // Nothing B's app asked for: A's change reaches B by gossip.
    a.client
        .fleet_set_hostnames(vec!["a.example.test".to_owned()])
        .await
        .unwrap();

    let heard = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Ok(WorkspacesEvent::FleetChanged) = subscription.next().await {
                return;
            }
        }
    })
    .await;
    assert!(
        heard.is_ok(),
        "B's subscriber never heard the Fleet changed"
    );
}
