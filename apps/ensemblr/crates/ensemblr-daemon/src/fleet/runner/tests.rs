//! What the daemon adds to the rule: asking once after a start and a wake, and
//! a start and a change of the list that never interleave. Two daemons moving
//! the automations are in `automation::tests::machine`.

use std::path::Path;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::fleet::automations::{Held, select, selected};
use ensemblr_core::fleet::{FleetList, FleetMember, MachineKey};
use ensemblr_core::paths::Places;
use ensemblr_fleet::MachineSecret;

use super::{allowed, ask, membership, sleep, still, turn};
use crate::config::Config;
use crate::shared::Shared;
use crate::state::lock;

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

/// A daemon in `top` that is in a Fleet with one other Machine and selected
/// in it, with the other's key.
fn selected_beside_another(top: &Path) -> (Arc<Shared>, MachineKey) {
    let shared = Shared::open(Config {
        harnesses: false,
        ..Config::new(Places::under(top)).without_file_watching()
    })
    .unwrap();
    let secret = MachineSecret::generate().unwrap();
    let (me, other) = (secret.public(), MachineKey([9; 32]));
    let mut list = FleetList::default();
    list.members.insert(me, member(me));
    list.members.insert(other, member(other));
    *lock(&shared.fleet.secret) = Some(Arc::new(secret));
    *lock(&shared.fleet.list) = select(&list, me, me);
    (shared, other)
}

#[tokio::test]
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
