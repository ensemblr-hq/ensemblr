//! A removed Machine that no member could tell starts nothing, and a member
//! still tells it after a restart (ADR 0279).

use std::time::Duration;

use ensemblr_core::fleet::automations::Held;
use ensemblr_core::fleet::{Listen, ListenSetting};

use super::fixture::{MINUTE, T0, pair};
use super::machine::{Machine, until};
use crate::PATIENCE;
use crate::fleet::runner;
use crate::fleet::tests::quiet;

/// How long a test says a Machine slept, or has been up.
const AWAY: Duration = Duration::from_secs(60);

/// Stops the Fleet's tasks of `machine`, as sleep does: nobody can dial it,
/// and it tells nobody anything by itself.
async fn asleep(machine: &Machine) {
    crate::fleet::stop(machine.daemon.shared(), PATIENCE).await;
}

/// The name of `machine`'s Fleet entry.
async fn name_of(machine: &Machine) -> String {
    machine.client.fleet_view().await.unwrap().me.unwrap().name
}

/// Asserts that `machine` has started nothing and says that `by` turned it
/// away, and no other.
async fn assert_turned_away(machine: &Machine, by: &Machine) {
    let host = machine.host().await;
    let key = by.key().await;
    assert_eq!(machine.runs(), 0, "a removed Machine fired");
    assert_eq!(
        host.held,
        Some(Held::TurnedAway {
            machines: vec![key]
        })
    );
    let named: Vec<String> = host.turned_away.into_iter().map(|it| it.name).collect();
    assert_eq!(named, [name_of(by).await]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_machine_that_a_restarted_member_turns_away_starts_nothing() {
    let (a, b) = (Machine::new("true").await, Machine::new("true").await);
    pair(&a.client, &b.client).await;
    b.keep_port().await;
    let (key_a, key_b) = (a.key().await, b.key().await);
    b.client
        .select_automation_repositories(Vec::new(), Some(key_a), None)
        .await
        .unwrap();
    a.may_start().await;

    quiet(&[&a.daemon, &b.daemon]).await;
    asleep(&a).await;
    b.client.fleet_remove(key_a).await.unwrap();
    b.client
        .select_automation_repositories(Vec::new(), Some(key_b), None)
        .await
        .unwrap();
    let b = b.shut_down().await.start().await;
    runner::sleep(a.daemon.shared(), AWAY);
    a.fixture.tick(T0 + MINUTE).await;

    assert_turned_away(&a, &b).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turned_away_machine_starts_nothing_while_that_member_is_asleep() {
    let (a, b, c) = (
        Machine::new("true").await,
        Machine::new("true").await,
        Machine::new("true").await,
    );
    pair(&a.client, &b.client).await;
    pair(&a.client, &c.client).await;
    pair(&b.client, &c.client).await;
    b.keep_port().await;
    let (key_a, key_b) = (a.key().await, b.key().await);
    b.client
        .select_automation_repositories(Vec::new(), Some(key_a), None)
        .await
        .unwrap();
    a.may_start().await;

    quiet(&[&a.daemon, &b.daemon, &c.daemon]).await;
    asleep(&a).await;
    b.client.fleet_remove(key_a).await.unwrap();
    b.client
        .select_automation_repositories(Vec::new(), Some(key_b), None)
        .await
        .unwrap();
    until("c never heard of the removal", async || {
        let list = c.client.fleet_view().await.unwrap().list;
        list.removed.contains_key(&key_a)
    })
    .await;
    asleep(&c).await;
    let b = b.shut_down().await.start().await;
    runner::sleep(a.daemon.shared(), AWAY);
    a.fixture.tick(T0 + MINUTE).await;
    assert_turned_away(&a, &b).await;

    let by = (key_b, name_of(&b).await);
    let _asleep = b.shut_down().await;
    let a = a.shut_down().await.start().await;
    runner::up_for(a.daemon.shared(), AWAY);
    a.fixture.tick(T0 + 2 * MINUTE).await;

    let host = a.host().await;
    assert_eq!(a.runs(), 0, "the restart forgot who turned it away");
    assert_eq!(
        host.held,
        Some(Held::TurnedAway {
            machines: vec![by.0]
        })
    );
    assert_eq!(host.turned_away[0].name, by.1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_selected_machine_that_never_slept_is_held_by_its_next_round() {
    let (a, b) = (Machine::new("true").await, Machine::new("true").await);
    let nowhere = ListenSetting {
        mode: Listen::Off,
        port: None,
    };
    a.client.fleet_set_listen(nowhere).await.unwrap();
    pair(&a.client, &b.client).await;
    let key_a = a.key().await;
    a.client
        .select_automation_repositories(Vec::new(), Some(key_a), None)
        .await
        .unwrap();
    a.may_start().await;
    quiet(&[&a.daemon, &b.daemon]).await;

    b.client.fleet_remove(key_a).await.unwrap();
    quiet(&[&b.daemon]).await;
    crate::fleet::share_soon(a.daemon.shared());
    quiet(&[&a.daemon]).await;
    a.fixture.tick(T0 + MINUTE).await;

    assert_turned_away(&a, &b).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restarted_member_tells_the_removed_machine_which_leaves() {
    let (a, b) = (Machine::new("true").await, Machine::new("true").await);
    pair(&a.client, &b.client).await;
    a.keep_port().await;
    let key_a = a.key().await;
    quiet(&[&a.daemon, &b.daemon]).await;

    let a = a.shut_down().await;
    b.client.fleet_remove(key_a).await.unwrap();
    quiet(&[&b.daemon]).await;
    let b = b.shut_down().await;
    let a = a.start().await;
    let b = b.start().await;

    until("the removed Machine never left", async || {
        !a.host().await.fleet
    })
    .await;
    quiet(&[&b.daemon]).await;
    assert_eq!(
        b.daemon.shared().fleet.gossip_pending(),
        0,
        "nobody is left to tell"
    );
}
