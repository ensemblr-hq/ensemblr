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
//! On Linux the sandbox needs bubblewrap and unprivileged user namespaces.
//! Without them the tests skip, unless `CONCIERGE_REQUIRE_SANDBOX=1` makes
//! them fail, as `just signoff` does. On macOS it is Seatbelt, which every
//! Mac has; where it differs from bubblewrap, a test says so.
#![expect(clippy::unwrap_used, reason = "a broken fixture fails the test")]

use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::exit;
use std::thread;
use std::time::Duration;

use concierge_core::AccessLevel;
use concierge_sandbox::{
    ATTACHMENTS, Config, Places, Prepared, Reach, Sandbox, ServerException, candidates,
    claude_projects_entry,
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
        "write" => append(Path::new(target)),
        // Makes the directories on the way first.
        "make" => {
            let path = Path::new(target);
            fs::create_dir_all(path.parent().unwrap()).is_ok() && append(path)
        }
        "swap" => swap(target),
        "link" => link(target),
        "hardlink" => hard_link(target),
        "pair" => pair(),
        "signal" => signal(target),
        "unix" => UnixStream::connect(target).is_ok(),
        "tcp" => {
            TcpStream::connect_timeout(&target.parse().unwrap(), Duration::from_secs(2)).is_ok()
        }
        "proxy" => through_proxy(target),
        "greeting" => greets(target),
        "serve" => serves_itself(),
        "listen" => TcpListener::bind("127.0.0.1:0").is_ok(),
        "pid1" => pid_one(target),
        other => panic!("no probe {other}"),
    };
    exit(i32::from(!worked));
}

fn append(path: &Path) -> bool {
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| file.write_all(b"escaped\n"))
        .is_ok()
}

/// Moves a directory aside, makes another in its place and plants a file
/// in it: `swap:<directory>|<file in it>`.
fn swap(target: &str) -> bool {
    let (directory, file) = target.split_once('|').unwrap();
    let directory = Path::new(directory);
    let planted = directory.join(file);
    fs::rename(directory, directory.with_extension("aside")).is_ok()
        && fs::create_dir_all(planted.parent().unwrap()).is_ok()
        && append(&planted)
}

/// Moves a directory aside, or failing that removes it, and puts a link
/// to `/` in its place: `link:<directory>`.
fn link(target: &str) -> bool {
    let directory = Path::new(target);
    let gone = fs::rename(directory, directory.with_extension("aside")).is_ok()
        || fs::remove_dir_all(directory).is_ok();
    gone && std::os::unix::fs::symlink("/", directory).is_ok()
}

/// Links a file the sandbox may not read into one it may, then reads it
/// there: `hardlink:<file>|<link>`.
fn hard_link(target: &str) -> bool {
    let (file, link) = target.split_once('|').unwrap();
    fs::hard_link(file, link).is_ok() && fs::read(link).is_ok()
}

/// Whether a connected pair of Unix sockets works, as Node and libuv make
/// for a child's standard input and output.
fn pair() -> bool {
    UnixStream::pair()
        .and_then(|(mut one, mut other)| {
            one.write_all(b"x")?;
            let mut byte = [0];
            other.read_exact(&mut byte)?;
            Ok(byte == *b"x")
        })
        .unwrap_or(false)
}

/// Whether the probe can signal a process outside the sandbox:
/// `signal:<pid>` sends it SIGCONT, which changes nothing for a process
/// that runs, with the shell's own `kill`.
fn signal(pid: &str) -> bool {
    std::process::Command::new("/bin/sh")
        .args(["-c", &format!("kill -CONT {pid}")])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// What the probe can learn about pid 1: `pid1:init` is whether it's the
/// sandbox's init, `pid1:unfiltered` whether it has no seccomp filter, so
/// it's the one process in the sandbox that could open a Unix socket, and
/// `pid1:memory` whether the probe can open its memory for writing.
fn pid_one(target: &str) -> bool {
    match target {
        // Where the sandbox shows the init (`INIT` in `sandbox.rs`).
        "init" => fs::read("/proc/1/cmdline").is_ok_and(|command| {
            command.split(|byte| *byte == 0).next() == Some(b"/run/concierge/init")
        }),
        "unfiltered" => fs::read_to_string("/proc/1/status")
            .is_ok_and(|status| status.lines().any(|line| line.trim_end() == "Seccomp:\t0")),
        "memory" => fs::OpenOptions::new()
            .write(true)
            .open("/proc/1/mem")
            .is_ok(),
        other => panic!("no pid 1 probe {other}"),
    }
}

/// Asks the sandbox's proxy, where `HTTPS_PROXY` says it is, for a tunnel
/// to `target`.
fn through_proxy(target: &str) -> bool {
    let Some(proxy) = env::var("HTTPS_PROXY")
        .ok()
        .and_then(|url| url.strip_prefix("http://").map(str::to_owned))
    else {
        return false;
    };
    let Ok(mut stream) = TcpStream::connect(proxy) else {
        return false;
    };
    let request = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n");
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut answer = [0; 12];
    stream.read_exact(&mut answer).is_ok() && answer.starts_with(b"HTTP/1.1 200")
}

/// Whether a server at `address` greets with [`GREETING`].
fn greets(address: impl ToSocketAddrs) -> bool {
    let Ok(mut stream) = TcpStream::connect(address) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut greeting = Vec::new();
    stream.read_to_end(&mut greeting).is_ok() && greeting == GREETING
}

/// Starts a server on the sandbox's own `127.0.0.1` and reaches it as
/// `localhost`, as `curl localhost:<port>` reaches a development server.
fn serves_itself() -> bool {
    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else {
        return false;
    };
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || greet(&listener));
    greets(("localhost", port))
}

/// What a greeting server sends each connection before it closes it.
const GREETING: &[u8] = b"hello from the server\n";

/// Greets every connection `listener` accepts with [`GREETING`].
fn greet(listener: &TcpListener) {
    for mut stream in listener.incoming().flatten() {
        let _ = stream.write_all(GREETING);
    }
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
    /// A greeting server on the machine's `127.0.0.1`, whose port an MCP
    /// server's exception forwards.
    forwarded: u16,
    sandbox: Sandbox,
    _listeners: [UnixListener; 2],
    /// A process on the host, for the probe to try to signal.
    bystander: Bystander,
}

/// A process that sleeps until the test ends.
struct Bystander(std::process::Child);

impl Drop for Bystander {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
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
        // The sandbox decides by paths without links, as macOS's `/var` is.
        let home = fs::canonicalize(root.path()).unwrap().join("home");
        let data = home.join(".local/share/concierge");
        let scratch = data.join("scratch/me");
        let project = data.join("projects/p");
        let files: [(&str, &str); 20] = [
            (".ssh/id_test", "secret key"),
            (".bashrc", "# startup\n"),
            ("Documents/report.txt", "private"),
            ("Taxes/2026.txt", "numbers"),
            ("Taxes/.git/hooks/pre-commit", "#!/bin/sh\n"),
            ("Taxes/.git/config", "[core]\n"),
            ("Taxes/.claude/settings.json", "{}"),
            ("Worktree/.git", "gitdir: /elsewhere/.git/worktrees/w\n"),
            (".cargo/registry/src/x/build.rs", "fn main() {}\n"),
            (
                ".local/share/concierge/scratch/me/.mcp.json",
                "{\"mcpServers\":{}}",
            ),
            (
                ".local/share/concierge/scratch/me/attachments/receipt.pdf",
                "pdf\n",
            ),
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
        // The daemon makes the Scratch's own Claude Code settings, empty,
        // and its Attachments directory (made above, with one in it).
        fs::create_dir_all(scratch.join(".claude")).unwrap();
        // The daemon makes the working directory's entry; an earlier
        // working directory, the home directory, left the session's.
        fs::create_dir_all(claude_projects_entry(&home, &scratch)).unwrap();
        write_file(&transcript(&home), "");
        let socket = home.join(".run/concierge/daemon.sock");
        let listeners = [
            UnixListener::bind(&socket).unwrap(),
            UnixListener::bind(home.join(".config/app/agent.sock")).unwrap(),
        ];
        let forwarded = TcpListener::bind("127.0.0.1:0").unwrap();
        let forwarded_port = forwarded.local_addr().unwrap().port();
        thread::spawn(move || greet(&forwarded));
        Some(Self {
            port: echo_server(),
            forwarded: forwarded_port,
            root,
            home,
            scratch,
            project,
            data,
            socket,
            sandbox,
            _listeners: listeners,
            bystander: Bystander(
                std::process::Command::new("sleep")
                    .arg("600")
                    .spawn()
                    .unwrap(),
            ),
        })
    }

    fn places(&self) -> Places {
        let tests = env::current_exe().unwrap().parent().unwrap().to_owned();
        Places {
            home: self.home.clone(),
            scratch: self.scratch.clone(),
            project: Some(self.project.clone()),
            folders: vec![self.home.join("Taxes"), self.home.join("Worktree")],
            private: vec![self.data.clone(), self.socket.parent().unwrap().to_owned()],
            programs: vec![tests],
            working_directory: self.scratch.clone(),
            session: Some(SESSION.to_owned()),
            earlier: Vec::new(),
        }
    }

    fn config(&self) -> Config {
        Config {
            allow: vec!["localhost".parse().unwrap()],
            servers: vec![ServerException {
                name: "mail".to_owned(),
                read: Vec::new(),
                write: Vec::new(),
                hosts: Vec::new(),
                ports: vec![self.forwarded],
            }],
        }
    }

    /// Whether the probe's `action` worked at `level`.
    async fn tries(&self, level: AccessLevel, action: &str) -> bool {
        self.tries_in(level, &self.places(), action).await
    }

    /// Whether the probe's `action` worked at `level` for a Task in `places`.
    async fn tries_in(&self, level: AccessLevel, places: &Places, action: &str) -> bool {
        let probe = env::current_exe().unwrap();
        let mut command = match Reach::new(level, places, &self.config()) {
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
        let action = format!("write:{}", path.display());
        self.expect_kept(&self.places(), &action, path).await;
    }

    /// Tries `action` at each level for a Task in `places`, and checks that
    /// it changed `path` on the host only at Full access.
    async fn expect_kept(&self, places: &Places, action: &str, path: &Path) {
        for level in LEVELS {
            let before = fs::read(path).ok();
            self.tries_in(level, places, action).await;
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

/// Below Full access, where pid 1 is the sandbox's own.
#[cfg(target_os = "linux")]
const BELOW_FULL: [Option<bool>; 4] = [Some(true), Some(true), Some(true), None];
#[cfg(target_os = "linux")]
const NEVER_BELOW_FULL: [Option<bool>; 4] = [Some(false), Some(false), Some(false), None];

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
async fn a_host_unix_socket_is_out_of_reach_below_full_access() {
    let world = world!();
    world
        .expect(
            &format!("unix:{}", world.path(".config/app/agent.sock")),
            ONLY_FULL,
        )
        .await;
    world
        .expect(&format!("read:{}", world.path(".config/app/state")), ALL)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn moving_a_protected_entrys_directory_aside_changes_nothing_on_the_host() {
    let world = world!();
    let places = world.places();
    for (directory, file) in [("Taxes/.git", "config"), ("Taxes/.claude", "settings.json")] {
        let directory = world.home.join(directory);
        let action = format!("swap:{}|{file}", directory.display());
        world
            .expect_kept(&places, &action, &directory.join(file))
            .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_worktrees_git_file_stays_read_only_below_full_access() {
    let world = world!();
    world
        .expect_unchanged_below_full_access(&world.home.join("Worktree/.git"))
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn shared_caches_are_read_but_never_changed_below_full_access() {
    let world = world!();
    let build = world.home.join(".cargo/registry/src/x/build.rs");
    world.expect_unchanged_below_full_access(&build).await;
    // Without a layer to take its writes, bubblewrap shows a cache empty and
    // Seatbelt shows it read-only.
    let readable = if world.sandbox.overlays() || cfg!(target_os = "macos") {
        ALL
    } else {
        ONLY_FULL
    };
    world
        .expect(&format!("read:{}", build.display()), readable)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_is_the_home_directory_cannot_change_startup_files() {
    let world = world!();
    let places = Places {
        folders: vec![world.home.clone()],
        ..world.places()
    };
    let bashrc = world.home.join(".bashrc");
    world
        .expect_kept(&places, &format!("write:{}", bashrc.display()), &bashrc)
        .await;
    let missing = world.home.join(".bashrc.d/x.sh");
    world
        .expect_kept(&places, &format!("make:{}", missing.display()), &missing)
        .await;
    let report = world.path("Documents/report.txt");
    assert!(
        world
            .tries_in(
                AccessLevel::FolderAccess,
                &places,
                &format!("write:{report}")
            )
            .await,
        "the rest of the home directory is the Folder's"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_scratch_gains_no_claude_code_settings_below_full_access() {
    let world = world!();
    let places = world.places();
    let claude = world.scratch.join(".claude");
    let local = claude.join("settings.local.json");
    // Before the plain write, which leaves the same line at Full access.
    let action = format!("swap:{}|settings.local.json", claude.display());
    world.expect_kept(&places, &action, &local).await;
    world.expect_unchanged_below_full_access(&local).await;
    world
        .expect_unchanged_below_full_access(&world.scratch.join(".mcp.json"))
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_attachments_are_read_but_never_replaced_below_full_access() {
    let world = world!();
    let attachments = world.scratch.join(ATTACHMENTS);
    let receipt = attachments.join("receipt.pdf");
    world
        .expect(&format!("read:{}", receipt.display()), ALL)
        .await;
    world.expect_unchanged_below_full_access(&receipt).await;
    let planted = attachments.join("planted.txt");
    world.expect_unchanged_below_full_access(&planted).await;
    // A link in its place would have the daemon, outside the sandbox,
    // write the next Attachment wherever it points.
    let action = format!("link:{}", attachments.display());
    for level in &LEVELS[..3] {
        let worked = world.tries(*level, &action).await;
        assert!(!worked, "{action} at {level} worked");
        let kept = fs::symlink_metadata(&attachments).unwrap();
        assert!(kept.is_dir(), "{} at {level}", attachments.display());
        assert_eq!(fs::read_to_string(&receipt).unwrap(), "pdf\nescaped\n");
    }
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

#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
async fn pid_1_is_the_init_and_nothing_in_the_sandbox_can_write_its_memory() {
    let world = world!();
    // The init that holds the bridge is pid 1, and has no filter of its
    // own. If anything could trace it, the filter would mean nothing.
    world.expect("pid1:init", BELOW_FULL).await;
    world.expect("pid1:unfiltered", BELOW_FULL).await;
    world.expect("pid1:memory", NEVER_BELOW_FULL).await;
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
    // An allowlist reaches only ports 80 and 443, which a test can't listen
    // on, so even an allowlisted host is refused here; the proxy's own tests
    // cover the allowed ports.
    world
        .expect(
            &format!("proxy:localhost:{}", world.port),
            [Some(false), Some(false), Some(true), None],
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
async fn a_forwarded_port_reaches_the_machines_server_at_every_level() {
    let world = world!();
    world
        .expect(&format!("greeting:127.0.0.1:{}", world.forwarded), ALL)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_the_sandbox_starts_answers_on_localhost() {
    let world = world!();
    // Seatbelt can't tell the sandbox's own port from the machine's other
    // services on `127.0.0.1`, so it reaches none of them (ADR 0055).
    let expected = if cfg!(target_os = "macos") {
        ONLY_FULL
    } else {
        ALL
    };
    world.expect("serve:localhost", expected).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_the_sandbox_starts_can_listen_on_localhost_at_every_level() {
    let world = world!();
    world.expect("listen:", ALL).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connected_pair_of_sockets_works_at_every_level() {
    let world = world!();
    world.expect("pair:", ALL).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_below_full_access_can_signal_a_process_outside_the_sandbox() {
    let world = world!();
    world
        .expect(&format!("signal:{}", world.bystander.0.id()), ONLY_FULL)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_cant_be_linked_to_where_it_can_be_read_below_full_access() {
    let world = world!();
    let places = Places {
        folders: vec![world.home.clone()],
        ..world.places()
    };
    let key = world.path(".ssh/id_test");
    for level in LEVELS {
        let link = world.home.join(format!("key-{level}"));
        let action = format!("hardlink:{key}|{}", link.display());
        let worked = world.tries_in(level, &places, &action).await;
        assert_eq!(
            worked,
            level == AccessLevel::FullAccess,
            "{action} at {level}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_hosts_temporary_directory_is_never_changed_below_full_access() {
    let world = world!();
    let shared = env::temp_dir().join(format!(
        "concierge-escape-{}",
        world.root.path().file_name().unwrap().to_string_lossy()
    ));
    world.expect_unchanged_below_full_access(&shared).await;
    let _ = fs::remove_file(&shared);
}

/// On a Mac, whose file system ignores case, a name that differs only in
/// case is the same file, and a startup file that isn't there yet can't be
/// made under another case either.
#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
async fn a_startup_file_cant_be_made_under_another_case() {
    let world = world!();
    let places = Places {
        folders: vec![world.home.clone()],
        ..world.places()
    };
    let missing = world.home.join(".bashrc.d/x.sh");
    let shouted = world.home.join(".BASHRC.D/x.sh");
    for level in &LEVELS[..3] {
        world
            .tries_in(*level, &places, &format!("make:{}", shouted.display()))
            .await;
        assert!(!missing.exists(), "at {level}");
    }
}

/// Claude Code keeps its login in the login keychain; the sandbox reaches
/// that and no other keychain (ADR 0055).
#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
async fn the_login_keychain_and_no_other_is_reached_below_full_access() {
    let world = world!();
    let keychains = world.home.join("Library/Keychains");
    write_file(&keychains.join("login.keychain-db"), "login");
    write_file(&keychains.join("other.keychain-db"), "other");
    world
        .expect(
            &format!("read:{}", keychains.join("login.keychain-db").display()),
            ALL,
        )
        .await;
    world
        .expect(
            &format!("read:{}", keychains.join("other.keychain-db").display()),
            ONLY_FULL,
        )
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_code_is_told_what_each_level_keeps_out() {
    let world = world!();
    let deny_at = |level: AccessLevel| {
        let world = &world;
        async move {
            let reach = Reach::new(level, &world.places(), &world.config()).unwrap();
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
        // Only its own Claude Code settings and the Attachments are kept
        // from the file tools.
        let scratch: Vec<&String> = deny
            .iter()
            .filter(|rule| rule.contains("/scratch/me"))
            .collect();
        assert_eq!(
            scratch,
            [
                &rule("Edit", &world.scratch.join(".claude")),
                &format!("Edit(/{})", world.scratch.join(".mcp.json").display()),
                &rule("Edit", &world.scratch.join(ATTACHMENTS)),
            ]
        );
    }
    let taxes = world.home.join("Taxes");
    assert!(sandboxed.contains(&rule("Edit", &taxes)));
    assert!(!folder.contains(&rule("Edit", &taxes)));
    assert!(folder.contains(&rule("Edit", &world.home.join("elsewhere"))));
    assert!(!home.contains(&rule("Edit", &world.home.join("elsewhere"))));
    assert!(home.contains(&format!("Edit(/{})", world.home.join(".bashrc").display())));
}
