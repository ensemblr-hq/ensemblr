//! What the integration tests share: the `sshd` harness. One `sshd` on
//! loopback with everything in a temporary folder, so nothing reads
//! `~/.ssh`, `/etc/ssh` or the real Ensemblr folders.
//!
//! Without `sshd` and `ssh-keygen` a test skips, unless
//! `ENSEMBLR_REQUIRE_SSHD` is set, as `just signoff` sets it.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use ensemblr_client::{Askpass, Client, ClientError, SshDial, SshTarget};
use ensemblr_core::paths::Places;
use tempfile::TempDir;
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};

/// The longest a connection through `ssh` may take before the test fails.
pub(crate) const PATIENCE: Duration = Duration::from_secs(60);

/// What unlocks [`World::passphrase_key`].
pub(crate) const PASSPHRASE: &str = "correct horse";

/// A program named `name` on `PATH` or in the system's `sbin` folders.
fn find(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&path)
        .chain([PathBuf::from("/usr/sbin"), PathBuf::from("/usr/bin")])
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

/// Writes an ed25519 key pair named `name` in `directory`, locked with
/// `passphrase` unless it is empty, and returns the private key's path.
fn keygen(directory: &Path, name: &str, passphrase: &str) -> PathBuf {
    let key = directory.join(name);
    let status = Command::new(find("ssh-keygen").unwrap())
        .args(["-q", "-t", "ed25519", "-N", passphrase, "-C", name, "-f"])
        .arg(&key)
        .status()
        .unwrap();
    assert!(status.success(), "ssh-keygen {name}");
    key
}

/// Starts `sshd` from `directory`, retrying ports supplied by `port` after bind races.
/// Returns its child and port only after that child reports listening and stays alive.
/// Panics on other startup failures or if the shared patience deadline expires.
async fn listen(sshd: &Path, directory: &Path, mut port: impl FnMut() -> u16) -> (Child, u16) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let port = port();
        let log = tempfile::NamedTempFile::new_in(directory).unwrap();
        let mut child = Command::new(sshd)
            .args(["-D", "-e", "-p", &port.to_string(), "-f"])
            .arg(directory.join("sshd_config"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::from(log.reopen().unwrap()))
            .spawn()
            .unwrap();
        loop {
            let status = child.try_wait().unwrap();
            let output = fs::read_to_string(log.path()).unwrap();
            if let Some(status) = status {
                assert!(
                    output.contains("Address already in use"),
                    "sshd exited {status}: {output}"
                );
                break;
            }
            if output.contains(&format!("Server listening on 127.0.0.1 port {port}."))
                && TcpStream::connect(("127.0.0.1", port)).await.is_ok()
                && child.try_wait().unwrap().is_none()
            {
                return (child, port);
            }
            if tokio::time::Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("sshd never listened on {port}: {output}");
            }
            sleep(Duration::from_millis(20)).await;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "sshd could not claim a port"
        );
    }
}

/// Picks an ephemeral loopback port; the listener must still claim it itself.
fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// A different listener must not make a failed sshd look ready.
#[tokio::test]
async fn sshd_retries_a_port_held_by_another_listener() {
    let Some(world) = World::new().await else {
        return;
    };
    let mut first = true;
    let (mut child, port) = listen(&find("sshd").unwrap(), world.dir(), || {
        if std::mem::take(&mut first) {
            world.port
        } else {
            free_port()
        }
    })
    .await;
    let running = child.try_wait().unwrap().is_none();
    let _ = child.kill();
    let _ = child.wait();
    assert_ne!(port, world.port);
    assert!(running);
}

/// One `sshd`, its keys and the client's files, all in `directory`.
pub(crate) struct World {
    /// Short, so `ssh`'s control sockets would fit macOS's 104 bytes.
    directory: TempDir,
    sshd: Child,
    pub(crate) port: u16,
    pub(crate) user: String,
    pub(crate) key: PathBuf,
    pub(crate) passphrase_key: PathBuf,
}

impl Drop for World {
    /// Stops the `sshd`.
    fn drop(&mut self) {
        let _ = self.sshd.kill();
        let _ = self.sshd.wait();
    }
}

impl World {
    /// The world, or `None` when this machine has no `sshd` and nothing
    /// requires one.
    pub(crate) async fn new() -> Option<Self> {
        let (Some(sshd), Some(_)) = (find("sshd"), find("ssh-keygen")) else {
            assert!(
                env::var_os("ENSEMBLR_REQUIRE_SSHD").is_none(),
                "ENSEMBLR_REQUIRE_SSHD is set but sshd or ssh-keygen isn't on PATH"
            );
            eprintln!("skipping: no sshd and ssh-keygen on PATH");
            return None;
        };
        let directory = tempfile::Builder::new()
            .prefix("ens-ssh-")
            .tempdir_in("/tmp")
            .unwrap();
        let dir = directory.path();
        let host_key = keygen(dir, "host_key", "");
        let key = keygen(dir, "user_key", "");
        let passphrase_key = keygen(dir, "pass_key", PASSPHRASE);
        let authorized = ["user_key.pub", "pass_key.pub"]
            .iter()
            .map(|name| fs::read_to_string(dir.join(name)).unwrap())
            .collect::<String>();
        fs::write(dir.join("authorized_keys"), authorized).unwrap();
        fs::write(
            dir.join("sshd_config"),
            format!(
                "ListenAddress 127.0.0.1\nHostKey {}\nAuthorizedKeysFile {}\n\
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
        let (sshd, port) = listen(&sshd, dir, free_port).await;
        let user = String::from_utf8(Command::new("id").arg("-un").output().unwrap().stdout)
            .unwrap()
            .trim()
            .to_owned();
        let world = Self {
            directory,
            sshd,
            port,
            user,
            key,
            passphrase_key,
        };
        Some(world)
    }

    /// Returns the folder that holds all the world's files.
    pub(crate) fn dir(&self) -> &Path {
        self.directory.path()
    }

    /// Where the far side's places are: `ensemblr daemon pipe` is run with
    /// these, and so is the daemon.
    pub(crate) fn far(&self) -> Places {
        Places::under(&self.dir().join("far"))
    }

    /// Returns how to reach the `sshd` with the key at `identity`, running
    /// `command` there and asking `askpass` for a passphrase.
    pub(crate) fn dial(&self, identity: &Path, command: &str, askpass: Option<Askpass>) -> SshDial {
        SshDial {
            target: SshTarget {
                host: "127.0.0.1".to_owned(),
                user: Some(self.user.clone()),
                port: Some(self.port),
                identity: Some(identity.to_owned()),
            },
            command: Some(command.to_owned()),
            askpass,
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
        }
    }

    /// `ensemblr daemon pipe` with the far side's places.
    pub(crate) fn pipe_command(&self) -> String {
        let dirs = self.dir().join("far");
        format!(
            "env ENSEMBLR_DIRS={} {} daemon pipe",
            dirs.display(),
            env!("CARGO_BIN_EXE_ensemblr")
        )
    }

    /// Connects a client that runs `command` over `ssh` with [`World::key`].
    ///
    /// # Errors
    ///
    /// What [`Client::dial`] reports.
    pub(crate) async fn connect(&self, command: &str) -> Result<Client, ClientError> {
        let dial = self.dial(&self.key, command, None);
        timeout(PATIENCE, Client::dial(Arc::new(dial), "test"))
            .await
            .unwrap()
    }
}
