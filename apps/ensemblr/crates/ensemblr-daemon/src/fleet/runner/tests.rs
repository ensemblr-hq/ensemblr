//! What the daemon adds to the rule: asking once after a start and a wake, and
//! a start and a change of the list that never interleave. Two daemons moving
//! the automations are in `automation::tests::machine`.

use std::future::Future;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::Path;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::fleet::automations::{Held, TakesFrom, select, selected, stopping};
use ensemblr_core::fleet::{FleetList, FleetMember, Listen, ListenSetting, MachineKey};
use ensemblr_core::paths::Places;
use ensemblr_fleet::{FleetReader, FleetWriter, MachineSecret};
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{Hello, HelloReply, PROTOCOL_MISMATCH};
use ensemblr_protocol::{
    AutomationFailure, AutomationHost, AutomationRequest, AutomationUpdate, ClientFrame, Failure,
    FleetRequest, FleetResponse, FleetView, Outcome, PROTOCOL_VERSION, RequestId, Response,
    ServerFrame, ShownMachines, TunnelAnswer, TunnelFailure, TunnelRequest, Update,
    parse_tunnel_line, tunnel_line,
};
use futures_util::FutureExt;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, ReadHalf, WriteHalf};
use tokio::net::{TcpListener, TcpStream, UnixStream, lookup_host};
use tokio::time::{Instant, timeout};

use super::{
    Known, allowed, answer, ask, hear, membership, note_dial, reason, settle, sleep, still, turn,
    up_for,
};
use crate::PATIENCE;
use crate::config::Config;
use crate::fleet::{gossip, key, requests, tunnel};
use crate::hub::tests::{subscriber, updates};
use crate::shared::Shared;
use crate::state::lock;

/// How long a Machine that reaches nobody goes on trying (ADR 0276).
const TRYING: Duration = Duration::from_secs(30);

/// A member nobody can reach.
fn member(key: MachineKey) -> FleetMember {
    FleetMember {
        key,
        environment: ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::now_v7()),
        name: "far away".to_owned(),
        added_by: key,
        revision: 1,
        addresses: Vec::new(),
        hostnames: Vec::new(),
        port: 0,
    }
}

/// The open state of a daemon in `top`, with none of its Fleet's tasks.
fn open(top: &Path) -> Arc<Shared> {
    Shared::open(Config {
        harnesses: false,
        ..Config::new(Places::under(top)).without_file_watching()
    })
    .unwrap()
}

/// A daemon in `top` that is in a Fleet with one other Machine and selected
/// in it, with the other's key.
fn selected_beside_another(top: &Path) -> (Arc<Shared>, MachineKey) {
    let shared = open(top);
    let secret = MachineSecret::generate().unwrap();
    let (me, other) = (secret.public(), MachineKey([9; 32]));
    let mut list = FleetList::default();
    list.members.insert(me, member(me));
    list.members.insert(other, member(other));
    *lock(&shared.fleet.secret) = Some(Arc::new(secret));
    *lock(&shared.fleet.list) = select(&list, &[], Some(me), me).unwrap();
    (shared, other)
}

/// Makes `shared` join a Fleet, listening nowhere, so its entry never changes
/// by itself.
///
/// # Returns
///
/// Its key.
async fn join(shared: &Arc<Shared>) -> MachineKey {
    let setting = ListenSetting {
        mode: Listen::Off,
        port: None,
    };
    for request in [FleetRequest::SetListen { setting }, FleetRequest::Join] {
        requests::handle(shared, request).await.unwrap();
    }
    shared.fleet.secret().unwrap().public()
}

/// Adds `other` to the Fleet of `shared`, in which `selected` is selected.
async fn add_and_select(shared: &Arc<Shared>, other: FleetMember, selected: MachineKey) {
    let mut list = shared.fleet.list();
    list.members.insert(other.key, other);
    let list = select(&list, &[], Some(selected), selected).unwrap();
    requests::merge(shared, &list).await.unwrap();
}

/// A member the test plays on a real connection.
struct Peer {
    secret: MachineSecret,
    listener: TcpListener,
}

/// A caller of a [`Peer`] whose `Merge` was read and not answered.
struct Call {
    id: RequestId,
    writer: FleetWriter<WriteHalf<TcpStream>>,
    reader: FleetReader<ReadHalf<TcpStream>>,
}

impl Peer {
    /// A member that listens on loopback.
    async fn new() -> Self {
        Self {
            secret: MachineSecret::generate().unwrap(),
            listener: TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap(),
        }
    }

    /// Its entry in a Fleet's list.
    fn entry(&self) -> FleetMember {
        FleetMember {
            addresses: vec![Ipv4Addr::LOCALHOST.into()],
            port: self.listener.local_addr().unwrap().port(),
            ..member(self.secret.public())
        }
    }

    /// Takes the next caller in, a member by `shared`'s channel, up to its
    /// `Merge`.
    async fn called(&self, shared: &Shared) -> Call {
        let (stream, _) = self.listener.accept().await.unwrap();
        let channel = shared.config.product.channel;
        let (_, stream) = ensemblr_fleet::accept(stream, &self.secret, channel, |_| true)
            .await
            .unwrap();
        let (mut reader, mut writer) = stream.into_split();
        let hello: Option<Hello> = read_message(&mut reader).await.unwrap();
        assert!(hello.is_some());
        let welcome = HelloReply::Welcome {
            protocol: PROTOCOL_VERSION,
            daemon: "0.0.0".to_owned(),
        };
        write_message(&mut writer, &welcome).await.unwrap();
        let merge: Option<ClientFrame> = read_message(&mut reader).await.unwrap();
        Call {
            id: merge.unwrap().id,
            writer,
            reader,
        }
    }

    /// Answers `shared`'s next memory connection with an empty index.
    async fn memories(&self, shared: &Shared) {
        let mut call = self.called(shared).await;
        call.send(view(shared.fleet.list())).await;
        let frame: ClientFrame = read_message(&mut call.reader).await.unwrap().unwrap();
        assert!(matches!(
            frame.request,
            ensemblr_protocol::Request::Fleet(FleetRequest::MemoryMarks { .. })
        ));
        call.id = frame.id;
        call.send(FleetResponse::MemoryMarks {
            marks: Vec::new(),
            more: false,
            switch: ensemblr_protocol::MemorySwitch {
                revision: 0,
                on: true,
            },
        })
        .await;
    }

    /// Answers the next caller as a member that speaks another version of the
    /// Fleet's wire does.
    async fn outdated(&self, shared: &Shared) {
        let (stream, _) = self.listener.accept().await.unwrap();
        let channel = shared.config.product.channel;
        let version = ensemblr_fleet::WIRE_VERSION + 1;
        let turned =
            ensemblr_fleet::accept_with_version(stream, &self.secret, channel, |_| true, version)
                .await;
        assert!(turned.is_err());
    }

    /// Lets the next caller in and rejects its `Hello`, as a member of another
    /// protocol version does.
    async fn rejects(&self, shared: &Shared) {
        let (stream, _) = self.listener.accept().await.unwrap();
        let channel = shared.config.product.channel;
        let (_, stream) = ensemblr_fleet::accept(stream, &self.secret, channel, |_| true)
            .await
            .unwrap();
        let (mut reader, mut writer) = stream.into_split();
        let hello: Option<Hello> = read_message(&mut reader).await.unwrap();
        assert!(hello.is_some());
        let rejected = HelloReply::Rejected {
            protocol: PROTOCOL_VERSION + 1,
            reason: PROTOCOL_MISMATCH.to_owned(),
        };
        write_message(&mut writer, &rejected).await.unwrap();
    }

    /// Turns the next caller away at the handshake, as one it doesn't admit.
    async fn refuse(&self, shared: &Shared) {
        let (stream, _) = self.listener.accept().await.unwrap();
        let channel = shared.config.product.channel;
        let refused = ensemblr_fleet::accept(stream, &self.secret, channel, |_| false).await;
        assert!(refused.is_err());
    }
}

impl Call {
    /// Answers with `list`.
    async fn answer(mut self, list: FleetList) {
        self.send(view(list)).await;
    }

    /// Answers the `Merge` with `list`, then the exchange and what it gives,
    /// as a member with nothing newer does.
    async fn exchanges(mut self, list: FleetList) {
        self.send(view(list)).await;
        let exchanged = FleetResponse::Exchanged {
            items: Vec::new(),
            want: Vec::new(),
            left_out: Vec::new(),
        };
        for response in [exchanged, FleetResponse::Given] {
            let frame: Option<ClientFrame> = read_message(&mut self.reader).await.unwrap();
            self.id = frame.unwrap().id;
            self.send(response).await;
        }
    }

    /// Writes `response` to the request read last.
    async fn send(&mut self, response: FleetResponse) {
        let frame = ServerFrame::Response {
            id: self.id,
            outcome: Outcome::Ok(Response::Fleet(response)),
        };
        write_message(&mut self.writer, &frame).await.unwrap();
    }
}

/// The answer to a `Merge` from a member whose list is `list`.
fn view(list: FleetList) -> FleetResponse {
    FleetResponse::View(FleetView {
        me: None,
        list,
        listening: Vec::new(),
        setting: ListenSetting::default(),
        listen_problem: None,
    })
}

/// Makes `shared` learn that it was removed, which makes it leave, and join a
/// Fleet of its own with `other`, in which it is selected.
///
/// # Returns
///
/// Its new key.
async fn change_fleet(shared: &Arc<Shared>, other: FleetMember) -> MachineKey {
    let list = shared.fleet.list();
    let old = shared.fleet.secret().unwrap().public();
    requests::merge(shared, &ensemblr_fleet::remove(&list, old, old))
        .await
        .unwrap();
    assert!(shared.fleet.secret().is_none());
    let me = join(shared).await;
    add_and_select(shared, other, me).await;
    me
}

#[tokio::test]
async fn an_ask_of_the_fleet_it_left_brings_nothing_into_the_next_one() {
    for answers in [true, false] {
        let top = tempfile::tempdir().unwrap();
        let shared = open(top.path());
        let peer = Peer::new().await;
        let me = join(&shared).await;
        add_and_select(&shared, peer.entry(), me).await;
        up_for(&shared, TRYING);
        let old = shared.fleet.list();
        let asking = tokio::spawn({
            let shared = Arc::clone(&shared);
            async move { ask(&shared).await }
        });
        let call = peer.called(&shared).await;

        let other = member(MachineKey([9; 32]));
        let me = change_fleet(&shared, other.clone()).await;
        if answers {
            call.answer(old).await;
        } else {
            drop(call);
        }
        asking.await.unwrap();

        let members: Vec<MachineKey> = shared.fleet.list().members.into_keys().collect();
        assert_eq!(members.len(), 2, "{members:?}");
        assert!(members.contains(&me) && members.contains(&other.key));
        assert_eq!(allowed(&shared), Err(Held::Unasked), "answers: {answers}");
        shared.close();
    }
}

#[tokio::test]
async fn a_choice_made_in_the_fleet_it_left_selects_nobody_in_the_next_one() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let peer = Peer::new().await;
    let me = join(&shared).await;
    add_and_select(&shared, peer.entry(), me).await;
    let old = shared.fleet.list();
    let key = peer.secret.public();
    let choosing = tokio::spawn({
        let shared = Arc::clone(&shared);
        async move {
            answer(
                &shared,
                AutomationRequest::SelectMachine {
                    repositories: Vec::new(),
                    key: Some(key),
                    shown: None,
                },
            )
            .await
        }
    });
    let call = peer.called(&shared).await;

    let me = change_fleet(&shared, peer.entry()).await;
    call.answer(old).await;

    assert_eq!(
        choosing.await.unwrap(),
        Err(Failure::Automation(AutomationFailure::SelectionChanged))
    );
    assert_eq!(selected(&shared.fleet.list()), Some(me));
    shared.close();
}

/// Answers a selection made over what `shown` returns of the keys of this
/// Machine, the default until now, and of the peer, once the peer said `heard`
/// changed the Fleet's list; returns what that comes to and which Machines run
/// what afterwards.
async fn selects_over(
    follow: bool,
    shown: impl Fn(MachineKey) -> ShownMachines,
    heard: impl Fn(&FleetList, MachineKey) -> FleetList,
) -> Result<AutomationHost, Failure> {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let peer = Peer::new().await;
    let me = join(&shared).await;
    add_and_select(&shared, peer.entry(), me).await;
    let theirs = heard(&shared.fleet.list(), peer.secret.public());
    let request = AutomationRequest::SelectMachine {
        repositories: follow.then(|| WEBSITE.to_owned()).into_iter().collect(),
        key: (!follow).then_some(me),
        shown: Some(shown(me)),
    };
    let told = async { peer.called(&shared).await.answer(theirs.clone()).await };
    let (answered, ()) = tokio::join!(answer(&shared, request), told);
    if answered.is_err() {
        assert_eq!(shared.fleet.list().automations, theirs.automations);
        assert_eq!(shared.fleet.list().repositories, theirs.repositories);
    }
    shared.close();
    answered
}

/// A repository of the Fleet.
const WEBSITE: &str = "github.com/acme/website";

/// `default` runs everything, as a chooser showed it.
fn everything_on(default: MachineKey) -> ShownMachines {
    ShownMachines {
        default: Some(default),
        ..ShownMachines::default()
    }
}

#[tokio::test]
async fn using_the_default_is_refused_when_the_fleet_knows_of_another_default() {
    let answered = selects_over(true, everything_on, |list, peer| {
        select(list, &[], Some(peer), peer).unwrap()
    })
    .await;

    assert_eq!(
        answered,
        Err(Failure::Automation(AutomationFailure::SelectionChanged))
    );
}

#[tokio::test]
async fn a_default_is_refused_when_a_repository_got_a_machine_of_its_own() {
    let answered = selects_over(false, everything_on, |list, peer| {
        select(list, &[WEBSITE.to_owned()], Some(peer), peer).unwrap()
    })
    .await;

    assert_eq!(
        answered,
        Err(Failure::Automation(AutomationFailure::SelectionChanged))
    );
}

#[tokio::test]
async fn a_selection_over_what_was_shown_is_made() {
    let answered = selects_over(true, everything_on, |list, _| list.clone()).await;

    assert!(answered.is_ok(), "{answered:?}");
}

#[tokio::test(start_paused = true)]
async fn a_machine_that_reaches_nobody_tries_for_thirty_seconds_after_a_start_and_a_wake() {
    let top = tempfile::tempdir().unwrap();
    let (shared, _) = selected_beside_another(top.path());
    for woken in [false, true] {
        if woken {
            sleep(&shared, Duration::from_secs(60));
        }
        assert_eq!(allowed(&shared), Err(Held::Unasked));
        let begun = Instant::now();

        ask(&shared).await;

        assert_eq!(allowed(&shared), Ok(()), "a Fleet that is away has to work");
        let tried = begun.elapsed();
        assert!(
            (TRYING..TRYING * 2).contains(&tried),
            "woken: {woken}, {tried:?}"
        );
    }
    shared.close();
}

#[tokio::test]
async fn a_machine_that_wakes_before_its_network_hears_of_the_move_and_fires_nothing() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let peer = Peer::new().await;
    let theirs = peer.secret.public();
    let me = join(&shared).await;
    add_and_select(&shared, member(theirs), me).await;
    up_for(&shared, TRYING);
    sleep(&shared, Duration::from_secs(60));

    hear(&shared).await.unwrap();
    assert_eq!(allowed(&shared), Err(Held::Unasked), "it reached nobody");

    let mut list = shared.fleet.list();
    let reachable = FleetMember {
        revision: 2,
        ..peer.entry()
    };
    list.members.insert(theirs, reachable);
    requests::merge(&shared, &list).await.unwrap();
    let hear_of_it = async {
        let call = peer.called(&shared).await;
        call.answer(select(&list, &[], Some(theirs), theirs).unwrap())
            .await;
    };
    tokio::join!(ask(&shared), hear_of_it);

    assert_eq!(allowed(&shared), Err(Held::Elsewhere { machine: theirs }));
    shared.close();
}

/// A daemon in `top` that is selected in a Fleet with `peer`, which is all
/// that waits to be told.
async fn selected_beside(top: &Path, peer: &Peer) -> Arc<Shared> {
    let shared = open(top);
    let me = join(&shared).await;
    add_and_select(&shared, peer.entry(), me).await;
    shared.fleet.gossip.clear();
    shared
}

/// What `peer` turning this Machine away holds it with.
fn turned_away_by(peer: &Peer) -> Result<(), Held> {
    Err(Held::TurnedAway {
        machines: vec![peer.secret.public()],
    })
}

/// Has `shared` pass its list to every member, as its round does, while the
/// test answers for `peer` with `answering`.
async fn round(shared: &Arc<Shared>, answering: impl Future<Output = ()>) {
    crate::fleet::share_soon(shared);
    tokio::join!(gossip::pass_on(shared, true), answering);
}

/// Has `peer` take the next caller and answer it with the list of `shared`.
async fn takes(peer: &Peer, shared: &Shared) {
    let call = peer.called(shared).await;
    call.answer(shared.fleet.list()).await;
}

/// A refused member is retried without leaving an extra connection queued.
#[tokio::test]
async fn a_member_that_turns_it_away_holds_it_until_it_takes_it_again() {
    let top = tempfile::tempdir().unwrap();
    let peer = Peer::new().await;
    let shared = selected_beside(top.path(), &peer).await;

    tokio::join!(peer.refuse(&shared), ask(&shared));

    assert_eq!(allowed(&shared), turned_away_by(&peer));
    assert_eq!(shared.fleet.gossip.pending_len(), 1, "it is tried again");
    let answering = async {
        takes(&peer, &shared).await;
        peer.memories(&shared).await;
    };
    tokio::join!(gossip::pass_on(&shared, true), answering);
    assert_eq!(
        allowed(&shared),
        Err(Held::Unasked),
        "it asks once more before it fires"
    );
    tokio::join!(ask(&shared), takes(&peer, &shared));
    assert_eq!(allowed(&shared), Ok(()));
    shared.close();
}

#[tokio::test]
async fn a_member_of_another_version_has_answered() {
    let top = tempfile::tempdir().unwrap();
    for wire in [true, false] {
        let peer = Peer::new().await;
        let shared = selected_beside(&top.path().join(wire.to_string()), &peer).await;
        let answering = async {
            if wire {
                peer.outdated(&shared).await;
            } else {
                peer.rejects(&shared).await;
            }
        };

        tokio::join!(answering, ask(&shared));

        assert_eq!(allowed(&shared), Ok(()), "wire: {wire}");
        shared.close();
    }
}

#[tokio::test]
async fn a_version_mismatch_says_nothing_of_whether_a_member_admits_it() {
    let top = tempfile::tempdir().unwrap();
    let peer = Peer::new().await;
    let shared = selected_beside(top.path(), &peer).await;
    tokio::join!(peer.refuse(&shared), ask(&shared));

    round(&shared, peer.outdated(&shared)).await;
    assert_eq!(
        allowed(&shared),
        turned_away_by(&peer),
        "checked before the key"
    );

    round(&shared, peer.rejects(&shared)).await;
    assert_eq!(
        allowed(&shared),
        Err(Held::Unasked),
        "it got in to be rejected"
    );
    shared.close();
}

#[tokio::test]
async fn leaving_the_fleet_forgets_who_turned_it_away() {
    let top = tempfile::tempdir().unwrap();
    let peer = Peer::new().await;
    let shared = selected_beside(top.path(), &peer).await;
    tokio::join!(peer.refuse(&shared), ask(&shared));
    assert_eq!(allowed(&shared), turned_away_by(&peer));

    change_fleet(&shared, peer.entry()).await;

    assert_eq!(allowed(&shared), Err(Held::Unasked));
    shared.close();
}

/// The keys of the removed Machines `shared` still has to tell.
fn to_tell(shared: &Shared) -> Vec<MachineKey> {
    let now = chrono::Utc::now().timestamp();
    let untold = crate::fleet::store::untold(&shared.state, now).unwrap();
    untold.into_iter().map(|member| member.key).collect()
}

#[tokio::test]
async fn a_removed_machine_that_hangs_up_on_the_merge_counts_as_told() {
    let top = tempfile::tempdir().unwrap();
    let peer = Peer::new().await;
    let shared = selected_beside(top.path(), &peer).await;
    let key = peer.secret.public();
    requests::handle(&shared, FleetRequest::Remove { key })
        .await
        .unwrap();
    assert_eq!(to_tell(&shared), [key]);

    let hangs_up = async { drop(peer.called(&shared).await) };
    tokio::join!(gossip::pass_on(&shared, false), hangs_up);

    assert_eq!(
        (shared.fleet.gossip.pending_len(), to_tell(&shared)),
        (0, Vec::new())
    );
    shared.close();
}

#[tokio::test]
async fn a_removal_it_learned_by_a_merge_is_told_after_a_restart_until_it_leaves() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let me = join(&shared).await;
    let (other, by) = (MachineKey([9; 32]), MachineKey([8; 32]));
    add_and_select(&shared, member(other), me).await;
    let list = shared.fleet.list();
    requests::merge(&shared, &ensemblr_fleet::remove(&list, other, by))
        .await
        .unwrap();
    shared.fleet.gossip.clear();

    requests::resume(&shared).await;

    assert_eq!(
        shared.fleet.gossip.pending_len(),
        1,
        "the removed one waits"
    );
    requests::handle(&shared, FleetRequest::Remove { key: me })
        .await
        .unwrap();
    assert_eq!(to_tell(&shared), Vec::new());
    shared.close();
}

#[tokio::test(start_paused = true)]
async fn a_key_that_loads_late_settles_the_stop_and_tells_the_apps() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let me = join(&shared).await;
    let kept = key::held(&shared).await.unwrap();
    let other = MachineKey([9; 32]);
    add_and_select(&shared, member(other), other).await;
    *lock(&shared.fleet.secret) = None;
    let settling = tokio::spawn(settle::run(Arc::clone(&shared)));
    tokio::time::sleep(TRYING * 3).await;
    assert_eq!(stopping(&shared.fleet.list()).len(), 1, "it has no key");
    let before = shared.fleet.list().members;
    let (subscription, mut received) = subscriber(1, 1, 16);
    shared.live.hub.subscribe_summaries(subscription);

    key::restore(&shared, &kept).await;
    tokio::time::sleep(Duration::from_secs(1)).await;

    assert_eq!(shared.fleet.secret().unwrap().public(), me);
    assert_eq!(shared.fleet.list().members, before, "its entry is the same");
    assert_eq!(stopping(&shared.fleet.list()), []);
    shared.live.hub.flush();
    assert!(
        updates(&mut received)
            .into_iter()
            .any(|update| matches!(update, Update::Automation(AutomationUpdate::Host(_))))
    );
    settling.abort();
    shared.close();
}

#[tokio::test(start_paused = true)]
async fn a_selected_machine_asks_first_and_again_after_a_sleep_but_not_after_a_short_one() {
    let top = tempfile::tempdir().unwrap();
    let (shared, _) = selected_beside_another(top.path());
    assert_eq!(allowed(&shared), Err(Held::Unasked));

    ask(&shared).await;
    assert_eq!(allowed(&shared), Ok(()), "nobody answered, which counts");

    sleep(&shared, Duration::from_secs(2));
    assert_eq!(allowed(&shared), Ok(()));

    sleep(&shared, Duration::from_secs(60));
    assert_eq!(turn(&shared, None).await.err(), Some(Held::Unasked));
    ask(&shared).await;
    assert_eq!(allowed(&shared), Ok(()));
    shared.close();
}

#[tokio::test]
async fn a_machine_whose_key_isnt_loaded_hasnt_asked() {
    let top = tempfile::tempdir().unwrap();
    let (shared, _) = selected_beside_another(top.path());
    let environment = crate::environment::facts(&shared).environment;
    let me = selected(&shared.fleet.list()).unwrap();
    lock(&shared.fleet.list)
        .members
        .get_mut(&me)
        .unwrap()
        .environment = environment;
    *lock(&shared.fleet.secret) = None;

    ask(&shared).await;

    assert_eq!(allowed(&shared), Err(Held::Unasked));
    shared.close();
}

#[tokio::test]
async fn a_start_that_waited_for_a_move_finds_itself_refused() {
    let top = tempfile::tempdir().unwrap();
    let (shared, other) = selected_beside_another(top.path());
    up_for(&shared, TRYING);
    ask(&shared).await;
    let moving = still(&shared, membership(&shared)).await.unwrap();
    let mut starting = pin!(turn(&shared, None));
    tokio::select! {
        biased;
        _ = &mut starting => panic!("it didn't wait for the change"),
        () = std::future::ready(()) => {}
    }

    let list = shared.fleet.list();
    let me = selected(&list).unwrap();
    *lock(&shared.fleet.list) = select(&list, &[], Some(other), me).unwrap();
    drop(moving);

    assert_eq!(
        starting.await.err(),
        Some(Held::Elsewhere { machine: other })
    );
    shared.close();
}

#[tokio::test(start_paused = true)]
async fn a_selected_machine_with_nothing_on_asks_once_by_itself() {
    let top = tempfile::tempdir().unwrap();
    let (shared, _) = selected_beside_another(top.path());
    let (subscription, mut received) = subscriber(1, 1, 64);
    shared.live.hub.subscribe_summaries(subscription);

    let settling = tokio::spawn(settle::run(Arc::clone(&shared)));
    tokio::time::sleep(Duration::from_secs(3600)).await;

    assert_eq!(allowed(&shared), Ok(()));
    let told: Vec<Option<Held>> = updates(&mut received)
        .into_iter()
        .filter_map(|update| match update {
            Update::Automation(AutomationUpdate::Host(host)) => Some(host.held),
            _ => None,
        })
        .collect();
    assert_eq!(told, [None], "it is told of the one ask");

    sleep(&shared, Duration::from_secs(3600));
    assert_eq!(allowed(&shared), Err(Held::Unasked));
    answer(&shared, AutomationRequest::Host).await.unwrap();
    tokio::time::sleep(Duration::from_secs(3600)).await;

    assert_eq!(allowed(&shared), Ok(()), "a read after a wake has it ask");
    let told: Vec<Option<Held>> = updates(&mut received)
        .into_iter()
        .filter_map(|update| match update {
            Update::Automation(AutomationUpdate::Host(host)) => Some(host.held),
            _ => None,
        })
        .collect();
    assert_eq!(told, [None], "it is told of the one fresh ask");
    settling.abort();
    shared.close();
}

#[tokio::test]
async fn every_reason_reads_as_a_sentence_that_names_machines_and_no_key() {
    let top = tempfile::tempdir().unwrap();
    let (shared, other) = selected_beside_another(top.path());
    let unknown = MachineKey([5; 32]);
    let says = |held: Held| reason(&shared, &held);

    for (held, expected) in [
        (Held::Elsewhere { machine: other }, "run on far away now"),
        (
            Held::Elsewhere { machine: unknown },
            "run on another Machine now",
        ),
        (
            Held::WaitingFor {
                machines: vec![other, unknown],
            },
            "waiting for far away, another Machine to stop",
        ),
        (Held::Unasked, "waiting to hear from its Fleet"),
        (Held::NoSelection, "no Machine is chosen"),
        (Held::Leaving, "leaving its Fleet"),
        (
            Held::SharedIssues {
                repository: "github.com/acme/api".to_owned(),
                machine: other,
                from: Box::new(TakesFrom::LinearTeam {
                    organization: "org-id".to_owned(),
                    id: "team-id".to_owned(),
                    name: "Web".to_owned(),
                }),
            },
            "github.com/acme/api on far away: Linear team Web",
        ),
    ] {
        let text = says(held);
        assert!(text.contains(expected), "{text}");
        for leaked in [
            "Held",
            "MachineKey",
            "{",
            "0909",
            "Unasked",
            "WaitingFor",
            "team-id",
        ] {
            assert!(!text.contains(leaked), "{text}");
        }
    }
    shared.close();
}

/// A loopback listener that takes connections into its backlog and never says
/// a word, on the port `beside` has, at `address`.
async fn silent(address: impl Into<std::net::IpAddr>, beside: &Peer) -> TcpListener {
    let port = beside.listener.local_addr().unwrap().port();
    TcpListener::bind((address.into(), port)).await.unwrap()
}

/// The request that dials `peer`'s key at `addresses` and `hostnames`.
fn dialing(peer: &Peer, addresses: Vec<SocketAddr>, hostnames: Vec<String>) -> TunnelRequest {
    let port = peer.listener.local_addr().unwrap().port();
    let hostnames = hostnames.into_iter().map(|host| (host, port)).collect();
    TunnelRequest::new(peer.secret.public(), addresses, hostnames)
}

/// How a dial of `request` by a stranger to it ends.
async fn dialed(shared: &Shared, request: &TunnelRequest) -> Result<(), TunnelFailure> {
    let secret = Arc::new(MachineSecret::generate().unwrap());
    let channel = shared.config.product.channel;
    let patience = Duration::from_secs(2);
    let opened = tunnel::dial(&secret, channel, request, |_| false, patience).await;
    opened.map(drop)
}

#[tokio::test]
async fn a_refusal_by_one_address_holds_it_while_another_never_answers() {
    let top = tempfile::tempdir().unwrap();
    let peer = Peer::new().await;
    let _silent = silent(Ipv6Addr::LOCALHOST, &peer).await;
    let shared = open(top.path());
    let me = join(&shared).await;
    let mut entry = peer.entry();
    entry.addresses.insert(0, Ipv6Addr::LOCALHOST.into());
    add_and_select(&shared, entry, me).await;
    up_for(&shared, TRYING);

    tokio::join!(peer.refuse(&shared), ask(&shared));

    assert_eq!(allowed(&shared), turned_away_by(&peer));
    shared.close();
}

#[tokio::test]
async fn a_dials_deadline_keeps_the_refusal_an_address_gave() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let peer = Peer::new().await;
    let never = silent(Ipv6Addr::LOCALHOST, &peer).await;
    let request = dialing(
        &peer,
        vec![
            never.local_addr().unwrap(),
            peer.listener.local_addr().unwrap(),
        ],
        Vec::new(),
    );

    let (ended, ()) = tokio::join!(dialed(&shared, &request), peer.refuse(&shared));

    assert_eq!(ended, Err(TunnelFailure::NotAdmitted));
    shared.close();
}

#[tokio::test]
async fn the_second_address_of_one_hostname_is_heard_while_the_first_never_answers() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let found: Vec<SocketAddr> = lookup_host(("localhost", 0)).await.unwrap().collect();
    let [first, .., second] = found[..] else {
        panic!("localhost has one address: {found:?}");
    };
    assert_ne!(first.ip(), second.ip(), "{found:?}");
    let peer = Peer {
        secret: MachineSecret::generate().unwrap(),
        listener: TcpListener::bind((second.ip(), 0)).await.unwrap(),
    };
    let _silent = silent(first.ip(), &peer).await;
    let request = dialing(&peer, Vec::new(), vec!["localhost".to_owned()]);
    let both = async { tokio::join!(dialed(&shared, &request), peer.refuse(&shared)) };

    let (ended, ()) = timeout(PATIENCE, both)
        .await
        .expect("the second address was never dialed");

    assert_eq!(ended, Err(TunnelFailure::NotAdmitted));
    shared.close();
}

#[tokio::test]
async fn a_connection_or_a_version_mismatch_wins_over_a_refusal() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    for connects in [true, false] {
        let peer = Peer::new().await;
        let second = silent(Ipv6Addr::LOCALHOST, &peer).await;
        let request = dialing(
            &peer,
            vec![
                peer.listener.local_addr().unwrap(),
                second.local_addr().unwrap(),
            ],
            Vec::new(),
        );
        let channel = shared.config.product.channel;
        let other = async {
            let (stream, _) = second.accept().await.unwrap();
            if connects {
                ensemblr_fleet::accept(stream, &peer.secret, channel, |_| true)
                    .await
                    .is_ok()
            } else {
                let version = ensemblr_fleet::WIRE_VERSION + 1;
                ensemblr_fleet::accept_with_version(
                    stream,
                    &peer.secret,
                    channel,
                    |_| true,
                    version,
                )
                .await
                .is_err()
            }
        };

        let (ended, (), as_said) =
            tokio::join!(dialed(&shared, &request), peer.refuse(&shared), other);

        assert!(as_said);
        match ended {
            Ok(()) => assert!(connects),
            Err(TunnelFailure::FleetVersion { .. }) => assert!(!connects),
            Err(failure) => panic!("connects {connects}: {failure}"),
        }
    }
    shared.close();
}

#[tokio::test]
async fn its_own_listener_in_a_members_entry_turns_nobody_away() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let setting = ListenSetting {
        mode: Listen::Addresses(vec![Ipv4Addr::LOCALHOST.into()]),
        port: Some(0),
    };
    for request in [FleetRequest::SetListen { setting }, FleetRequest::Join] {
        requests::handle(&shared, request).await.unwrap();
    }
    let me = shared.fleet.secret().unwrap().public();
    let mut entry = member(MachineKey([9; 32]));
    entry.addresses = vec![Ipv4Addr::LOCALHOST.into()];
    entry.hostnames = vec!["localhost".to_owned()];
    entry.port = shared.fleet.list().members[&me].port;
    add_and_select(&shared, entry, me).await;
    up_for(&shared, TRYING);

    ask(&shared).await;

    assert_eq!(allowed(&shared), Ok(()));
    shared.close();
}

#[tokio::test]
async fn a_refusal_of_a_fleet_it_left_notes_nothing() {
    let top = tempfile::tempdir().unwrap();
    let peer = Peer::new().await;
    let shared = selected_beside(top.path(), &peer).await;
    let channel = shared.config.product.channel;
    crate::fleet::share_soon(&shared);
    let passing = tokio::spawn({
        let shared = Arc::clone(&shared);
        async move { gossip::pass_on(&shared, true).await }
    });
    let (stream, _) = peer.listener.accept().await.unwrap();

    change_fleet(&shared, peer.entry()).await;
    let refused = ensemblr_fleet::accept(stream, &peer.secret, channel, |_| false).await;
    passing.await.unwrap();

    assert!(refused.is_err());
    assert_eq!(allowed(&shared), Err(Held::Unasked));
    shared.close();
}

/// Sends `request` to a tunnel of `shared`, as the app does.
///
/// # Returns
///
/// The app's end and the task that serves the other one.
async fn open_tunnel(
    shared: &Arc<Shared>,
    request: &TunnelRequest,
) -> (UnixStream, tokio::task::JoinHandle<()>) {
    let (mut app, daemon) = UnixStream::pair().unwrap();
    let serving = tokio::spawn(tunnel::serve(Arc::clone(shared), daemon));
    app.write_all(&tunnel_line(request).unwrap()).await.unwrap();
    (app, serving)
}

/// The answer `app` gets from its tunnel.
async fn answered(app: &mut UnixStream) -> TunnelAnswer {
    let mut line = Vec::new();
    BufReader::new(app)
        .read_until(b'\n', &mut line)
        .await
        .unwrap();
    parse_tunnel_line(&line).unwrap()
}

/// Asks the tunnel of `shared` for `request`, as the app does → its answer.
/// The tunnel is let go of once it answered.
async fn app_tunnel(shared: &Arc<Shared>, request: TunnelRequest) -> TunnelAnswer {
    let (mut app, serving) = open_tunnel(shared, &request).await;
    let answer = answered(&mut app).await;
    drop(app);
    serving.await.unwrap();
    answer
}

/// The request the app makes for `peer`'s entry.
fn for_entry(peer: &Peer) -> TunnelRequest {
    dialing(peer, vec![peer.listener.local_addr().unwrap()], Vec::new())
}

#[tokio::test]
async fn a_tunnel_a_member_refuses_holds_it_and_one_it_lets_in_releases_it() {
    let top = tempfile::tempdir().unwrap();
    let peer = Peer::new().await;
    let shared = selected_beside(top.path(), &peer).await;
    let channel = shared.config.product.channel;

    let (answer, ()) = tokio::join!(app_tunnel(&shared, for_entry(&peer)), peer.refuse(&shared));

    assert!(matches!(answer, TunnelAnswer::Failed { .. }), "{answer:?}");
    assert_eq!(allowed(&shared), turned_away_by(&peer));

    let lets_in = async {
        let (stream, _) = peer.listener.accept().await.unwrap();
        ensemblr_fleet::accept(stream, &peer.secret, channel, |_| true)
            .await
            .unwrap();
    };
    let (answer, ()) = tokio::join!(app_tunnel(&shared, for_entry(&peer)), lets_in);

    assert!(matches!(answer, TunnelAnswer::Open { .. }), "{answer:?}");
    assert_eq!(allowed(&shared), Err(Held::Unasked));
    shared.close();
}

#[tokio::test]
async fn a_tunnel_of_a_stale_key_or_to_other_endpoints_notes_nothing() {
    let top = tempfile::tempdir().unwrap();
    let (peer, elsewhere) = (Peer::new().await, Peer::new().await);
    let shared = selected_beside(top.path(), &peer).await;
    up_for(&shared, TRYING);
    tokio::join!(ask(&shared), takes(&peer, &shared));
    let stale = for_entry(&elsewhere);
    let mut other_endpoints = for_entry(&elsewhere);
    other_endpoints.key = peer.secret.public();

    for request in [stale, other_endpoints] {
        let (_, ()) = tokio::join!(app_tunnel(&shared, request), elsewhere.refuse(&shared));

        assert_eq!(allowed(&shared), Ok(()));
    }
    shared.close();
}

#[tokio::test]
async fn a_machine_that_left_by_itself_isnt_told_it_was_removed() {
    let top = tempfile::tempdir().unwrap();
    let peer = Peer::new().await;
    let shared = selected_beside(top.path(), &peer).await;
    let key = peer.secret.public();
    let left = ensemblr_fleet::remove(&shared.fleet.list(), key, key);

    requests::merge(&shared, &left).await.unwrap();

    assert!(shared.fleet.list().removed.contains_key(&key));
    assert_eq!(to_tell(&shared), Vec::new());
    shared.close();
}

#[tokio::test]
async fn a_refusal_waits_for_the_command_that_holds_the_change_lock() {
    let top = tempfile::tempdir().unwrap();
    let peer = Peer::new().await;
    let shared = selected_beside(top.path(), &peer).await;
    up_for(&shared, TRYING);
    tokio::join!(ask(&shared), takes(&peer, &shared));
    let starting = turn(&shared, None).await.unwrap();

    let refusing = peer.entry();
    let known = Known::now(&shared);
    let mut noting = pin!(note_dial(&shared, &known, &refusing, Some(false)));
    tokio::select! {
        biased;
        () = &mut noting => panic!("it didn't wait for the start"),
        () = std::future::ready(()) => {}
    }

    assert_eq!(allowed(&shared), Ok(()), "it landed under a start");
    drop(starting);
    noting.await;
    assert_eq!(allowed(&shared), turned_away_by(&peer));
    shared.close();
}

/// Has `peer` turn the app's tunnel of `shared` away.
async fn refuses_the_tunnel(shared: &Arc<Shared>, peer: &Peer) {
    let (answer, ()) = tokio::join!(app_tunnel(shared, for_entry(peer)), peer.refuse(shared));
    assert!(matches!(answer, TunnelAnswer::Failed { .. }), "{answer:?}");
}

#[tokio::test]
async fn a_survey_that_ends_after_a_refusal_leaves_it_held() {
    let top = tempfile::tempdir().unwrap();
    let (peer, slow) = (Peer::new().await, Peer::new().await);
    let shared = selected_beside(top.path(), &peer).await;
    let me = shared.fleet.secret().unwrap().public();
    add_and_select(&shared, slow.entry(), me).await;
    let asking = tokio::spawn({
        let shared = Arc::clone(&shared);
        async move { ask(&shared).await }
    });
    let waiting = slow.called(&shared).await;
    takes(&peer, &shared).await;

    refuses_the_tunnel(&shared, &peer).await;
    waiting.answer(shared.fleet.list()).await;
    asking.await.unwrap();

    assert_eq!(allowed(&shared), turned_away_by(&peer));
    shared.close();
}

#[tokio::test]
async fn a_refusal_repeated_while_an_older_pass_is_under_way_keeps_it_held() {
    let top = tempfile::tempdir().unwrap();
    let peer = Peer::new().await;
    let shared = selected_beside(top.path(), &peer).await;
    tokio::join!(peer.refuse(&shared), ask(&shared));
    crate::fleet::share_soon(&shared);
    let passing = tokio::spawn({
        let shared = Arc::clone(&shared);
        async move { gossip::pass_on(&shared, true).await }
    });
    let passed = peer.called(&shared).await;

    refuses_the_tunnel(&shared, &peer).await;
    assert_eq!(shared.fleet.gossip.pending_len(), 0, "it is no news");
    passed.answer(shared.fleet.list()).await;
    passing.await.unwrap();

    assert_eq!(allowed(&shared), turned_away_by(&peer));
    shared.close();
}

/// A successful pass exchanges memories and retries a member still holding this Machine.
#[tokio::test]
async fn a_member_that_still_holds_it_after_a_pass_that_went_through_is_tried_again() {
    let top = tempfile::tempdir().unwrap();
    let peer = Peer::new().await;
    let shared = selected_beside(top.path(), &peer).await;
    up_for(&shared, TRYING);
    tokio::join!(peer.refuse(&shared), ask(&shared));
    let passing = tokio::spawn({
        let shared = Arc::clone(&shared);
        async move { gossip::pass_on(&shared, true).await }
    });
    let passed = peer.called(&shared).await;
    refuses_the_tunnel(&shared, &peer).await;
    passed.exchanges(shared.fleet.list()).await;
    peer.memories(&shared).await;
    passing.await.unwrap();

    assert_eq!(allowed(&shared), turned_away_by(&peer));
    assert_eq!(shared.fleet.gossip.pending_len(), 1, "it is tried again");
    let retried = async {
        peer.called(&shared)
            .await
            .exchanges(shared.fleet.list())
            .await;
        peer.memories(&shared).await;
    };
    tokio::join!(gossip::pass_on(&shared, true), retried);
    assert_eq!(
        allowed(&shared),
        Err(Held::Unasked),
        "it has to ask its Fleet again"
    );
    shared.close();
}

/// Has `peer` let the app's tunnel of `shared` in.
async fn lets_the_tunnel_in(shared: &Arc<Shared>, peer: &Peer) {
    let channel = shared.config.product.channel;
    let member = async {
        let (stream, _) = peer.listener.accept().await.unwrap();
        ensemblr_fleet::accept(stream, &peer.secret, channel, |_| true)
            .await
            .unwrap();
    };
    let (answer, ()) = tokio::join!(app_tunnel(shared, for_entry(peer)), member);
    assert!(matches!(answer, TunnelAnswer::Open { .. }), "{answer:?}");
}

#[tokio::test]
async fn a_survey_begun_before_a_release_doesnt_count_as_asking_after_it() {
    let top = tempfile::tempdir().unwrap();
    let (peer, slow) = (Peer::new().await, Peer::new().await);
    let shared = selected_beside(top.path(), &peer).await;
    let me = shared.fleet.secret().unwrap().public();
    add_and_select(&shared, slow.entry(), me).await;
    let mut asking = tokio::spawn({
        let shared = Arc::clone(&shared);
        async move { ask(&shared).await }
    });
    peer.rejects(&shared).await;
    let waiting = slow.called(&shared).await;

    refuses_the_tunnel(&shared, &slow).await;
    lets_the_tunnel_in(&shared, &slow).await;
    assert_eq!(allowed(&shared), Err(Held::Unasked), "the release is noted");
    waiting.answer(shared.fleet.list()).await;
    let again = async { tokio::join!(peer.refuse(&shared), takes(&slow, &shared)) };
    tokio::select! {
        biased;
        _ = again => {}
        _ = &mut asking => panic!("the older survey counted"),
    }
    asking.await.unwrap();

    assert_eq!(allowed(&shared), turned_away_by(&peer));
    shared.close();
}

#[tokio::test]
async fn a_pass_queued_before_it_joined_again_notes_no_refusal_of_its_old_key() {
    let top = tempfile::tempdir().unwrap();
    let peer = Peer::new().await;
    let shared = selected_beside(top.path(), &peer).await;
    crate::fleet::share_soon(&shared);
    let mut passing = pin!(gossip::pass_on(&shared, true));
    assert!(
        (&mut passing).now_or_never().is_none(),
        "the pass is queued"
    );
    std::thread::scope(|scope| {
        let elsewhere = scope.spawn(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(change_fleet(&shared, peer.entry()))
        });
        elsewhere.join().unwrap();
    });

    tokio::join!(passing, peer.refuse(&shared));

    assert_eq!(allowed(&shared), Err(Held::Unasked));
    shared.close();
}

#[tokio::test]
async fn a_tunnel_that_passes_carries_the_apps_hello_while_the_change_lock_is_held() {
    let top = tempfile::tempdir().unwrap();
    for held in [false, true] {
        let peer = Peer::new().await;
        let shared = selected_beside(&top.path().join(held.to_string()), &peer).await;
        if held {
            tokio::join!(peer.refuse(&shared), ask(&shared));
        }
        let changing = shared.fleet.change.lock().await;
        let (mut app, serving) = open_tunnel(&shared, &for_entry(&peer)).await;
        let channel = shared.config.product.channel;
        let member = async {
            let (stream, _) = peer.listener.accept().await.unwrap();
            let (_, stream) = ensemblr_fleet::accept(stream, &peer.secret, channel, |_| true)
                .await
                .unwrap();
            let (mut reader, _writer) = stream.into_split();
            let hello: Option<Hello> = read_message(&mut reader).await.unwrap();
            assert!(hello.is_some());
        };
        let greeting = async {
            let answer = answered(&mut app).await;
            let hello = Hello {
                protocol: PROTOCOL_VERSION,
                client: "app".to_owned(),
            };
            write_message(&mut app, &hello).await.unwrap();
            answer
        };

        let (answer, ()) = timeout(PATIENCE, async { tokio::join!(greeting, member) })
            .await
            .expect("the tunnel waited for the change lock");

        assert!(matches!(answer, TunnelAnswer::Open { .. }), "{answer:?}");
        drop(app);
        if held {
            assert_eq!(allowed(&shared), turned_away_by(&peer), "not noted yet");
            drop(changing);
            serving.await.unwrap();
            assert_eq!(allowed(&shared), Err(Held::Unasked));
        } else {
            timeout(PATIENCE, serving)
                .await
                .expect("it had nothing to note")
                .unwrap();
            drop(changing);
        }
        shared.close();
    }
}

#[tokio::test]
async fn a_move_does_not_wait_for_another_repositorys_agents() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let project: ensemblr_core::ProjectId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d01".parse().unwrap();
    shared.state.store().local(|sql| {
        crate::automation::charge::charge(sql, project, Some("example.test/studio/busy"))?;
        sql.execute("INSERT INTO automation_runs (id, project, automation, cause, outcome, queued_at) VALUES (?1, ?2, 'build', 'interval', 'running', 1)", rusqlite::params!["0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d02", project.to_string()])?;
        Ok(())
    }).unwrap();
    assert!(settle::is_running(
        &shared,
        Some("example.test/studio/busy")
    ));
    assert!(!settle::is_running(
        &shared,
        Some("example.test/studio/free")
    ));
}

/// Growing a publication commits its sources and requires a new completed Fleet ask.
#[tokio::test]
async fn growing_asks_the_fleet_again() {
    use ensemblr_core::fleet::automations::TakesFrom;
    let fixture = crate::control::ops::workspace::tests::fixture::Fixture::new().await;
    let shared = &fixture.shared;
    let peer = Peer::new().await;
    let me = join(shared).await;
    add_and_select(shared, peer.entry(), me).await;
    tokio::join!(ask(shared), takes(&peer, shared));
    assert_eq!(allowed(shared), Ok(()));
    let project = *shared.state.records().projects.keys().next().unwrap();
    let sources = std::collections::BTreeSet::from([TakesFrom::LinearTeam {
        organization: "acme".into(),
        id: "studio".into(),
        name: "studio".into(),
    }]);
    crate::automation::pickup::takes::tests::put(shared, project, None, sources).await;
    crate::automation::pickup::takes::before_stop(shared)
        .await
        .unwrap();
    assert_eq!(allowed(shared), Err(Held::Unasked));
    tokio::join!(ask(shared), takes(&peer, shared));
    assert_eq!(allowed(shared), Ok(()));
    shared.close();
}

/// Growth during an unfinished exchange prevents its old admission round from counting.
#[tokio::test]
async fn an_ask_under_way_does_not_count() {
    let top = tempfile::tempdir().unwrap();
    let peer = Peer::new().await;
    let shared = selected_beside(top.path(), &peer).await;
    let mut asking = tokio::spawn({
        let shared = Arc::clone(&shared);
        async move { ask(&shared).await }
    });
    let waiting = peer.called(&shared).await;
    {
        let _change = shared.fleet.change.lock().await;
        super::sources_grew(&shared);
    }
    waiting.answer(shared.fleet.list()).await;
    let next = tokio::select! {
        biased;
        call = timeout(PATIENCE, peer.called(&shared)) => call.unwrap(),
        _ = &mut asking => panic!("the exchange begun before growth counted"),
    };
    assert_eq!(allowed(&shared), Err(Held::Unasked));
    next.answer(shared.fleet.list()).await;
    asking.await.unwrap();
    assert_eq!(allowed(&shared), Ok(()));
    shared.close();
}

/// A delayed confirmation cannot release a new synthetic-zero debt in another scope.
#[tokio::test]
async fn a_stale_give_up_cannot_pay_a_new_repositorys_zero() {
    use ensemblr_core::fleet::automations::{for_repository, stopped};
    let top = tempfile::tempdir().unwrap();
    let (shared, other) = selected_beside_another(top.path());
    let me = shared.fleet.secret().unwrap().public();
    let r = "git.test/acme/website".to_owned();
    let s = "git.test/acme/server".to_owned();
    let list = select(&shared.fleet.list(), &[], Some(other), me).unwrap();
    let list = select(&list, std::slice::from_ref(&r), Some(me), me).unwrap();
    *lock(&shared.fleet.list) = list.clone();
    let shown = answer(&shared, AutomationRequest::Host).await.unwrap();
    let old = shown
        .give_up
        .iter()
        .find(|it| it.machine.key == other)
        .unwrap()
        .scopes
        .clone();
    assert_eq!(old.len(), 1);
    assert_eq!(old[0].stopping.revision, 0);
    let list = stopped(&list, Some(&r), other, old[0].stopping);
    let list = select(&list, std::slice::from_ref(&s), Some(me), me).unwrap();
    *lock(&shared.fleet.list) = list;
    assert_eq!(
        answer(
            &shared,
            AutomationRequest::GiveUpMachine {
                key: other,
                scopes: old
            }
        )
        .await,
        Err(Failure::Automation(AutomationFailure::SelectionChanged))
    );
    assert!(
        stopping(&for_repository(&shared.fleet.list(), Some(&s)))
            .iter()
            .any(|(key, _)| *key == other)
    );
    let shown = answer(&shared, AutomationRequest::Host).await.unwrap();
    let scopes = shown
        .give_up
        .iter()
        .find(|it| it.machine.key == other)
        .unwrap()
        .scopes
        .clone();
    answer(
        &shared,
        AutomationRequest::GiveUpMachine { key: other, scopes },
    )
    .await
    .unwrap();
    let paid = shared.fleet.list();
    assert!(
        !stopping(&for_repository(&paid, Some(&s)))
            .iter()
            .any(|(key, _)| *key == other)
    );
    assert_eq!(selected(&paid), Some(other));
    assert_eq!(paid.automations.get(other).unwrap().stopped, None);
}

/// One confirmation pays each actual stop without stamping a newer pick over another row.
#[tokio::test]
async fn giving_up_a_machine_clears_every_stop_it_owes() {
    use ensemblr_core::fleet::automations::for_repository;
    let top = tempfile::tempdir().unwrap();
    let (shared, other) = selected_beside_another(top.path());
    let me = shared.fleet.secret().unwrap().public();
    let r = "git.test/acme/website".to_owned();
    let list = select(&shared.fleet.list(), &[], Some(other), me).unwrap();
    let list = select(&list, std::slice::from_ref(&r), Some(me), me).unwrap();
    let list = select(&list, &[], Some(me), me).unwrap();
    *lock(&shared.fleet.list) = list;
    let shown = answer(&shared, AutomationRequest::Host).await.unwrap();
    let scopes = shown
        .give_up
        .iter()
        .find(|it| it.machine.key == other)
        .unwrap()
        .scopes
        .clone();
    assert_eq!(scopes.len(), 2);
    assert!(
        scopes
            .iter()
            .any(|it| it.repository.is_some() && it.stopping.revision == 0)
    );
    let duplicate = vec![scopes[0].clone(), scopes[0].clone()];
    assert_eq!(
        answer(
            &shared,
            AutomationRequest::GiveUpMachine {
                key: other,
                scopes: duplicate
            }
        )
        .await,
        Err(Failure::Automation(AutomationFailure::SelectionChanged))
    );
    answer(
        &shared,
        AutomationRequest::GiveUpMachine {
            key: other,
            scopes: scopes.clone(),
        },
    )
    .await
    .unwrap();
    let paid = shared.fleet.list();
    for scope in scopes {
        let row = for_repository(&paid, scope.repository.as_deref());
        assert_eq!(
            row.automations.get(other).unwrap().stopped,
            Some(scope.stopping)
        );
        assert!(!stopping(&row).iter().any(|(key, _)| *key == other));
    }
}

/// Verifies an unselected member skips network waits but a locally pinned scope asks.
#[tokio::test(start_paused = true)]
async fn an_unselected_member_asks_only_after_its_repository_is_selected() {
    use ensemblr_core::fleet::automations::{for_repository, stopped};
    let root = tempfile::tempdir().unwrap();
    let (shared, other) = selected_beside_another(root.path());
    let me = shared.fleet.secret().unwrap().public();
    let list = select(&shared.fleet.list(), &[], Some(other), me).unwrap();
    let list = stopping(&list)
        .into_iter()
        .fold(list, |list, (machine, pick)| {
            stopped(&list, None, machine, pick)
        });
    *lock(&shared.fleet.list) = list.clone();
    let before = Instant::now();
    ask(&shared).await;
    assert!(before.elapsed() < TRYING);
    let list = select(&list, &["git.test/acme/website".into()], Some(me), me).unwrap();
    let list = stopping(&for_repository(&list, Some("git.test/acme/website")))
        .into_iter()
        .fold(list, |list, (machine, pick)| {
            stopped(&list, Some("git.test/acme/website"), machine, pick)
        });
    *lock(&shared.fleet.list) = list;
    assert_eq!(
        super::allowed_for(&shared, Some("git.test/acme/website")),
        Err(Held::Unasked)
    );
    ask(&shared).await;
    assert_eq!(
        super::allowed_for(&shared, Some("git.test/acme/website")),
        Ok(())
    );
    assert!(before.elapsed() >= TRYING);
}

/// A Project's repository without a row of its own is asked about even while
/// the default is held for shared issues.
#[tokio::test]
async fn a_cached_origin_is_asked_while_the_default_shares_issues() {
    use ensemblr_core::fleet::automations::TakesFrom;
    let top = tempfile::tempdir().unwrap();
    let peer = Peer::new().await;
    let shared = selected_beside(top.path(), &peer).await;
    let me = shared.fleet.secret().unwrap().public();
    let theirs = peer.secret.public();
    let (pinned, unlisted) = ("git.test/acme/pinned", "git.test/acme/unlisted");
    let team = |id: &str| {
        std::collections::BTreeSet::from([TakesFrom::LinearTeam {
            organization: "acme".into(),
            id: id.into(),
            name: id.into(),
        }])
    };
    let mut list = select(&shared.fleet.list(), &[pinned.into()], Some(theirs), me).unwrap();
    list.takes.insert(
        me,
        (
            1,
            [
                (String::new(), team("studio")),
                (unlisted.to_owned(), team("other")),
            ]
            .into(),
        ),
    );
    list.takes
        .insert(theirs, (1, [(pinned.to_owned(), team("studio"))].into()));
    *lock(&shared.fleet.list) = list;
    let project = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d01".parse().unwrap();
    lock(&shared.fleet.runner.origins).insert(project, Some(unlisted.to_owned()));
    assert!(matches!(allowed(&shared), Err(Held::SharedIssues { .. })));
    assert_eq!(
        super::allowed_for(&shared, Some(unlisted)),
        Err(Held::Unasked)
    );

    tokio::join!(ask(&shared), takes(&peer, &shared));

    assert_eq!(super::allowed_for(&shared, Some(unlisted)), Ok(()));
    shared.close();
}

/// Verifies a standalone daemon admits a Project without looking up its unreadable clone.
#[tokio::test]
async fn no_fleet_admits_a_project_without_reading_its_repository() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let project = ensemblr_core::ProjectId::from_uuid(uuid::Uuid::now_v7());
    assert_eq!(super::allowed_project(&shared, project), Ok(()));
    shared.close();
}

/// Verifies a Fleet reports unreadable repository identity independently of selection.
#[tokio::test]
async fn a_fleet_reports_an_unreadable_repository() {
    let top = tempfile::tempdir().unwrap();
    let (shared, _) = selected_beside_another(top.path());
    let project = ensemblr_core::ProjectId::from_uuid(uuid::Uuid::now_v7());
    assert_eq!(
        super::allowed_project(&shared, project),
        Err(Held::RepositoryUnreadable)
    );
    shared.close();
}
