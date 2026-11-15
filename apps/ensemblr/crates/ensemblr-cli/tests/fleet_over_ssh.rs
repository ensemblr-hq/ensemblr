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
//! The `sshd` harness is `pipe_over_ssh.rs`'s (phase 19 part B3), cut down to
//! what this test uses: the host and user keys come from `ssh-keygen`, the
//! client reads `-F <its own config>` and a known-hosts file of its own, with
//! no agent, so nothing reads `~/.ssh`, `/etc/ssh` or the real Ensemblr
//! folders. Without `sshd` and `ssh-keygen` the test skips, unless
//! `ENSEMBLR_REQUIRE_SSHD` is set, as `just signoff` sets it.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::env;
use std::fs;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use ensemblr_client::{Client, FleetDial, Listen, ListenSetting, SshDial, SshTarget, fleet};
use ensemblr_core::paths::Places;
use ensemblr_daemon::{Config, Daemon};
use tempfile::TempDir;
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};

const PATIENCE: Duration = Duration::from_secs(60);

/// A program named `name` on `PATH` or in the system's `sbin` folders.
fn find(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&path)
        .chain([PathBuf::from("/usr/sbin"), PathBuf::from("/usr/bin")])
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

fn keygen(directory: &Path, name: &str) -> PathBuf {
    let key = directory.join(name);
    let status = Command::new(find("ssh-keygen").unwrap())
        .args(["-q", "-t", "ed25519", "-N", "", "-C", name, "-f"])
        .arg(&key)
        .status()
        .unwrap();
    assert!(status.success(), "ssh-keygen {name}");
    key
}

/// One `sshd`, its keys and the client's files, all in `directory`.
struct Sshd {
    /// Short, so the daemons' sockets fit macOS's 104 bytes.
    directory: TempDir,
    child: Child,
    port: u16,
    user: String,
    key: PathBuf,
}

impl Drop for Sshd {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Sshd {
    /// The `sshd`, or `None` when this machine has none and nothing
    /// requires one.
    async fn start() -> Option<Self> {
        let (Some(sshd), Some(_)) = (find("sshd"), find("ssh-keygen")) else {
            assert!(
                env::var_os("ENSEMBLR_REQUIRE_SSHD").is_none(),
                "ENSEMBLR_REQUIRE_SSHD is set but sshd or ssh-keygen isn't on PATH"
            );
            eprintln!("skipping: no sshd and ssh-keygen on PATH");
            return None;
        };
        let directory = tempfile::Builder::new()
            .prefix("ens-fleet-")
            .tempdir_in("/tmp")
            .unwrap();
        let dir = directory.path();
        let host_key = keygen(dir, "host_key");
        let key = keygen(dir, "user_key");
        fs::write(
            dir.join("authorized_keys"),
            fs::read_to_string(dir.join("user_key.pub")).unwrap(),
        )
        .unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        fs::write(
            dir.join("sshd_config"),
            format!(
                "Port {port}\nListenAddress 127.0.0.1\nHostKey {}\nAuthorizedKeysFile {}\n\
                 PidFile {}\nUsePAM no\nStrictModes no\nPasswordAuthentication no\n\
                 KbdInteractiveAuthentication no\nPubkeyAuthentication yes\n",
                host_key.display(),
                dir.join("authorized_keys").display(),
                dir.join("sshd.pid").display(),
            ),
        )
        .unwrap();
        fs::write(
            dir.join("ssh_config"),
            "Host *\n  StrictHostKeyChecking accept-new\n  GlobalKnownHostsFile /dev/null\n",
        )
        .unwrap();
        let child = Command::new(sshd)
            .args(["-D", "-e", "-f"])
            .arg(dir.join("sshd_config"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let user = String::from_utf8(Command::new("id").arg("-un").output().unwrap().stdout)
            .unwrap()
            .trim()
            .to_owned();
        let world = Self {
            directory,
            child,
            port,
            user,
            key,
        };
        for _ in 0..200 {
            if TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
                return Some(world);
            }
            sleep(Duration::from_millis(50)).await;
        }
        panic!("sshd never listened on {port}");
    }

    fn dir(&self) -> &Path {
        self.directory.path()
    }

    /// B's places: `ensemblr daemon pipe` is run with these, and so is B's
    /// daemon.
    fn far(&self) -> Places {
        Places::under(&self.dir().join("far"))
    }

    /// A's places: the app's own Machine.
    fn near(&self) -> Places {
        Places::under(&self.dir().join("near"))
    }

    /// The app's client of B, through `ssh` and `ensemblr daemon pipe`.
    async fn over_ssh(&self) -> Client {
        let command = format!(
            "env ENSEMBLR_NEXT_DIRS={} {} daemon pipe",
            self.dir().join("far").display(),
            env!("CARGO_BIN_EXE_ensemblr")
        );
        let dial = SshDial {
            target: SshTarget {
                host: "127.0.0.1".to_owned(),
                user: Some(self.user.clone()),
                port: Some(self.port),
                identity: Some(self.key.clone()),
            },
            command: Some(command),
            askpass: None,
            config_file: Some(self.dir().join("ssh_config")),
            options: [
                format!(
                    "UserKnownHostsFile={}",
                    self.dir().join("known_hosts").display()
                ),
                "IdentitiesOnly=yes".to_owned(),
                "IdentityAgent=none".to_owned(),
                "ControlMaster=no".to_owned(),
                "ControlPersist=no".to_owned(),
            ]
            .to_vec(),
            control_dir: ensemblr_client::ssh_control_dir(&self.dir().join("ssh")),
        };
        timeout(
            PATIENCE,
            Client::dial(Arc::new(dial), "fleet over ssh test"),
        )
        .await
        .unwrap()
        .unwrap()
    }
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
    let Some(sshd) = Sshd::start().await else {
        return;
    };
    let near = daemon(sshd.near()).await;
    let far = daemon(sshd.far()).await;
    let app = Client::connect(near.socket(), "fleet over ssh test")
        .await
        .unwrap();
    let over_ssh = sshd.over_ssh().await;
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
        tunnel: sshd.near().fleet_tunnel_socket(),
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
            tunnel: sshd.far().fleet_tunnel_socket(),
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
