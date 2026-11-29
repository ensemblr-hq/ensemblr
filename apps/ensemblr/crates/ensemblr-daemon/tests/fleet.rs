//! The Fleet's Done-when line (phase 19, D5): "Two Machines join through the
//! SSH route and the app reaches both over the Fleet's connection. A caller
//! with an unknown key is dropped at the handshake, a removed Machine is
//! refused, and a third Machine that joins through one member reaches both."
//! (The SSH route is `ensemblr-cli`'s `fleet_over_ssh`; here the Machines
//! meet through two socket clients, as an app that sees both does.)
//!
//! Every Machine is a daemon in its own temporary places, with its key in
//! memory, listening on loopback at port 0. A test that fails here means the
//! Fleet's boundary moved: who may speak to a Machine, and who is cut off.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support modules"
)]
mod fleet_support;
#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use ensemblr_client::fleet;
use ensemblr_core::fleet::{FleetList, MachineKey};
use ensemblr_fleet::{FleetError, MachineSecret};
use ensemblr_protocol::{NewWorkspace, SourceRequest, TunnelAnswer, TunnelFailure};
use fleet_support::{
    CHANNEL, Node, address, app_over_fleet, held_entry, listen_on_loopback, open_tunnel,
    status_over, until,
};
use support::sessions::{Follow, World, fake};
use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;
use tokio::time::timeout;

/// A TCP stream that counts the bytes read from it.
struct Counting {
    inner: TcpStream,
    read: Arc<AtomicUsize>,
}

impl tokio::io::AsyncRead for Counting {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        let before = buf.filled().len();
        let polled = std::pin::Pin::new(&mut self.inner).poll_read(cx, buf);
        self.read
            .fetch_add(buf.filled().len() - before, Ordering::SeqCst);
        polled
    }
}

impl tokio::io::AsyncWrite for Counting {
    fn poll_write(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        std::pin::Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

/// Whether `node`'s list holds `key` as a member.
async fn lists_member(node: &Node, key: MachineKey) -> bool {
    node.client
        .fleet_view()
        .await
        .unwrap()
        .list
        .members
        .contains_key(&key)
}

/// Whether `node`'s list holds a tombstone for `key` and no member by it.
async fn lists_removed(node: &Node, key: MachineKey) -> bool {
    let list = node.client.fleet_view().await.unwrap().list;
    list.removed.contains_key(&key) && !list.members.contains_key(&key)
}

/// What a tunnel from `tunnel` to `key` at `to` answers.
async fn tunnel_answer(
    tunnel: &std::path::Path,
    key: MachineKey,
    to: &ensemblr_core::fleet::FleetMember,
) -> TunnelAnswer {
    open_tunnel(tunnel, key, vec![address(to)]).await.1
}

#[tokio::test(flavor = "multi_thread")]
async fn two_machines_join_and_the_app_reaches_both_over_the_fleets_connection() {
    let a = Node::start().await;
    let b = World::new(fake(50.0), None).await;
    listen_on_loopback(&b.client).await;

    let b_entry = fleet::join(&a.client, &b.client).await.unwrap();
    let a_entry = a.entry().await;

    assert_ne!(a_entry.key, b_entry.key);
    assert_ne!(a_entry.environment, b_entry.environment);
    for client in [&a.client, &b.client] {
        let view = client.fleet_view().await.unwrap();
        let held: Vec<_> = view.list.members.keys().copied().collect();
        assert_eq!(held.len(), 2, "each list holds both Machines");
        assert!(held.contains(&a_entry.key) && held.contains(&b_entry.key));
        assert_eq!(view.listening.len(), 1, "each Machine listens");
    }

    // The app on A reaches B: the Environment that answers is B's own, and
    // a Session's turn runs on it.
    let b_tunnel = b.fixture.places.fleet_tunnel_socket();
    let over = app_over_fleet(&a.tunnel(), &b_entry).await.unwrap();
    assert!(over.route().starts_with("fleet://"), "{}", over.route());
    use ensemblr_client::ClientError;
    use ensemblr_core::config::{patch::ConfigChange, spec::SettingId};
    use ensemblr_protocol::Failure;

    let switch = ConfigChange {
        id: SettingId::AutomaticUpdates,
        value: Some(false.into()),
    };
    assert!(matches!(
        over.patch_config(vec![switch.clone()]).await,
        Err(ClientError::Daemon(Failure::Unsupported))
    ));
    assert!(matches!(
        over.set_automatic_updates(false).await,
        Err(ClientError::Daemon(Failure::Unsupported))
    ));
    assert!(matches!(
        over.restart_update("99.0.0".to_owned(), true).await,
        Err(ClientError::Daemon(Failure::Unsupported))
    ));
    b.client.patch_config(vec![switch]).await.unwrap();

    let status = over.status().await.unwrap();
    assert_eq!(status.environment, b_entry.environment);
    assert_eq!(
        status.environment,
        b.client.status().await.unwrap().environment
    );
    let started = over
        .start_session(b.workspace, "fake/hello".to_owned(), "go")
        .await
        .unwrap();
    let subscription = over.subscribe_session(started.id).await.unwrap();
    let view = subscription.view().clone();
    Follow { subscription, view }.until_idle().await;
    let mut ran_on_b = b.follow(started.id).await;
    ran_on_b.until_idle().await;
    assert!(ran_on_b.kinds().iter().any(|kind| kind.code() == "text"));

    // The app on B reaches A the same way.
    let back = app_over_fleet(&b_tunnel, &a_entry).await.unwrap();
    assert_eq!(
        back.status().await.unwrap().environment,
        a_entry.environment
    );

    b.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_another_machine_asked_for_says_so_to_every_client() {
    let a = Node::start().await;
    let b = World::new(fake(50.0), None).await;
    listen_on_loopback(&b.client).await;
    let b_entry = fleet::join(&a.client, &b.client).await.unwrap();
    let project = b.client.list_workspaces(None, false).await.unwrap()[0].project;
    let new = || NewWorkspace {
        id: None,
        project,
        source: SourceRequest::DefaultBranch,
        base: None,
        name: None,
        prompt: None,
    };

    // A's app asks B's Environment over the Fleet; B's own app is a client
    // of its socket. The Workspace B tells it of is marked as asked from
    // another Machine, so B's app can leave its user where they are.
    let over = app_over_fleet(&a.tunnel(), &b_entry).await.unwrap();
    let from_afar = over.create_workspace(new()).await.unwrap().summary;
    let from_here = b.client.create_workspace(new()).await.unwrap().summary;
    assert!(from_afar.asked_from_another_machine, "asked over the Fleet");
    assert!(!from_here.asked_from_another_machine, "asked on B's socket");

    let heard = b.client.subscribe_workspaces().await.unwrap();
    let marked = |id| {
        heard
            .workspaces()
            .iter()
            .find(|summary| summary.id == id)
            .map(|summary| summary.asked_from_another_machine)
    };
    assert_eq!(marked(from_afar.id), Some(true));
    assert_eq!(marked(from_here.id), Some(false));
    assert_eq!(marked(b.workspace), Some(false), "the one it started with");

    b.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_caller_with_an_unknown_key_is_dropped_at_the_handshake_and_a_listed_one_is_served() {
    let a = Node::start().await;
    let b = Node::start().await;
    fleet::join(&a.client, &b.client).await.unwrap();
    let b_entry = b.entry().await;
    let stranger = MachineSecret::generate().unwrap();

    // The stranger knows B's key and address, and is on nobody's list.
    let read = Arc::new(AtomicUsize::new(0));
    let stream = Counting {
        inner: TcpStream::connect(address(&b_entry)).await.unwrap(),
        read: Arc::clone(&read),
    };
    let refused = ensemblr_fleet::connect(stream, &stranger, &b_entry.key, CHANNEL).await;

    assert!(matches!(refused, Err(FleetError::Closed)), "{refused:?}");
    assert_eq!(
        read.load(Ordering::SeqCst),
        0,
        "the dropped caller was answered"
    );

    // The same caller, once B lists its key, is served: the refusal above is
    // the list's doing, not the fixture's.
    let mut list = b.client.fleet_view().await.unwrap().list;
    list.members
        .insert(stranger.public(), held_entry(&stranger, b_entry.key));
    b.client.fleet_merge(list).await.unwrap();
    let tcp = TcpStream::connect(address(&b_entry)).await.unwrap();
    let stream = ensemblr_fleet::connect(tcp, &stranger, &b_entry.key, CHANNEL)
        .await
        .unwrap();
    let (mut reader, mut writer) = stream.into_split();
    let status = status_over(&mut reader, &mut writer).await;
    assert_eq!(status.environment, b_entry.environment);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_third_machine_that_joins_through_one_member_reaches_both() {
    let a = Node::start().await;
    let b = Node::start().await;
    let c = Node::start().await;
    fleet::join(&a.client, &b.client).await.unwrap();
    let (a_entry, b_entry) = (a.entry().await, b.entry().await);

    // C joins through B alone: nothing in this test asks A.
    let joined = fleet::join(&c.client, &b.client).await.unwrap();
    let c_entry = c.entry().await;
    assert_eq!(joined.key, b_entry.key, "join answers the other's entry");

    // B passes the list on, so A learns C without a request of the test's.
    until("A lists C", || lists_member(&a, c_entry.key)).await;
    let c_view = c.client.fleet_view().await.unwrap();
    assert!(c_view.list.members.contains_key(&a_entry.key));
    assert!(c_view.list.members.contains_key(&b_entry.key));

    // C reaches A and B; A reaches C.
    let a_entry_seen_by_c = c_view.list.members[&a_entry.key].clone();
    let c_entry_seen_by_a = a.client.fleet_view().await.unwrap().list.members[&c_entry.key].clone();
    let to_a = app_over_fleet(&c.tunnel(), &a_entry_seen_by_c)
        .await
        .unwrap();
    assert_eq!(
        to_a.status().await.unwrap().environment,
        a_entry.environment
    );
    let to_b = app_over_fleet(&c.tunnel(), &b_entry).await.unwrap();
    assert_eq!(
        to_b.status().await.unwrap().environment,
        b_entry.environment
    );
    let to_c = app_over_fleet(&a.tunnel(), &c_entry_seen_by_a)
        .await
        .unwrap();
    assert_eq!(
        to_c.status().await.unwrap().environment,
        c_entry.environment
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_machine_leaves_the_fleet_and_loses_its_open_connections() {
    let a = Node::start().await;
    let b = Node::start().await;
    let c = Node::start().await;
    fleet::join(&a.client, &b.client).await.unwrap();
    let b_entry = b.entry().await;
    fleet::join(&c.client, &b.client).await.unwrap();
    let c_entry = c.entry().await;
    until("A lists C", || lists_member(&a, c_entry.key)).await;

    // C holds a Fleet connection open to B.
    let (mut held, answer) = open_tunnel(&c.tunnel(), b_entry.key, vec![address(&b_entry)]).await;
    assert!(matches!(answer, TunnelAnswer::Open { .. }), "{answer:?}");
    let (mut reader, mut writer) = held.split();
    status_over(&mut reader, &mut writer).await;

    // Only A is asked to remove C; B and C find out from A.
    fleet::remove(&[&a.client], c_entry.key).await.unwrap();

    until("B drops C", || lists_removed(&b, c_entry.key)).await;
    let mut rest = Vec::new();
    let ended = timeout(Duration::from_secs(5), reader.read_to_end(&mut rest)).await;
    assert!(ended.is_ok(), "C's open connection to B stayed open");
    // C's own daemon heard it and left: no key, no entry, not listening.
    until("C leaves", || async {
        let view = c.client.fleet_view().await.unwrap();
        view.me.is_none() && view.listening.is_empty() && view.list == FleetList::default()
    })
    .await;
    let (_, from_c) = open_tunnel(&c.tunnel(), b_entry.key, vec![address(&b_entry)]).await;
    assert_eq!(
        from_c,
        TunnelAnswer::Failed {
            failure: TunnelFailure::NotJoined
        }
    );
    // Both members that are left keep C refused and listed as removed.
    assert!(lists_removed(&a, c_entry.key).await);
    assert!(lists_removed(&b, c_entry.key).await);
    assert!(lists_member(&a, b_entry.key).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_key_is_refused_by_every_member_even_when_a_stale_list_brings_it_back() {
    let a = Node::start().await;
    let b = Node::start().await;
    fleet::join(&a.client, &b.client).await.unwrap();
    let (a_entry, b_entry) = (a.entry().await, b.entry().await);

    // A key this test holds becomes a member of the Fleet, and is served.
    let secret = MachineSecret::generate().unwrap();
    let mut list = a.client.fleet_view().await.unwrap().list;
    list.members
        .insert(secret.public(), held_entry(&secret, a_entry.key));
    let before_removal = list.clone();
    a.client.fleet_merge(list).await.unwrap();
    until("B lists it", || lists_member(&b, secret.public())).await;
    let tcp = TcpStream::connect(address(&b_entry)).await.unwrap();
    let live = ensemblr_fleet::connect(tcp, &secret, &b_entry.key, CHANNEL)
        .await
        .unwrap();
    let (mut reader, mut writer) = live.into_split();
    status_over(&mut reader, &mut writer).await;

    // Only A is told to remove it; B finds out from A.
    fleet::remove(&[&a.client], secret.public()).await.unwrap();

    let mut rest = Vec::new();
    let ended = timeout(Duration::from_secs(5), reader.read_to_end(&mut rest)).await;
    assert!(ended.is_ok(), "the removed key's connection stayed open");
    // A list from before the removal, merged in, doesn't bring it back.
    a.client.fleet_merge(before_removal.clone()).await.unwrap();
    b.client.fleet_merge(before_removal).await.unwrap();
    for entry in [&a_entry, &b_entry] {
        let tcp = TcpStream::connect(address(entry)).await.unwrap();
        let refused = ensemblr_fleet::connect(tcp, &secret, &entry.key, CHANNEL).await;
        assert!(
            matches!(refused, Err(FleetError::Closed)),
            "{}: {refused:?}",
            entry.name
        );
    }
    assert!(lists_removed(&a, secret.public()).await);
    assert!(lists_removed(&b, secret.public()).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_that_joins_again_has_a_new_key_and_the_old_one_stays_out() {
    let a = Node::start().await;
    let b = Node::start().await;
    let c = Node::start().await;
    fleet::join(&a.client, &b.client).await.unwrap();
    let (a_entry, b_entry) = (a.entry().await, b.entry().await);
    fleet::join(&c.client, &b.client).await.unwrap();
    let first = c.entry().await;
    until("A lists C", || lists_member(&a, first.key)).await;
    fleet::remove(&[&a.client], first.key).await.unwrap();
    until("C leaves", || async {
        c.client.fleet_view().await.unwrap().me.is_none()
    })
    .await;

    fleet::join(&c.client, &b.client).await.unwrap();
    let second = c.entry().await;

    assert_ne!(second.key, first.key, "joining again makes a new key");
    until("A lists the new key", || lists_member(&a, second.key)).await;
    for node in [&a, &b] {
        let list = node.client.fleet_view().await.unwrap().list;
        assert!(list.removed.contains_key(&first.key));
        assert!(!list.members.contains_key(&first.key));
        assert!(list.members.contains_key(&second.key));
    }
    // The new key is served and the old one is refused, everywhere.
    let over = app_over_fleet(&c.tunnel(), &b_entry).await.unwrap();
    assert_eq!(
        over.status().await.unwrap().environment,
        b_entry.environment
    );
    let a_seen_by_c = c.client.fleet_view().await.unwrap().list.members[&a_entry.key].clone();
    let to_a = tunnel_answer(&c.tunnel(), a_entry.key, &a_seen_by_c).await;
    assert!(matches!(to_a, TunnelAnswer::Open { .. }), "{to_a:?}");
}
