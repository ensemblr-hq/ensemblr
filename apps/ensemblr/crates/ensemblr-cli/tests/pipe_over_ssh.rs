//! `ensemblr daemon pipe` over a real `sshd` on loopback (ADR 0193, phase
//! 19 part B3). Everything lives in a temporary folder: the host and user
//! keys come from `ssh-keygen`, the client reads `-F <its own config>` and
//! a known-hosts file of its own, with no agent and only the test's keys,
//! so nothing reads `~/.ssh`, `/etc/ssh` or the real Ensemblr folders.
//!
//! Without `sshd` and `ssh-keygen` a test skips, unless
//! `ENSEMBLR_REQUIRE_SSHD` is set, as `just signoff` sets it.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use ensemblr_client::{Askpass, Client, ClientError, Dial, DialError, Older, SshDial, SshTarget};
use ensemblr_core::paths::Places;
use ensemblr_daemon::{Config, Daemon};
use ensemblr_protocol::PROTOCOL_VERSION;
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{Hello, HelloReply};
use tempfile::TempDir;
use tokio::net::{TcpStream, UnixListener};
use tokio::time::{sleep, timeout};

const PATIENCE: Duration = Duration::from_secs(60);
const PASSPHRASE: &str = "correct horse";

/// A program named `name` on `PATH` or in the system's `sbin` folders.
fn find(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&path)
        .chain([PathBuf::from("/usr/sbin"), PathBuf::from("/usr/bin")])
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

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

/// One `sshd`, its keys and the client's files, all in `directory`.
struct World {
    /// Short, so `ssh`'s control sockets would fit macOS's 104 bytes.
    directory: TempDir,
    sshd: Child,
    port: u16,
    user: String,
    key: PathBuf,
    passphrase_key: PathBuf,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = self.sshd.kill();
        let _ = self.sshd.wait();
    }
}

impl World {
    /// The world, or `None` when this machine has no `sshd` and nothing
    /// requires one.
    async fn new() -> Option<Self> {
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
        let sshd = Command::new(sshd)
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
            sshd,
            port,
            user,
            key,
            passphrase_key,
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

    /// Where the far side's places are: `ensemblr daemon pipe` is run with
    /// these, and so is the daemon.
    fn places(&self) -> Places {
        Places::under(&self.dir().join("far"))
    }

    fn dial(&self, identity: &Path, command: &str, askpass: Option<Askpass>) -> SshDial {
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
    fn pipe_command(&self) -> String {
        let dirs = self.dir().join("far");
        format!(
            "env ENSEMBLR_NEXT_DIRS={} {} daemon pipe",
            dirs.display(),
            env!("CARGO_BIN_EXE_ensemblr")
        )
    }

    async fn connect(&self, command: &str) -> Result<Client, ClientError> {
        let dial = self.dial(&self.key, command, None);
        timeout(PATIENCE, Client::dial(Arc::new(dial), "test"))
            .await
            .unwrap()
    }
}

/// A daemon in this process on the far places.
async fn daemon(world: &World) -> Daemon {
    let config = Config {
        harnesses: false,
        ..Config::new(world.places())
    };
    Daemon::start(config).await.unwrap()
}

/// Something on the far socket that answers every handshake with
/// `Rejected { protocol }`.
fn refuse_with(world: &World, protocol: u32) {
    let socket = world.places().socket;
    fs::create_dir_all(socket.parent().unwrap()).unwrap();
    let listener = UnixListener::bind(&socket).unwrap();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let _hello: Option<Hello> = read_message(&mut stream).await.unwrap_or(None);
                let reply = HelloReply::Rejected {
                    protocol,
                    reason: "protocol_mismatch".to_owned(),
                };
                let _ = write_message(&mut stream, &reply).await;
            });
        }
    });
}

#[tokio::test]
async fn a_daemon_over_ssh_answers() {
    let Some(world) = World::new().await else {
        return;
    };
    let daemon = daemon(&world).await;

    let client = world.connect(&world.pipe_command()).await.unwrap();

    assert_eq!(
        client.route(),
        format!("ssh://{}@127.0.0.1:{}", world.user, world.port)
    );
    assert!(client.status().await.is_ok());
    drop(client);
    daemon.shutdown().await;
}

#[tokio::test]
async fn an_older_environment_is_named() {
    let Some(world) = World::new().await else {
        return;
    };
    refuse_with(&world, PROTOCOL_VERSION - 1);

    let error = world.connect(&world.pipe_command()).await.unwrap_err();

    assert!(
        matches!(error, ClientError::Incompatible { .. }),
        "{error:?}"
    );
    assert_eq!(error.older(), Some(Older::Environment));
}

#[tokio::test]
async fn an_older_app_is_named() {
    let Some(world) = World::new().await else {
        return;
    };
    refuse_with(&world, PROTOCOL_VERSION + 1);

    let error = world.connect(&world.pipe_command()).await.unwrap_err();

    assert_eq!(error.older(), Some(Older::App));
}

#[tokio::test]
async fn a_cli_without_pipe_is_named_older() {
    let Some(world) = World::new().await else {
        return;
    };

    let error = world
        .connect("sh -c 'echo \"error: unrecognized subcommand pipe\" >&2; exit 2'")
        .await
        .unwrap_err();

    assert!(
        matches!(error, ClientError::Unroutable(DialError::NoPipe { .. })),
        "{error:?}"
    );
}

#[tokio::test]
async fn shell_noise_before_the_banner_is_skipped() {
    let Some(world) = World::new().await else {
        return;
    };
    let daemon = daemon(&world).await;
    let command = format!(
        "echo noise one; echo noise two; echo noise three; exec {}",
        world.pipe_command()
    );

    let client = world.connect(&command).await.unwrap();

    assert!(client.status().await.is_ok());
    drop(client);
    daemon.shutdown().await;
}

#[tokio::test]
async fn a_failing_pipe_reports_its_failure() {
    let Some(world) = World::new().await else {
        return;
    };
    // A banner of the failed kind, as `ensemblr daemon pipe` writes it.
    let command =
        r#"echo 'ENSEMBLR-PIPE-FAILED {"kind":"spawn","message":"nope","log_tail":["a"]}'; exit 1"#;

    let error = world.connect(command).await.unwrap_err();

    assert!(
        matches!(&error, ClientError::Unroutable(DialError::Pipe { failure, .. }) if failure.kind == "spawn" && failure.log_tail == ["a"]),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_passphrase_reaches_ssh_through_askpass() {
    let Some(world) = World::new().await else {
        return;
    };
    let daemon = daemon(&world).await;
    let program = world.dir().join("askpass.sh");
    fs::write(
        &program,
        format!("#!/bin/sh\nprintf '%s\\n' '{PASSPHRASE}'\n"),
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let askpass = Askpass {
        program,
        variable: (
            "ENSEMBLR_NEXT_ASKPASS".to_owned(),
            "socket\ttoken".to_owned(),
        ),
    };

    // Without askpass `ssh` may not ask, so the key it can't open fails.
    let refused = Client::dial(
        Arc::new(world.dial(&world.passphrase_key, &world.pipe_command(), None)),
        "test",
    )
    .await
    .unwrap_err();
    assert!(
        matches!(refused, ClientError::Unroutable(DialError::Ssh { .. })),
        "{refused:?}"
    );

    let dial: Arc<dyn Dial> =
        Arc::new(world.dial(&world.passphrase_key, &world.pipe_command(), Some(askpass)));
    let client = timeout(PATIENCE, Client::dial(dial, "test"))
        .await
        .unwrap()
        .unwrap();

    assert!(client.status().await.is_ok());
    drop(client);
    daemon.shutdown().await;
}
