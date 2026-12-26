//! "Two Machines join through the SSH route and the app reaches both over the
//! Fleet's connection" (phase 19, D5): the Fleet line of the phase's
//! Done-when, with a real `sshd` on loopback in the middle.
//!
//! The app's own Machine, A, is a daemon in this process that the app talks
//! to by its socket. The other Machine, B, is a daemon the app reaches only
//! through `ssh` and `ensemblr daemon pipe` (ADR 0193): that is the route
//! "Add to my Fleet" runs over. Once both have joined, the same app reaches B
//! by the Fleet's own connection, and an app on B reaches A.
//!
//! The `sshd` harness is `support`'s, shared with `pipe_over_ssh`.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::net::Ipv4Addr;
use std::sync::Arc;

use ensemblr_client::{Client, FleetDial, Listen, ListenSetting, fleet};
use ensemblr_core::paths::Places;
use ensemblr_daemon::{Config, Daemon};
use tokio::time::timeout;

use crate::support::{PATIENCE, World};

/// Returns A's places: the app's own Machine.
fn near_places(world: &World) -> Places {
    Places::under(&world.dir().join("near"))
}

/// A daemon in this process on `places`, with its key in memory.
async fn daemon(places: Places) -> Daemon {
    let config = Config {
        harnesses: false,
        ..Config::new(places)
    };
    Daemon::start(config).await.unwrap()
}

/// Listening on loopback at any port, so no test owns a fixed port.
async fn listen_on_loopback(client: &Client) {
    client
        .fleet_set_listen(ListenSetting {
            mode: Listen::Addresses(vec![Ipv4Addr::LOCALHOST.into()]),
            port: Some(0),
        })
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn two_machines_join_through_ssh_and_the_app_reaches_both_over_the_fleet() {
    let Some(world) = World::new().await else {
        return;
    };
    let near = daemon(near_places(&world)).await;
    let far = daemon(world.far()).await;
    let app = Client::connect(near.socket(), "fleet over ssh test")
        .await
        .unwrap();
    let over_ssh = world.connect(&world.pipe_command()).await.unwrap();
    assert!(
        over_ssh.route().starts_with("ssh://"),
        "B is reached over SSH: {}",
        over_ssh.route()
    );
    listen_on_loopback(&app).await;
    listen_on_loopback(&over_ssh).await;

    // "Add to my Fleet": both join, each merges the other's list.
    let b_entry = fleet::join(&app, &over_ssh).await.unwrap();

    let a_entry = app.fleet_view().await.unwrap().me.unwrap();
    assert_ne!(a_entry.key, b_entry.key);
    assert_eq!(
        b_entry.environment,
        over_ssh.status().await.unwrap().environment
    );
    for client in [&app, &over_ssh] {
        let view = client.fleet_view().await.unwrap();
        assert!(view.list.members.contains_key(&a_entry.key));
        assert!(view.list.members.contains_key(&b_entry.key));
        assert_eq!(view.listening.len(), 1);
    }
    // B's daemon, reached only over SSH, learned A's entry from the merge.
    let b_view = over_ssh.fleet_view().await.unwrap();
    assert_eq!(b_view.list.members[&a_entry.key].name, a_entry.name);

    // The app now reaches B by the Fleet's connection, not by SSH: through
    // its own daemon's tunnel socket.
    let by_fleet = FleetDial {
        tunnel: near_places(&world).fleet_tunnel_socket(),
        member: b_entry.clone(),
    };
    let to_b = timeout(PATIENCE, Client::dial(Arc::new(by_fleet), "fleet test"))
        .await
        .unwrap()
        .unwrap();
    assert!(to_b.route().starts_with("fleet://"), "{}", to_b.route());
    assert_eq!(
        to_b.status().await.unwrap().environment,
        b_entry.environment
    );

    // An app on B's Machine reaches A the same way.
    let to_a = Client::dial(
        Arc::new(FleetDial {
            tunnel: world.far().fleet_tunnel_socket(),
            member: a_entry.clone(),
        }),
        "fleet test",
    )
    .await
    .unwrap();
    assert_eq!(
        to_a.status().await.unwrap().environment,
        a_entry.environment
    );

    drop((to_a, to_b, over_ssh));
    near.shutdown().await;
    far.shutdown().await;
}
