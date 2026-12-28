//! Starting the daemon: the systemd unit, refusals and the AppImage's folders.

use std::os::unix::fs::symlink;
use std::path::Path;
use std::time::Duration;

use ensemblr_core::paths::{Env, Platform, resolve};
use ensemblr_core::product::{Channel, Product, UpdatePolicy};

use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{Hello, HelloReply};
use ensemblr_protocol::start::{StartRefusal, write_refusal};

use super::{daemon_program, extract_base, matches_launchd_defaults, new_unpack_dir, stopped};
use crate::ClientError;

/// Guards against a hang only.
const PATIENCE: Duration = Duration::from_secs(10);

/// A temporary install: a fake `systemctl` that logs its calls, and a
/// daemon program that leaves `spawned` behind when something runs it.
struct Machine {
    directory: tempfile::TempDir,
    places: ensemblr_core::paths::Places,
    daemon: std::path::PathBuf,
    unit: super::Unit,
}

impl Machine {
    /// A machine whose `systemctl` answers each verb with the shell lines in `verbs`.
    fn new(verbs: &str) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let daemon = script(
            &directory.path().join("ensemblr-daemon"),
            "touch \"$(dirname \"$0\")/spawned\"; exit 3",
        );
        let systemctl = script(
            &directory.path().join("systemctl"),
            &format!(
                "here=$(dirname \"$0\"); echo \"$*\" >> \"$here/calls\"; case $2 in\n{verbs}\nesac"
            ),
        );
        Self {
            places: ensemblr_core::paths::Places::under(directory.path()),
            daemon,
            unit: super::Unit {
                systemctl,
                name: "ensemblr-daemon.service".to_owned(),
            },
            directory,
        }
    }

    /// Connects as a client of this machine does.
    async fn connect(&self) -> Result<crate::Client, ClientError> {
        super::connect_local(&self.places, "test", &self.daemon, Some(&self.unit)).await
    }

    /// Returns once `systemctl` was asked to start the unit; fails the
    /// test when it never is.
    async fn started(&self) {
        tokio::time::timeout(PATIENCE, async {
            while !self.directory.path().join("started").exists() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("the unit was never started");
    }

    /// The unit's daemon: once `systemctl` was asked to start it, waits a
    /// while, listens, and welcomes `clients` clients, keeping their
    /// streams open.
    async fn listen_late(&self, clients: usize) -> Vec<tokio::net::UnixStream> {
        self.started().await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        std::fs::create_dir_all(self.places.socket.parent().unwrap()).unwrap();
        let listener = tokio::net::UnixListener::bind(&self.places.socket).unwrap();
        let mut streams = Vec::new();
        for _ in 0..clients {
            let mut stream = listener.accept().await.unwrap().0;
            let hello: Hello = read_message(&mut stream).await.unwrap().unwrap();
            let welcome = HelloReply::Welcome {
                protocol: hello.protocol,
                daemon: "the unit's".to_owned(),
            };
            write_message(&mut stream, &welcome).await.unwrap();
            streams.push(stream);
        }
        streams
    }

    /// Whether the client ran the daemon program itself.
    fn spawned_a_daemon(&self) -> bool {
        self.directory.path().join("spawned").exists()
    }

    /// The verbs `systemctl` was asked for, in order.
    fn calls(&self) -> String {
        std::fs::read_to_string(self.directory.path().join("calls")).unwrap_or_default()
    }
}

/// An executable shell script at `path` running `body`.
fn script(path: &Path, body: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path.to_owned()
}

/// An installed unit whose `start` returns before its daemon listens.
const INSTALLED: &str = "cat) exit 0;;\nstart) touch \"$here/started\";;";

#[tokio::test]
async fn a_unit_that_listens_late_is_waited_for_and_no_second_daemon_starts() {
    let machine = Machine::new(INSTALLED);

    let (streams, client) = tokio::join!(machine.listen_late(1), machine.connect());

    assert!(client.is_ok(), "{client:?}");
    assert!(!machine.spawned_a_daemon());
    assert_eq!(
        machine.calls(),
        "--user cat ensemblr-daemon.service\n--user start ensemblr-daemon.service\n"
    );
    drop(streams);
}

#[tokio::test]
async fn two_clients_at_once_share_the_units_daemon() {
    let machine = Machine::new(INSTALLED);

    let (streams, first, second) =
        tokio::join!(machine.listen_late(2), machine.connect(), machine.connect());

    assert!(first.is_ok() && second.is_ok(), "{first:?} {second:?}");
    assert!(!machine.spawned_a_daemon());
    drop(streams);
}

#[tokio::test]
async fn a_unit_that_wont_start_is_reported_and_nothing_else_starts() {
    let machine = Machine::new(
        "cat) exit 0;;\nstart) echo 'Unit ensemblr-daemon.service is masked.' >&2; exit 1;;",
    );

    let error = machine.connect().await.unwrap_err();

    let said = error.to_string();
    assert!(said.contains("is masked."), "{said}");
    assert!(
        said.contains("journalctl --user --unit ensemblr-daemon.service"),
        "{said}"
    );
    assert!(!machine.spawned_a_daemon());
}

/// `systemctl`'s own reason stays first: an old refusal may not be why the
/// unit is held back now.
#[tokio::test]
async fn a_unit_that_wont_start_also_says_what_its_daemon_last_refused_over() {
    for held_back in ["Start request repeated too quickly.", "Unit is masked."] {
        let machine = Machine::new(&format!(
            "cat) exit 0;;\nstart) echo '{held_back}' >&2; exit 1;;"
        ));
        std::fs::create_dir_all(machine.places.refusal_file().parent().unwrap()).unwrap();
        write_refusal(&machine.places.refusal_file(), StartRefusal::Store).unwrap();

        let said = machine.connect().await.unwrap_err().to_string();

        for part in [held_back, "Store", "journalctl --user --unit"] {
            assert!(said.contains(part), "{said}");
        }
        assert!(!machine.spawned_a_daemon());
    }
}

#[tokio::test]
async fn a_units_daemon_that_refuses_to_start_is_reported_with_its_reason() {
    let machine = Machine::new(INSTALLED);
    let refuse = async {
        machine.started().await;
        std::fs::create_dir_all(machine.places.refusal_file().parent().unwrap()).unwrap();
        write_refusal(&machine.places.refusal_file(), StartRefusal::Store).unwrap();
    };

    let ((), client) = tokio::join!(refuse, machine.connect());

    let error = client.unwrap_err();
    assert!(
        matches!(
            error,
            ClientError::DaemonRefused {
                refusal: StartRefusal::Store,
                ..
            }
        ),
        "{error:?}"
    );
    assert!(!machine.spawned_a_daemon());
}

#[tokio::test]
async fn without_an_installed_unit_the_client_starts_the_daemon_itself() {
    let machine = Machine::new("cat) echo 'No files found.' >&2; exit 1;;");

    let error = machine.connect().await.unwrap_err();

    assert!(
        matches!(error, ClientError::DaemonFailed { .. }),
        "{error:?}"
    );
    assert!(machine.spawned_a_daemon());
}

#[tokio::test]
async fn without_systemctl_the_client_starts_the_daemon_itself() {
    let mut machine = Machine::new(INSTALLED);
    machine.unit.systemctl = machine.directory.path().join("no-such-systemctl");

    let error = machine.connect().await.unwrap_err();

    assert!(
        matches!(error, ClientError::DaemonFailed { .. }),
        "{error:?}"
    );
    assert!(machine.spawned_a_daemon());
}

#[test]
fn a_daemon_refused_for_a_forbidden_folder_names_that_folder() {
    let home = Path::new("/Users/tester");
    for forbidden_dir in [".config/concierge", "Ensemblr"] {
        let places = ensemblr_core::paths::Places::under(&home.join(forbidden_dir));
        let error = stopped(
            Some(StartRefusal::ForbiddenPlace.code().into()),
            &places,
            Some(home),
        );
        let ClientError::DaemonRefused {
            refusal,
            place,
            log,
        } = error
        else {
            panic!("{error:?}");
        };
        assert_eq!(refusal, StartRefusal::ForbiddenPlace);
        assert!(
            place.is_some_and(|place| place.starts_with(home.join(forbidden_dir))),
            "{forbidden_dir}"
        );
        assert_eq!(log, places.log_file());
    }
}

#[test]
fn a_daemon_that_stopped_with_an_unknown_status_only_points_at_its_log() {
    let places = ensemblr_core::paths::Places::under(Path::new("/tmp/isolated"));
    for status in [Some(1), None] {
        let error = stopped(status, &places, Some(Path::new("/tmp")));
        assert!(
            matches!(&error, ClientError::DaemonFailed { status: got, .. } if *got == status),
            "{error:?}"
        );
    }
    let occupied = stopped(
        Some(StartRefusal::SocketOccupied.code().into()),
        &places,
        None,
    );
    assert!(
        matches!(&occupied, ClientError::DaemonRefused { place: Some(socket), .. } if *socket == places.socket),
        "{occupied:?}"
    );
}

#[test]
fn an_unpacked_daemon_gets_a_folder_per_user_and_version_in_the_app_cache() {
    let places = ensemblr_core::paths::Places::under(Path::new("/tmp/isolated"));
    let base = extract_base(&places);
    assert!(base.starts_with(places.app_cache_dir()));
    assert!(base.ends_with(env!("CARGO_PKG_VERSION")));
}

/// Verifies that both daemon launch targets remove the parent's AppImage environment.
#[test]
fn daemon_launch_drops_the_callers_appimage_environment() {
    let daemon = Path::new("/bin/ensemblr-daemon");
    let image = Path::new("/bin/Ensemblr.AppImage");
    for (target, args, inherited) in [
        (None, &[][..], false),
        (None, &[][..], true),
        (Some(image), &["daemon"][..], true),
    ] {
        let command = super::daemon_command(daemon, target, inherited);
        let command = command.as_std();
        assert_eq!(command.get_program(), target.unwrap_or(daemon));
        assert!(command.get_args().eq(args.iter().copied()));
        assert_eq!(
            command
                .get_envs()
                .any(|(name, value)| name == "LD_LIBRARY_PATH" && value.is_none()),
            inherited
        );
        for variable in ensemblr_core::appimage::LEAKED {
            assert!(
                command
                    .get_envs()
                    .any(|(name, value)| name == variable && value.is_none()),
                "{variable}"
            );
        }
    }
}

/// Concurrent starts keep separate copies under a private extraction root.
#[test]
fn concurrent_starts_unpack_to_different_folders_of_the_same_version() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().join("appimage/0.0.0");
    let first = new_unpack_dir(&base).unwrap();
    let other = new_unpack_dir(&base).unwrap();
    assert_ne!(first.path(), other.path());
    assert_eq!(first.path().parent(), Some(base.as_path()));
    assert_eq!(other.path().parent(), Some(base.as_path()));
    let mode = base
        .parent()
        .unwrap()
        .metadata()
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o700);
}

/// Installed defaults may use launchd only for the bundled daemon.
#[test]
fn launchd_is_only_for_the_bundled_daemon_at_channel_defaults() {
    let home = Path::new("/Users/tester");
    let bundled = Path::new("/Applications/Ensemblr.app/Contents/MacOS/ensemblr-daemon");
    let channel = Channel::Release;
    let product = Product {
        channel,
        update_policy: UpdatePolicy::SelfUpdating,
    };
    let defaults = resolve(
        &Env {
            home: Some(home.as_os_str().to_owned()),
            ..Env::default()
        },
        Platform::Macos,
        channel,
    )
    .unwrap();
    let matches = |places: &ensemblr_core::paths::Places,
                   daemon: &Path,
                   process_home: &Path,
                   overridden: bool| {
        matches_launchd_defaults(
            places,
            daemon,
            bundled,
            Some(process_home),
            Some(home),
            product,
            overridden,
        )
    };
    let isolated = ensemblr_core::paths::Places::under(Path::new("/tmp/isolated"));

    assert!(matches(&defaults, bundled, home, false));
    assert!(!matches(&isolated, bundled, home, false));
    assert!(!matches(
        &defaults,
        Path::new("/tmp/custom-daemon"),
        home,
        false
    ));
    assert!(!matches(&defaults, bundled, home, true));
    assert!(!matches(
        &defaults,
        bundled,
        Path::new("/tmp/custom-home"),
        false
    ));
}

/// Set on the run of this test binary that only prints the daemon it finds.
const PRINT_DAEMON: &str = "ENSEMBLR_TEST_PRINT_DAEMON";

#[test]
fn a_program_started_through_a_link_finds_the_daemon_beside_its_file() {
    if std::env::var_os(PRINT_DAEMON).is_some() {
        println!("daemon={}", daemon_program().display());
        return;
    }
    let real = std::env::current_exe().unwrap().canonicalize().unwrap();
    let directory = tempfile::tempdir().unwrap();
    let link = directory.path().join("ensemblr");
    symlink(&real, &link).unwrap();
    std::fs::create_dir(directory.path().join("bin")).unwrap();
    let link_to_link = directory.path().join("bin/ensemblr");
    symlink("../ensemblr", &link_to_link).unwrap();
    let beside = format!(
        "daemon={}",
        real.with_file_name("ensemblr-daemon").display()
    );

    for program in [link, link_to_link] {
        let output = std::process::Command::new(&program)
            .args([
                "--exact",
                "start::tests::a_program_started_through_a_link_finds_the_daemon_beside_its_file",
                "--nocapture",
            ])
            .env(PRINT_DAEMON, "1")
            .output()
            .unwrap();
        let printed = String::from_utf8_lossy(&output.stdout);
        assert!(
            printed.lines().any(|line| line.ends_with(&beside)),
            "{}: {printed}",
            program.display()
        );
    }
}
