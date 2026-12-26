//! What the daemon adds to the rule: asking once after a start and a wake, and
//! a start and a change of the list that never interleave. Two daemons moving
//! the automations are in `automation::tests::machine`.

use std::net::Ipv4Addr;
use std::path::Path;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::fleet::automations::{Held, select, selected, stopping};
use ensemblr_core::fleet::{FleetList, FleetMember, Listen, ListenSetting, MachineKey};
use ensemblr_core::paths::Places;
use ensemblr_fleet::{FleetReader, FleetWriter, MachineSecret};
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{Hello, HelloReply};
use ensemblr_protocol::{
    AutomationFailure, AutomationRequest, AutomationUpdate, ClientFrame, Failure, FleetRequest,
    FleetResponse, FleetView, Outcome, PROTOCOL_VERSION, RequestId, Response, ServerFrame, Update,
};
use tokio::io::{ReadHalf, WriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{Instant, timeout};

use super::{
    allowed, answer, ask, ask_links, hear, links_heard, membership, reason, settle, sleep, still,
    turn, up_for,
};
use crate::PATIENCE;
use crate::config::Config;
use crate::fleet::{key, requests};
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
    *lock(&shared.fleet.list) = select(&list, me, me);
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
    let list = select(&list, selected, selected);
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
    _reader: FleetReader<ReadHalf<TcpStream>>,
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
            cutover_review_pending: false,
        };
        write_message(&mut writer, &welcome).await.unwrap();
        let merge: Option<ClientFrame> = read_message(&mut reader).await.unwrap();
        Call {
            id: merge.unwrap().id,
            writer,
            _reader: reader,
        }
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
        let view = FleetView {
            me: None,
            list,
            listening: Vec::new(),
            setting: ListenSetting::default(),
            listen_problem: None,
        };
        let frame = ServerFrame::Response {
            id: self.id,
            outcome: Outcome::Ok(Response::Fleet(FleetResponse::View(view))),
        };
        write_message(&mut self.writer, &frame).await.unwrap();
    }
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
        async move { answer(&shared, AutomationRequest::SelectMachine { key }).await }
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
        call.answer(select(&list, theirs, theirs)).await;
    };
    tokio::join!(ask(&shared), hear_of_it);

    assert_eq!(allowed(&shared), Err(Held::Elsewhere { machine: theirs }));
    shared.close();
}

#[tokio::test]
async fn a_member_that_refuses_the_connection_has_answered() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let peer = Peer::new().await;
    let me = join(&shared).await;
    add_and_select(&shared, peer.entry(), me).await;

    let ((), ()) = tokio::join!(peer.refuse(&shared), ask(&shared));

    assert_eq!(allowed(&shared), Ok(()));
    shared.close();
}

#[tokio::test]
async fn a_member_that_answers_and_brings_no_links_keeps_pickup_waiting() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let peer = Peer::new().await;
    let me = join(&shared).await;
    add_and_select(&shared, peer.entry(), me).await;
    up_for(&shared, TRYING);
    let answers_the_list = async {
        let call = peer.called(&shared).await;
        call.answer(shared.fleet.list()).await;
    };

    let asked = async { tokio::join!(ask_links(&shared), answers_the_list) };
    timeout(PATIENCE, asked).await.expect("it asks the member");
    assert!(!links_heard(&shared, &[]), "it hung up before the links");

    let asked = async { tokio::join!(ask_links(&shared), peer.refuse(&shared)) };
    timeout(PATIENCE, asked).await.expect("it asks again");
    assert!(links_heard(&shared, &[]), "it has nothing to exchange");
    shared.close();
}

#[tokio::test(start_paused = true)]
async fn links_are_asked_for_after_a_start_a_wake_and_a_selection() {
    let top = tempfile::tempdir().unwrap();
    let (shared, other) = selected_beside_another(top.path());
    let select_again = || {
        let list = shared.fleet.list();
        let me = selected(&list).unwrap();
        *lock(&shared.fleet.list) = select(&select(&list, other, me), me, me);
    };
    let wake = || sleep(&shared, Duration::from_secs(60));
    let nothing = || {};
    let again: [&dyn Fn(); 3] = [&nothing, &wake, &select_again];
    for again in again {
        again();
        assert!(!links_heard(&shared, &[]));

        ask_links(&shared).await;

        assert!(
            links_heard(&shared, &[]),
            "a Fleet that is away has to work"
        );
    }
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
    assert_eq!(turn(&shared).await.err(), Some(Held::Unasked));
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
    let mut starting = pin!(turn(&shared));
    tokio::select! {
        biased;
        _ = &mut starting => panic!("it didn't wait for the change"),
        () = std::future::ready(()) => {}
    }

    let list = shared.fleet.list();
    let me = selected(&list).unwrap();
    *lock(&shared.fleet.list) = select(&list, other, me);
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
    ] {
        let text = says(held);
        assert!(text.contains(expected), "{text}");
        for leaked in ["Held", "MachineKey", "{", "0909", "Unasked", "WaitingFor"] {
            assert!(!text.contains(leaked), "{text}");
        }
    }
    shared.close();
}
