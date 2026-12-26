//! The Fleet between daemons (phase 19, D2): a Machine that finds itself
//! removed deletes its key, and a changed list is passed on once. Every
//! daemon listens on loopback at port 0, its secrets in memory.

use std::future::Future;
use std::net::{Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};

use ensemblr_client::Client;
use ensemblr_core::EnvironmentId;
use ensemblr_core::fleet::automations;
use ensemblr_core::fleet::{FleetList, FleetMember, Listen, ListenSetting, MachineKey, Removal};
use ensemblr_core::paths::Places;
use ensemblr_fleet::MachineSecret;
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{Hello, HelloReply};
use ensemblr_protocol::{ClientFrame, FleetRequest, Request, RequestId};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;
use tokio::time::timeout;

use super::accept::CONNECTIONS_PER_PEER;
use super::sources::HANDSHAKES_PER_SOURCE;
use super::{HANDSHAKES_AT_ONCE, key};
use crate::PATIENCE;
use crate::config::Config;
use crate::daemon::Daemon;
use crate::git::read::tests::git;
use crate::state::lock;

/// A Machine: a daemon of its own and a client of its socket.
pub(crate) struct Node {
    pub(crate) daemon: Daemon,
    pub(crate) client: Client,
    pub(crate) places: Places,
    pub(super) _top: TempDir,
}

impl Node {
    /// Its daemon's state.
    pub(crate) fn shared(&self) -> &std::sync::Arc<crate::shared::Shared> {
        self.daemon.shared()
    }

    /// Opens a new checkout as a Project, with `origin` when given one.
    pub(crate) async fn project(
        &self,
        origin: Option<&str>,
    ) -> (ensemblr_core::ProjectId, std::path::PathBuf) {
        let root = self.places.data_dir.join(uuid::Uuid::now_v7().to_string());
        std::fs::create_dir_all(&root).unwrap();
        git(&root, &["init", "--quiet", "--initial-branch", "main"]);
        git(
            &root,
            &["commit", "--quiet", "--allow-empty", "-m", "start"],
        );
        if let Some(origin) = origin {
            git(&root, &["remote", "add", "origin", origin]);
        }
        (self.client.add_project(&root).await.unwrap().id, root)
    }
}

/// A daemon on a loopback port of its own, and a client of it.
async fn node() -> Node {
    node_with(|_| {}).await
}

/// [`node`], its daemon's configuration as `tweak` leaves it.
pub(crate) async fn node_with(tweak: impl FnOnce(&mut Config)) -> Node {
    let top = tempfile::tempdir().unwrap();
    let places = Places::under(&top.path().join("dirs"));
    let mut config = Config {
        harnesses: false,
        issue_choices_wait: PATIENCE,
        ..Config::new(places.clone()).without_file_watching()
    };
    tweak(&mut config);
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
        places,
        _top: top,
    }
}

/// Both join and each takes the other's list, as an app does.
pub(super) async fn pair(a: &Node, b: &Node) {
    a.client.fleet_join().await.unwrap();
    b.client.fleet_join().await.unwrap();
    let from_a = a.client.fleet_view().await.unwrap().list;
    let from_b = b.client.fleet_view().await.unwrap().list;
    a.client.fleet_merge(from_b).await.unwrap();
    b.client.fleet_merge(from_a).await.unwrap();
}

/// Polls `check` until it holds, for [`PATIENCE`]; panics naming `what`.
pub(crate) async fn until<F, Fut>(what: &str, mut check: F)
where
    F: FnMut() -> Fut,
    Fut: Future<Output = bool>,
{
    let start = Instant::now();
    while !check().await {
        assert!(start.elapsed() < PATIENCE, "{what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Waits until none of `daemons` has a change left to pass on or a pass under
/// way: seen twice over, so a change one passed to another in between counts.
pub(crate) async fn quiet(daemons: &[&Daemon]) {
    let settled = || -> Option<Vec<u64>> {
        daemons
            .iter()
            .map(|daemon| {
                let fleet = &daemon.shared().fleet;
                fleet.gossip.settled(fleet.secret().is_some())
            })
            .collect()
    };
    let mut before = None;
    until("the Fleet never settled", || {
        let now = settled();
        let still = now.is_some() && now == before;
        before = now;
        std::future::ready(still)
    })
    .await;
}

/// The next daemon finishes a leave the last one was killed in, though the key
/// is gone, and nothing it had turned on is on.
#[tokio::test(flavor = "multi_thread")]
async fn a_daemon_killed_while_leaving_finishes_at_its_next_start() {
    let top = tempfile::tempdir().unwrap();
    let config = || Config {
        harnesses: false,
        ..Config::new(Places::under(&top.path().join("dirs"))).without_file_watching()
    };
    let first = Daemon::start(config()).await.unwrap();
    let client = Client::connect(first.socket(), "fleet-test").await.unwrap();
    let me = client.fleet_join().await.unwrap().key;
    let shared = first.shared();
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "INSERT INTO automation_enabled (project, automation, fingerprint, enabled_at)
                 VALUES ('p', 'nightly', x'00', 1)",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    let removed = ensemblr_fleet::remove(&shared.fleet.list(), me, me);
    drop(super::items::forget(shared, &removed).await.unwrap());
    first.shutdown().await;

    let next = Daemon::start(config()).await.unwrap();

    let client = Client::connect(next.socket(), "fleet-test").await.unwrap();
    let host = client.automation_host().await.unwrap();
    assert!(!host.fleet && host.held.is_none(), "{host:?}");
    assert!(!crate::automation::store::any_enabled(&next.shared().state.store()).unwrap());
    client.fleet_join().await.unwrap();
    assert!(client.automation_host().await.unwrap().fleet);
    next.shutdown().await;
}

/// A Fleet task blocked in a synchronous store operation cannot delay shutdown indefinitely.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fleet_stop_bounds_its_task_joins() {
    let node = node().await;
    let shared = std::sync::Arc::clone(node.daemon.shared());
    let (entered, started) = tokio::sync::oneshot::channel();
    let (release, blocked) = std::sync::mpsc::channel::<()>();
    let task = tokio::spawn(async move {
        let _store = shared.state.store();
        entered.send(()).unwrap();
        let _ = blocked.recv();
    });
    lock(&node.daemon.shared().fleet.tasks).push(task);
    started.await.unwrap();
    let stopped = timeout(
        PATIENCE,
        crate::fleet::stop(node.daemon.shared(), Duration::from_millis(25)),
    )
    .await;
    drop(release);
    assert!(stopped.is_ok());
    node.daemon.shutdown().await;
}

/// A join or settings change cannot bind after the Fleet's listeners stop.
#[tokio::test(flavor = "multi_thread")]
async fn a_fleet_that_is_stopping_cannot_bind_again() {
    let node = node().await;
    crate::fleet::stop(node.daemon.shared(), Duration::from_secs(1)).await;
    node.client.fleet_join().await.unwrap();
    assert_eq!(
        node.client.fleet_view().await.unwrap().listening,
        Vec::<SocketAddr>::new()
    );

    node.client
        .fleet_set_listen(ListenSetting {
            mode: Listen::Addresses(vec![Ipv4Addr::LOCALHOST.into()]),
            port: Some(0),
        })
        .await
        .unwrap();
    assert_eq!(
        node.client.fleet_view().await.unwrap().listening,
        Vec::<SocketAddr>::new()
    );
    node.daemon.shutdown().await;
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
    until("B kept listening after it was removed", || async {
        TcpStream::connect(address).await.is_err()
    })
    .await;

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
    quiet(&[&a.daemon, &b.daemon]).await;
    let (sent_a, sent_b) = (
        a.daemon.shared().fleet.gossip.sent(),
        b.daemon.shared().fleet.gossip.sent(),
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
    quiet(&[&a.daemon, &b.daemon]).await;
    assert_eq!(a.daemon.shared().fleet.gossip.sent(), sent_a + 1);
    assert_eq!(b.daemon.shared().fleet.gossip.sent(), sent_b + 1);

    let list = a.client.fleet_view().await.unwrap().list;
    a.client.fleet_merge(list).await.unwrap();
    quiet(&[&a.daemon, &b.daemon]).await;
    assert_eq!(a.daemon.shared().fleet.gossip.sent(), sent_a + 1);
    assert_eq!(b.daemon.shared().fleet.gossip.sent(), sent_b + 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_member_that_couldnt_be_told_stays_pending_for_another_try() {
    let (a, b) = (node().await, node().await);
    pair(&a, &b).await;
    quiet(&[&a.daemon, &b.daemon]).await;
    b.daemon.shutdown().await;

    a.client
        .fleet_set_hostnames(vec!["a.example.test".to_owned()])
        .await
        .unwrap();

    // The pass fails to reach B, which is put back instead of forgotten.
    quiet(&[&a.daemon]).await;
    assert_eq!(a.daemon.shared().fleet.gossip.pending_len(), 1);
    a.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_resumed_machine_tells_every_member_its_stored_list_again() {
    let (a, b) = (node().await, node().await);
    pair(&a, &b).await;
    // A keeps its port across the rebind, so its own entry doesn't change.
    let port = a.client.fleet_view().await.unwrap().me.unwrap().port;
    a.client
        .fleet_set_listen(ListenSetting {
            mode: Listen::Addresses(vec![Ipv4Addr::LOCALHOST.into()]),
            port: Some(port),
        })
        .await
        .unwrap();
    quiet(&[&a.daemon, &b.daemon]).await;
    b.daemon.shutdown().await;

    // As at start: the list is unchanged, yet B must hear it again, since
    // whatever was waiting for B went with the daemon that stopped.
    super::requests::resume(a.daemon.shared()).await;

    quiet(&[&a.daemon]).await;
    assert_eq!(a.daemon.shared().fleet.gossip.pending_len(), 1);
    a.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn revocation_survives_its_own_connection_closing_while_the_keyring_is_blocked() {
    let (a, b) = (node().await, node().await);
    pair(&a, &b).await;
    quiet(&[&a.daemon, &b.daemon]).await;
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
    let config = shared.config.clone();
    drop(shared);
    b.daemon.shutdown().await;
    let restarted = Daemon::start(config).await.unwrap();
    let client = Client::connect(restarted.socket(), "revocation-restart")
        .await
        .unwrap();
    let view = client.fleet_view().await.unwrap();
    assert!(view.me.is_none() && view.list.members.is_empty() && view.listening.is_empty());
    assert_ne!(client.fleet_join().await.unwrap().key, old.key);
    restarted.shutdown().await;
    a.daemon.shutdown().await;
}

/// The daemon asked such a member for its items on a task of its own, which
/// kept the daemon's locks until the exchange timed out.
#[tokio::test(flavor = "multi_thread")]
async fn a_member_that_never_answers_doesnt_keep_a_stopped_daemons_locks() {
    let a = node().await;
    let mut member = a.client.fleet_join().await.unwrap();
    let silent = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    member.key = MachineSecret::generate().unwrap().public();
    member.port = silent.local_addr().unwrap().port();
    let mut list = a.client.fleet_view().await.unwrap().list;
    list.members.insert(member.key, member);
    a.client.fleet_merge(list).await.unwrap();
    let _passed_on = silent.accept().await.unwrap();
    let shared = std::sync::Arc::clone(a.daemon.shared());
    let asking = tokio::spawn(async move { super::ask_members(&shared).await });
    let _asked = silent.accept().await.unwrap();
    asking.abort();
    assert!(asking.await.is_err(), "the member answered");
    let config = a.daemon.shared().config.clone();

    a.daemon.shutdown().await;

    Daemon::start(config).await.unwrap().shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subscriber_hears_of_a_change_gossip_made_to_its_daemons_list() {
    use ensemblr_client::WorkspacesEvent;

    let (a, b) = (node().await, node().await);
    pair(&a, &b).await;
    quiet(&[&a.daemon, &b.daemon]).await;
    let mut subscription = b.client.subscribe_workspaces().await.unwrap();

    // Nothing B's app asked for: A's change reaches B by gossip.
    a.client
        .fleet_set_hostnames(vec!["a.example.test".to_owned()])
        .await
        .unwrap();

    let heard = timeout(PATIENCE, async {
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

/// Sends `node` one `Merge` of `list` as the member with `secret`, and hangs up
/// without reading the answer.
async fn merge_and_hang_up(node: &Node, secret: &MachineSecret, list: &FleetList) {
    let theirs = node.client.fleet_view().await.unwrap().me.unwrap().key;
    let tcp = TcpStream::connect(address(node).await).await.unwrap();
    let channel = node.daemon.shared().config.product.channel;
    let stream = ensemblr_fleet::connect(tcp, secret, &theirs, channel)
        .await
        .unwrap();
    let (mut reader, mut writer) = stream.into_split();
    write_message(&mut writer, &Hello::new("fleet-test"))
        .await
        .unwrap();
    let welcome: Option<HelloReply> = read_message(&mut reader).await.unwrap();
    assert!(matches!(welcome, Some(HelloReply::Welcome { .. })));
    let frame = ClientFrame {
        id: RequestId(1),
        request: Request::Fleet(FleetRequest::Merge { list: list.clone() }),
    };
    write_message(&mut writer, &frame).await.unwrap();
}

/// The move is stored though its sender never heard so, and the same message
/// again, older than what this Machine wrote since, takes nothing back.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_whose_sender_hung_up_is_taken_in_once() {
    let node = node().await;
    let me = node.client.fleet_join().await.unwrap();
    let secret = MachineSecret::generate().unwrap();
    let sender = secret.public();
    let mut list = node.client.fleet_view().await.unwrap().list;
    let entry = FleetMember {
        key: sender,
        environment: EnvironmentId::from_uuid(uuid::Uuid::now_v7()),
        addresses: Vec::new(),
        ..me.clone()
    };
    list.members.insert(sender, entry);
    let list = node.client.fleet_merge(list).await.unwrap().list;
    let moved = automations::select(&list, sender, sender);

    merge_and_hang_up(&node, &secret, &moved).await;
    let stopped = |list: &FleetList| {
        let duty = list.automations.get(me.key);
        duty.is_some_and(|duty| duty.stopped == Some(duty.picked))
    };
    until("it never took the move in and stopped", || async {
        let list = node.client.fleet_view().await.unwrap().list;
        automations::selected(&list) == Some(sender) && stopped(&list)
    })
    .await;
    let settled = node.client.fleet_view().await.unwrap().list;
    merge_and_hang_up(&node, &secret, &moved).await;
    let mut newer = moved.clone();
    let mark = MachineKey([7; 32]);
    newer.removed.insert(
        mark,
        Removal {
            key: mark,
            removed_by: sender,
        },
    );
    merge_and_hang_up(&node, &secret, &newer).await;
    until("it never took the last list in", || async {
        let list = node.client.fleet_view().await.unwrap().list;
        list.removed.contains_key(&mark)
    })
    .await;

    let list = node.client.fleet_view().await.unwrap().list;
    assert_eq!(list.automations, settled.automations);
    assert_eq!(
        node.client.automation_host().await.unwrap().held,
        Some(automations::Held::Elsewhere { machine: sender })
    );
    node.daemon.shutdown().await;
}

/// Where `node` listens.
async fn address(node: &Node) -> SocketAddr {
    let me = node.client.fleet_view().await.unwrap().me.unwrap();
    SocketAddr::new(me.addresses[0], me.port)
}

/// The preamble and first message `from` sends to `to`, as a listener on
/// the network could capture them.
async fn first_message(from: &Node, to: &Node) -> Vec<u8> {
    let secret = key::load(from.daemon.shared()).await.unwrap().unwrap();
    let theirs = to.client.fleet_view().await.unwrap().me.unwrap().key;
    let channel = to.daemon.shared().config.product.channel;
    let (ours, mut wire) = tokio::io::duplex(1024);
    let dialing =
        tokio::spawn(async move { ensemblr_fleet::connect(ours, &secret, &theirs, channel).await });
    let mut captured = vec![0_u8; 18];
    wire.read_exact(&mut captured).await.unwrap();
    let length = usize::from(u16::from_be_bytes([captured[16], captured[17]]));
    let mut message = vec![0_u8; length];
    wire.read_exact(&mut message).await.unwrap();
    captured.extend(message);
    dialing.abort();
    captured
}

fn held_by(node: &Node, peer: &MachineKey) -> usize {
    lock(&node.daemon.shared().fleet.connections)
        .values()
        .filter(|held| held.peer == *peer)
        .count()
}

/// Sends the captured first message `replay` to `address`, and reads the
/// responder's answer: it passed `admit`.
async fn replayed(address: SocketAddr, replay: &[u8]) -> TcpStream {
    let mut socket = TcpStream::connect(address).await.unwrap();
    socket.write_all(replay).await.unwrap();
    let mut length = [0_u8; 2];
    socket.read_exact(&mut length).await.unwrap();
    let mut second = vec![0_u8; usize::from(u16::from_be_bytes(length))];
    socket.read_exact(&mut second).await.unwrap();
    socket
}

#[tokio::test(flavor = "multi_thread")]
async fn a_replayed_first_message_holds_no_more_than_the_per_peer_cap_of_connections() {
    let a = node_with(|config| config.fleet_hello_wait = PATIENCE).await;
    let b = node().await;
    pair(&a, &b).await;
    quiet(&[&a.daemon, &b.daemon]).await;
    let replay = first_message(&b, &a).await;
    let from = b.client.fleet_view().await.unwrap().me.unwrap().key;
    let address = address(&a).await;
    b.daemon.shutdown().await;
    until("the member's own connections never ended", || async {
        held_by(&a, &from) == 0
    })
    .await;

    let mut sockets = JoinSet::new();
    for _ in 0..CONNECTIONS_PER_PEER + 4 {
        let mut socket = replayed(address, &replay).await;
        sockets.spawn(async move { socket.read(&mut [0_u8; 1]).await.ok() });
    }

    for _ in 0..4 {
        timeout(PATIENCE, sockets.join_next())
            .await
            .expect("a replay past the cap stayed open")
            .unwrap()
            .unwrap();
    }
    assert_eq!(held_by(&a, &from), CONNECTIONS_PER_PEER);
    sockets.shutdown().await;
    until("the replays were never let go", || async {
        held_by(&a, &from) == 0
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_replayed_first_message_that_says_no_hello_is_let_go() {
    let (a, b) = (node().await, node().await);
    pair(&a, &b).await;
    let replay = first_message(&b, &a).await;
    let mut socket = replayed(address(&a).await, &replay).await;

    timeout(PATIENCE, socket.read(&mut [0_u8; 1]))
        .await
        .expect("a silent replay stayed open")
        .ok();
}

#[tokio::test(flavor = "multi_thread")]
async fn silent_sockets_from_one_address_leave_the_handshake_slots_to_the_others() {
    let a = node().await;
    a.client.fleet_join().await.unwrap();
    let address = address(&a).await;
    let fleet = &a.daemon.shared().fleet;

    let mut sockets = Vec::new();
    for _ in 0..HANDSHAKES_AT_ONCE {
        sockets.push(TcpStream::connect(address).await.unwrap());
    }
    let (mut held, mut closed) = (0, 0);
    for socket in &mut sockets {
        match timeout(Duration::from_millis(250), socket.read(&mut [0_u8; 1])).await {
            Err(_) => held += 1,
            Ok(_) => closed += 1,
        }
    }

    assert_eq!(held, HANDSHAKES_PER_SOURCE);
    assert_eq!(closed, HANDSHAKES_AT_ONCE - HANDSHAKES_PER_SOURCE);
    assert_eq!(
        fleet.handshakes.available_permits(),
        HANDSHAKES_AT_ONCE - HANDSHAKES_PER_SOURCE
    );
    assert_eq!(fleet.sources.tracked(), 1);

    drop(sockets);
    until("the table kept a closed source", || async {
        fleet.sources.tracked() == 0
    })
    .await;
    assert_eq!(fleet.handshakes.available_permits(), HANDSHAKES_AT_ONCE);
}

/// Stops the periodic gossip of `shared`, leaving explicit exchanges available.
pub(crate) fn stop_gossip(shared: &crate::shared::Shared) {
    lock(&shared.fleet.tasks)[0].abort();
    shared.fleet.gossip.clear();
}
