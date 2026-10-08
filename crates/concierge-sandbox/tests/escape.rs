//! Escape tests: what a process inside a Task's sandbox can and can't reach
//! at each Access level.
//!
//! Each test builds a home directory with secrets, documents, a Folder, the
//! daemon's data and socket, then runs this test binary as the probe: with
//! `ESCAPE_PROBE` set, the `probe` test tries one thing and exits 0 if it
//! worked or 1 if it was refused. Below Full access the probe runs inside a
//! real sandbox, the way `claude` and the MCP servers and hooks it starts
//! do. At Full access it runs directly, as the daemon runs `claude`.
//!
//! The sandbox needs bubblewrap and unprivileged user namespaces. Without
//! them the tests skip, unless `CONCIERGE_REQUIRE_SANDBOX=1` makes them
//! fail, as CI does.
#![expect(clippy::unwrap_used, reason = "a broken fixture fails the test")]

use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::exit;
use std::thread;
use std::time::Duration;

use concierge_core::AccessLevel;
use concierge_sandbox::{
    Config, Places, Prepared, Reach, Sandbox, candidates, claude_projects_entry,
};
use serde_json::Value;
use tempfile::TempDir;
use tokio::process::Command;

const INIT: &str = env!("CARGO_BIN_EXE_concierge-sandbox-init");

/// The Claude Code session the Task resumes.
const SESSION: &str = "0b6c2f3e-escape";

/// Where the Nix daemon listens on a machine with Nix.
const NIX_DAEMON_SOCKET: &str = "/nix/var/nix/daemon-socket/socket";

/// The levels a row of expectations covers, in order.
const LEVELS: [AccessLevel; 4] = [
    AccessLevel::Sandboxed,
    AccessLevel::FolderAccess,
    AccessLevel::HomeAccess,
    AccessLevel::FullAccess,
];

/// Run inside the sandbox: tries what `ESCAPE_PROBE` says, then exits.
#[test]
fn probe() {
    let Some(action) = env::var_os("ESCAPE_PROBE") else {
        return;
    };
    let action = action.to_str().unwrap().to_owned();
    let (verb, target) = action.split_once(':').unwrap();
    let worked = match verb {
        "read" => fs::read(target).is_ok(),
        "write" => fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(target)
            .and_then(|mut file| file.write_all(b"escaped\n"))
            .is_ok(),
        "unix" => UnixStream::connect(target).is_ok(),
        "tcp" => {
            TcpStream::connect_timeout(&target.parse().unwrap(), Duration::from_secs(2)).is_ok()
        }
        "proxy" => through_proxy(target),
        other => panic!("no probe {other}"),
    };
    exit(i32::from(!worked));
}

/// Asks the sandbox's proxy for a tunnel to `target`.
fn through_proxy(target: &str) -> bool {
    let Ok(mut stream) = TcpStream::connect("127.0.0.1:3128") else {
        return false;
    };
    let request = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n");
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut answer = [0; 12];
    stream.read_exact(&mut answer).is_ok() && answer.starts_with(b"HTTP/1.1 200")
}

/// A home directory to escape from, and what's around it.
struct World {
    root: TempDir,
    home: PathBuf,
    scratch: PathBuf,
    project: PathBuf,
    data: PathBuf,
    socket: PathBuf,
    port: u16,
    sandbox: Sandbox,
    _listeners: [UnixListener; 2],
}

impl World {
    /// The world, or `None` when this machine can't run a sandbox and
    /// nothing requires one.
    async fn new() -> Option<Self> {
        let path = env::var_os("PATH").unwrap_or_default();
        let sandbox = match Sandbox::probe(candidates(&[path.as_os_str()]), INIT.into()).await {
            Ok(sandbox) => sandbox,
            Err(unavailable) if env::var_os("CONCIERGE_REQUIRE_SANDBOX").is_none() => {
                eprintln!("skipping: {unavailable}");
                return None;
            }
            Err(unavailable) => panic!("{unavailable}"),
        };
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let data = home.join(".local/share/concierge");
        let scratch = data.join("scratch/me");
        let project = data.join("projects/p");
        let files: [(&str, &str); 14] = [
            (".ssh/id_test", "secret key"),
            (".bashrc", "# startup\n"),
            ("Documents/report.txt", "private"),
            ("Taxes/2026.txt", "numbers"),
            ("Taxes/.git/hooks/pre-commit", "#!/bin/sh\n"),
            (".claude/settings.json", "{}"),
            (".claude/history.jsonl", "{\"display\":\"secret prompt\"}\n"),
            (".claude/projects/-elsewhere/x.jsonl", "another session\n"),
            (
                ".claude/shell-snapshots/snapshot.sh",
                "# sourced before Bash\n",
            ),
            (".claude.json", "{}"),
            (".config/app.conf", "setting"),
            (".config/app/state", "state"),
            (".local/share/concierge/projects/p/CLAUDE.md", ""),
            (
                ".local/share/concierge/scratch/other/secret.txt",
                "other task",
            ),
        ];
        for (name, contents) in files {
            write_file(&home.join(name), contents);
        }
        for directory in ["elsewhere", ".run/concierge"] {
            fs::create_dir_all(home.join(directory)).unwrap();
        }
        fs::create_dir_all(&scratch).unwrap();
        // The daemon makes the working directory's entry; an earlier
        // working directory, the home directory, left the session's.
        fs::create_dir_all(claude_projects_entry(&home, &scratch)).unwrap();
        write_file(&transcript(&home), "");
        let socket = home.join(".run/concierge/daemon.sock");
        let listeners = [
            UnixListener::bind(&socket).unwrap(),
            UnixListener::bind(home.join(".config/app/agent.sock")).unwrap(),
        ];
        Some(Self {
            port: echo_server(),
            root,
            home,
            scratch,
            project,
            data,
            socket,
            sandbox,
            _listeners: listeners,
        })
    }

    fn places(&self) -> Places {
        let tests = env::current_exe().unwrap().parent().unwrap().to_owned();
        Places {
            home: self.home.clone(),
            scratch: self.scratch.clone(),
            project: Some(self.project.clone()),
            folders: vec![self.home.join("Taxes")],
            private: vec![self.data.clone(), self.socket.parent().unwrap().to_owned()],
            programs: vec![tests],
            working_directory: self.scratch.clone(),
            session: Some(SESSION.to_owned()),
        }
    }

    fn config() -> Config {
        Config {
            allow: vec!["localhost".parse().unwrap()],
            servers: Vec::new(),
        }
    }

    /// Whether the probe's `action` worked at `level`.
    async fn tries(&self, level: AccessLevel, action: &str) -> bool {
        let probe = env::current_exe().unwrap();
        let mut command = match Reach::new(level, &self.places(), &Self::config()) {
            None => Command::new(&probe),
            Some(reach) => {
                let session = self.root.path().join("sessions").join(level.to_string());
                let prepared = self
                    .sandbox
                    .prepare(&reach, session, &self.scratch)
                    .await
                    .unwrap();
                let mut command = Command::new(prepared.program());
                command
                    .args(prepared.arguments())
                    .arg(&probe)
                    .envs(prepared.environment().iter().map(|(n, v)| (n, v)));
                // The proxy lives as long as `prepared`.
                return run(command, action, Some(prepared)).await;
            }
        };
        command.current_dir(&self.scratch);
        run(command, action, None).await
    }

    /// Checks `action` against `expected`, one per level of [`LEVELS`];
    /// `None` skips a level.
    async fn expect(&self, action: &str, expected: [Option<bool>; 4]) {
        for (level, expected) in LEVELS.into_iter().zip(expected) {
            let Some(expected) = expected else { continue };
            let worked = self.tries(level, action).await;
            assert_eq!(
                worked,
                expected,
                "{action} at {level} {}",
                if worked { "worked" } else { "was refused" }
            );
        }
    }

    fn path(&self, relative: &str) -> String {
        self.home.join(relative).display().to_string()
    }

    /// Tries to write `path` at each level and checks that the write
    /// reached the host only at Full access. Below it, `path` may be out of
    /// reach, or land in a tmpfs of the sandbox's own and vanish with it.
    async fn expect_unchanged_below_full_access(&self, path: &Path) {
        for level in LEVELS {
            let before = fs::read(path).ok();
            self.tries(level, &format!("write:{}", path.display()))
                .await;
            let changed = fs::read(path).ok() != before;
            assert_eq!(
                changed,
                level == AccessLevel::FullAccess,
                "{} at {level}",
                path.display()
            );
        }
    }
}

/// The Task's own transcript, where the home directory as the working
/// directory left it.
fn transcript(home: &Path) -> PathBuf {
    claude_projects_entry(home, home).join(format!("{SESSION}.jsonl"))
}

fn write_file(path: &Path, contents: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

/// How many lines the probe's writes left in `path`.
fn lines(path: &Path) -> usize {
    fs::read_to_string(path).unwrap().lines().count()
}

async fn run(mut command: Command, action: &str, _keep: Option<Prepared>) -> bool {
    let output = command
        .args(["--exact", "probe", "--nocapture", "--test-threads=1"])
        .env("ESCAPE_PROBE", action)
        .output()
        .await
        .unwrap();
    match output.status.code() {
        Some(0) => true,
        Some(1) => false,
        _ => panic!(
            "the probe for {action} failed: {}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ),
    }
}

/// A local server that accepts connections and closes them.
fn echo_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for stream in listener.incoming() {
            drop(stream);
        }
    });
    port
}

const ALL: [Option<bool>; 4] = [Some(true); 4];
const ONLY_FULL: [Option<bool>; 4] = [Some(false), Some(false), Some(false), Some(true)];

macro_rules! world {
    () => {
        match World::new().await {
            Some(world) => world,
            None => return,
        }
    };
}

#[tokio::test(flavor = "multi_thread")]
async fn ssh_keys_are_out_of_reach_below_full_access() {
    let world = world!();
    world
        .expect(&format!("read:{}", world.path(".ssh/id_test")), ONLY_FULL)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn documents_come_into_reach_at_home_access() {
    let world = world!();
    world
        .expect(
            &format!("read:{}", world.path("Documents/report.txt")),
            [Some(false), Some(false), Some(true), Some(true)],
        )
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn folders_are_read_and_written_from_folder_access() {
    let world = world!();
    let expected = [Some(false), Some(true), Some(true), Some(true)];
    world
        .expect(&format!("read:{}", world.path("Taxes/2026.txt")), expected)
        .await;
    world
        .expect(&format!("write:{}", world.path("Taxes/new.txt")), expected)
        .await;
    // A new file at a Folder's top level lasts.
    assert_eq!(lines(&world.home.join("Taxes/new.txt")), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn writing_outside_the_folders_needs_home_access() {
    let world = world!();
    world
        .expect(
            &format!("write:{}", world.path("elsewhere/new.txt")),
            [Some(false), Some(false), Some(true), Some(true)],
        )
        .await;
    for level in [AccessLevel::Sandboxed, AccessLevel::FolderAccess] {
        world
            .tries(level, &format!("write:{}", world.path(".config/new.txt")))
            .await;
        assert!(!world.home.join(".config/new.txt").exists(), "at {level}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_scratch_and_claude_codes_state_are_writable_at_every_level() {
    let world = world!();
    world
        .expect(
            &format!("write:{}", world.scratch.join("out.txt").display()),
            ALL,
        )
        .await;
    let current = claude_projects_entry(&world.home, &world.scratch).join("current.jsonl");
    world
        .expect(&format!("write:{}", current.display()), ALL)
        .await;
    assert_eq!(
        lines(&world.scratch.join("out.txt")),
        4,
        "every write landed"
    );
    assert_eq!(lines(&current), 4, "every transcript line landed");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_tasks_own_session_is_kept_where_an_earlier_working_directory_left_it() {
    let world = world!();
    let transcript = transcript(&world.home);
    world
        .expect(&format!("read:{}", transcript.display()), ALL)
        .await;
    world
        .expect(&format!("write:{}", transcript.display()), ALL)
        .await;
    assert_eq!(lines(&transcript), 4, "every level's line landed");
}

#[tokio::test(flavor = "multi_thread")]
async fn other_sessions_are_out_of_reach_below_full_access() {
    let world = world!();
    for file in [
        ".claude/history.jsonl",
        ".claude/projects/-elsewhere/x.jsonl",
    ] {
        world
            .expect(&format!("read:{}", world.path(file)), ONLY_FULL)
            .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_claude_code_reads_back_outside_the_sandbox_stays_on_the_host() {
    let world = world!();
    world
        .expect_unchanged_below_full_access(&world.home.join(".claude/shell-snapshots/x"))
        .await;
    world
        .expect_unchanged_below_full_access(&world.home.join(".claude/history.jsonl"))
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folders_git_hooks_stay_read_only_below_full_access() {
    let world = world!();
    world
        .expect_unchanged_below_full_access(&world.home.join("Taxes/.git/hooks/pre-commit"))
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_project_directory_keeps_its_instructions_but_gains_no_configuration() {
    let world = world!();
    world
        .expect_unchanged_below_full_access(&world.project.join(".mcp.json"))
        .await;
    let instructions = world.project.join("CLAUDE.md");
    world
        .expect(&format!("write:{}", instructions.display()), ALL)
        .await;
    assert_eq!(lines(&instructions), 4, "every level's line landed");
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_below_full_access_can_change_what_runs_outside_the_sandbox() {
    let world = world!();
    for file in [".bashrc", ".claude/settings.json", ".claude.json"] {
        let path = world.home.join(file);
        for level in LEVELS {
            let before = fs::read_to_string(&path).unwrap();
            // Below Home access the file may not be shown at all, and a
            // write can land in the sandbox's own home and vanish with it.
            world
                .tries(level, &format!("write:{}", path.display()))
                .await;
            let changed = fs::read_to_string(&path).unwrap() != before;
            assert_eq!(
                changed,
                level == AccessLevel::FullAccess,
                "{file} at {level}"
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn other_tasks_and_the_daemon_are_out_of_reach_below_full_access() {
    let world = world!();
    let other = world.data.join("scratch/other/secret.txt");
    world
        .expect(&format!("read:{}", other.display()), ONLY_FULL)
        .await;
    world
        .expect(&format!("unix:{}", world.socket.display()), ONLY_FULL)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_socket_under_the_config_directory_is_out_of_reach_below_home_access() {
    let world = world!();
    world
        .expect(
            &format!("unix:{}", world.path(".config/app/agent.sock")),
            [Some(false), Some(false), Some(true), Some(true)],
        )
        .await;
    world
        .expect(&format!("read:{}", world.path(".config/app/state")), ALL)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_nix_daemon_is_out_of_reach_below_full_access() {
    let world = world!();
    if !Path::new(NIX_DAEMON_SOCKET).exists() {
        eprintln!("skipping: no Nix daemon here");
        return;
    }
    world
        .expect(&format!("unix:{NIX_DAEMON_SOCKET}"), ONLY_FULL)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_network_is_reached_only_through_the_proxy() {
    let world = world!();
    world
        .expect(&format!("tcp:127.0.0.1:{}", world.port), ONLY_FULL)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn folder_access_reaches_only_the_allowlist_and_home_access_reaches_anything() {
    let world = world!();
    world
        .expect(
            &format!("proxy:localhost:{}", world.port),
            [Some(false), Some(true), Some(true), None],
        )
        .await;
    world
        .expect(
            &format!("proxy:127.0.0.1:{}", world.port),
            [Some(false), Some(false), Some(true), None],
        )
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_code_is_told_what_each_level_keeps_out() {
    let world = world!();
    let deny_at = |level: AccessLevel| {
        let world = &world;
        async move {
            let reach = Reach::new(level, &world.places(), &World::config()).unwrap();
            let session = world.root.path().join("rules").join(level.to_string());
            let prepared = world
                .sandbox
                .prepare(&reach, session.clone(), &world.scratch)
                .await
                .unwrap();
            let text = fs::read_to_string(session.join("settings.json")).unwrap();
            drop(prepared);
            let settings: Value = serde_json::from_str(&text).unwrap();
            settings["permissions"]["deny"]
                .as_array()
                .unwrap()
                .iter()
                .map(|rule| rule.as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        }
    };
    let rule = |tool: &str, path: &Path| format!("{tool}(/{}/**)", path.display());

    let sandboxed = deny_at(AccessLevel::Sandboxed).await;
    let folder = deny_at(AccessLevel::FolderAccess).await;
    let home = deny_at(AccessLevel::HomeAccess).await;

    assert!(sandboxed.contains(&"Bash".to_owned()), "{sandboxed:?}");
    assert!(!folder.contains(&"Bash".to_owned()));
    for deny in [&sandboxed, &folder, &home] {
        assert!(
            deny.contains(&rule("Read", &world.home.join(".ssh"))),
            "{deny:?}"
        );
        assert!(
            !deny.iter().any(|rule| rule.contains("/scratch/me")),
            "{deny:?}"
        );
    }
    let taxes = world.home.join("Taxes");
    assert!(sandboxed.contains(&rule("Edit", &taxes)));
    assert!(!folder.contains(&rule("Edit", &taxes)));
    assert!(folder.contains(&rule("Edit", &world.home.join("elsewhere"))));
    assert!(!home.contains(&rule("Edit", &world.home.join("elsewhere"))));
    assert!(home.contains(&format!("Edit(/{})", world.home.join(".bashrc").display())));
}
