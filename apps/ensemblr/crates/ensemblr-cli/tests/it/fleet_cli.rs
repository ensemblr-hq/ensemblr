//! `ensemblr fleet list|remove|addresses|listen|hostname` against a daemon
//! in this process (phase 19, part D3): each prints what the daemon's Fleet
//! holds, and a change goes through its requests.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::net::Ipv4Addr;
use std::path::Path;
use std::process::{Output, Stdio};
use std::time::Duration;

use ensemblr_client::{Client, Listen, ListenSetting};
use ensemblr_core::paths::Places;
use ensemblr_daemon::{Config, Daemon};
use tokio::process::Command;
use tokio::time::timeout;

/// Long enough for a slow machine, short enough that a hang fails the test.
const PATIENCE: Duration = Duration::from_secs(20);

/// Runs `ensemblr --socket <socket> <arguments>` without the `ENSEMBLR_*`
/// variables this process inherited.
async fn ensemblr(socket: &Path, arguments: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ensemblr"));
    let inherited: Vec<_> = std::env::vars_os()
        .map(|(name, _)| name)
        .filter(|name| name.as_encoded_bytes().starts_with(b"ENSEMBLR_"))
        .collect();
    for name in inherited {
        command.env_remove(name);
    }
    command
        .arg("--socket")
        .arg(socket)
        .args(arguments)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    timeout(PATIENCE, command.output()).await.unwrap().unwrap()
}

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

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_outside_a_fleet_says_so_and_one_inside_lists_itself() {
    let directory = tempfile::tempdir().unwrap();
    let daemon = Daemon::start(Config {
        harnesses: false,
        ..Config::new(Places::under(directory.path()))
    })
    .await
    .unwrap();
    let socket = daemon.socket().to_owned();

    let before = ensemblr(&socket, &["fleet", "list"]).await;
    assert!(before.status.success(), "{}", stderr(&before));
    assert!(
        stdout(&before).contains("isn't in a Fleet"),
        "{}",
        stdout(&before)
    );

    // Joining is an app's step; the test takes it through the client.
    let client = Client::connect(socket.clone(), "fleet-cli-test")
        .await
        .unwrap();
    listen_on_loopback(&client).await;
    let me = client.fleet_join().await.unwrap();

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
    let directory = tempfile::tempdir().unwrap();
    let daemon = Daemon::start(Config {
        harnesses: false,
        ..Config::new(Places::under(directory.path()))
    })
    .await
    .unwrap();
    let socket = daemon.socket().to_owned();
    let client = Client::connect(socket.clone(), "fleet-cli-test")
        .await
        .unwrap();
    listen_on_loopback(&client).await;
    client.fleet_join().await.unwrap();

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
    let directory = tempfile::tempdir().unwrap();
    let daemon = Daemon::start(Config {
        harnesses: false,
        ..Config::new(Places::under(directory.path()))
    })
    .await
    .unwrap();
    let socket = daemon.socket().to_owned();
    let client = Client::connect(socket.clone(), "fleet-cli-test")
        .await
        .unwrap();
    listen_on_loopback(&client).await;
    let me = client.fleet_join().await.unwrap();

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
