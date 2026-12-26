//! `ensemblr fleet list|remove|addresses|listen|hostname` against a daemon
//! in this process (phase 19, part D3): each prints what the daemon's Fleet
//! holds, and a change goes through its requests.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::process::Output;

use ensemblr_client::{Client, FleetMember, Listen, ListenSetting};
use ensemblr_core::paths::Places;
use ensemblr_daemon::{Config, Daemon};
use tempfile::TempDir;

use crate::cli::{ensemblr, stderr};
use crate::config_cli::stdout;

/// Configures `client` to join using an ephemeral loopback port.
async fn listen_on_loopback(client: &Client) {
    client
        .fleet_set_listen(ListenSetting {
            mode: Listen::Addresses(vec![Ipv4Addr::LOCALHOST.into()]),
            port: Some(0),
        })
        .await
        .unwrap();
}

/// Starts a daemon without Harnesses on places in a new temporary directory.
/// Returns the directory, the daemon and its socket.
async fn scratch() -> (TempDir, Daemon, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let daemon = Daemon::start(Config {
        harnesses: false,
        ..Config::new(Places::under(directory.path()))
    })
    .await
    .unwrap();
    let socket = daemon.socket().to_owned();
    (directory, daemon, socket)
}

/// Connects to the daemon at `socket` and takes it into a Fleet of its own.
/// Returns the client and this Machine as the Fleet's member.
async fn join(socket: &Path) -> (Client, FleetMember) {
    let client = Client::connect(socket.to_owned(), "fleet-cli-test")
        .await
        .unwrap();
    listen_on_loopback(&client).await;
    let me = client.fleet_join().await.unwrap();
    (client, me)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_outside_a_fleet_says_so_and_one_inside_lists_itself() {
    let (_directory, _daemon, socket) = scratch().await;

    let before = ensemblr(&socket, &["fleet", "list"]).await;
    assert!(before.status.success(), "{}", stderr(&before));
    assert!(
        stdout(&before).contains("isn't in a Fleet"),
        "{}",
        stdout(&before)
    );

    // Joining is an app's step; the test takes it through the client.
    let (_client, me) = join(&socket).await;

    let after = ensemblr(&socket, &["fleet", "list"]).await;
    let text = stdout(&after);
    assert!(after.status.success(), "{}", stderr(&after));
    assert!(
        text.contains(&me.name) && text.contains("(this Machine)"),
        "{text}"
    );
    assert!(text.contains(&me.key.fingerprint()), "{text}");

    let json = ensemblr(&socket, &["fleet", "list", "--json"]).await;
    assert!(
        stdout(&json).contains(&me.key.to_hex()),
        "{}",
        stdout(&json)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn listen_hostname_and_addresses_go_through_the_daemon() {
    let (_directory, _daemon, socket) = scratch().await;
    let (_client, _) = join(&socket).await;

    let off = ensemblr(&socket, &["fleet", "listen", "off"]).await;
    let host = ensemblr(&socket, &["fleet", "hostname", "add", "mini.example.com"]).await;
    let bad = ensemblr(&socket, &["fleet", "hostname", "add", "not a host"]).await;
    let typo = ensemblr(&socket, &["fleet", "hostname", "remove", "typo.example.com"]).await;
    let addresses = ensemblr(&socket, &["fleet", "addresses"]).await;

    assert!(!typo.status.success(), "{}", stdout(&typo));
    assert!(
        stderr(&typo).contains("isn't one of"),
        "{}",
        stderr(&typo)
    );
    assert!(off.status.success(), "{}", stderr(&off));
    assert!(stdout(&off).contains("nowhere"), "{}", stdout(&off));
    assert!(host.status.success(), "{}", stderr(&host));
    assert!(!bad.status.success());
    let text = stdout(&addresses);
    assert!(text.contains("Listens: nowhere"), "{text}");
    assert!(text.contains("mini.example.com"), "{text}");
}

#[tokio::test(flavor = "multi_thread")]
async fn removing_takes_a_name_or_a_fingerprint_and_leaving_is_removing_itself() {
    let (_directory, _daemon, socket) = scratch().await;
    let (_client, me) = join(&socket).await;

    let unknown = ensemblr(&socket, &["fleet", "remove", "--yes", "nobody"]).await;
    let left = ensemblr(&socket, &["fleet", "remove", "--yes", &me.name]).await;

    assert!(!unknown.status.success());
    assert!(
        stderr(&unknown).contains("no member"),
        "{}",
        stderr(&unknown)
    );
    assert!(left.status.success(), "{}", stderr(&left));
    assert!(
        stdout(&left).contains("left the Fleet"),
        "{}",
        stdout(&left)
    );
}
