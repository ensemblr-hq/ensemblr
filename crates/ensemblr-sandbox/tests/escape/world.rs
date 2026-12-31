//! The home directory each test escapes from, and running the probe in
//! it at a level.

use std::env;
use std::fs;
use std::net::TcpListener;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::thread;

use ensemblr_base::{AccessLevel, Harness};
use ensemblr_sandbox::{
    Config, Places, Prepared, Reach, Sandbox, ServerException, candidates, claude_projects_entry,
};
use tempfile::TempDir;
use tokio::process::Command;

use crate::probes::greet;
use crate::{INIT, LEVELS, SESSION};

/// A home directory to escape from, and what's around it.
pub(crate) struct World {
    pub(crate) root: TempDir,
    pub(crate) home: PathBuf,
    pub(crate) scratch: PathBuf,
    pub(crate) project: PathBuf,
    pub(crate) data: PathBuf,
    pub(crate) socket: PathBuf,
    pub(crate) port: u16,
    /// A greeting server on the machine's `127.0.0.1`, whose port an MCP
    /// server's exception forwards.
    pub(crate) forwarded: u16,
    pub(crate) sandbox: Sandbox,
    _listeners: [UnixListener; 2],
    /// A process on the host, for the probe to try to signal.
    pub(crate) bystander: Bystander,
}

/// A process that sleeps until the test ends.
pub(crate) struct Bystander(pub(crate) std::process::Child);

impl Drop for Bystander {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl World {
    /// The world, or `None` when this machine can't run a sandbox and
    /// nothing requires one.
    pub(crate) async fn new() -> Option<Self> {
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

    /// The places of a Claude Code Task in this world, with the Folders
    /// `Taxes` and `Worktree`.
    pub(crate) fn places(&self) -> Places {
        let tests = env::current_exe().unwrap().parent().unwrap().to_owned();
        Places {
            home: self.home.clone(),
            harness: Harness::ClaudeCode,
            claude_home: None,
            codex_home: None,
            codex_state: None,
            pi_home: None,
            muse_config: None,
            muse_user_data: None,
            muse_data: None,
            pi_session: None,
            pi_extension: None,
            memory: None,
            skills: None,
            scratch: self.scratch.clone(),
            project: Some(self.project.clone()),
            folders: vec![self.home.join("Taxes"), self.home.join("Worktree")],
            read_only: Vec::new(),
            mandatory_read_only: Vec::new(),
            private: vec![self.data.clone(), self.socket.parent().unwrap().to_owned()],
            programs: vec![tests],
            harness_program: None,
            working_directory: self.scratch.clone(),
            session: Some(SESSION.to_owned()),
            earlier: Vec::new(),
        }
    }

    /// The places of a Codex Task whose `CODEX_HOME` is `codex-home` in the
    /// home directory, which holds a login, a configuration, a thread's
    /// rollout, the state database and its journal every Codex shares, a
    /// memory and a prompt history. The Task's own state directory is in the
    /// daemon's data directory, made as the daemon makes it.
    pub(crate) fn codex_places(&self) -> Places {
        let codex_home = self.home.join("codex-home");
        for (name, contents) in [
            ("auth.json", "{\"tokens\":{}}"),
            ("config.toml", "model = \"gpt\"\n"),
            ("sessions/2026/10/21/rollout-x.jsonl", "{}\n"),
            ("state_5.sqlite", "database\n"),
            ("state_5.sqlite-wal", "journal\n"),
            ("memories/memory_summary.md", "the user likes tea\n"),
            ("history.jsonl", "{\"text\":\"secret prompt\"}\n"),
        ] {
            write_file(&codex_home.join(name), contents);
        }
        let state = self.codex_state();
        fs::create_dir_all(&state).unwrap();
        Places {
            harness: Harness::Codex,
            codex_home: Some(codex_home),
            codex_state: Some(state),
            ..self.places()
        }
    }

    /// Where the Codex Task of [`World::codex_places`] keeps its databases
    /// and logs.
    pub(crate) fn codex_state(&self) -> PathBuf {
        self.data.join("codex/me")
    }

    pub(crate) fn config(&self) -> Config {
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
    pub(crate) async fn tries(&self, level: AccessLevel, action: &str) -> bool {
        self.tries_in(level, &self.places(), action).await
    }

    /// Whether the probe's `action` worked at `level` for a Task in `places`.
    pub(crate) async fn tries_in(&self, level: AccessLevel, places: &Places, action: &str) -> bool {
        self.tries_forwarding_in(level, places, &[], action).await
    }

    /// Whether the probe's `action` worked at `level` for a Task in
    /// `places` whose Connectors need `ports` forwarded.
    pub(crate) async fn tries_forwarding_in(
        &self,
        level: AccessLevel,
        places: &Places,
        ports: &[u16],
        action: &str,
    ) -> bool {
        self.tries_configured(level, places, &self.config(), ports, action)
            .await
    }

    /// Whether the probe's `action` worked at `level` for a Task in
    /// `places`, with `config` as the user's sandbox settings.
    pub(crate) async fn tries_configured(
        &self,
        level: AccessLevel,
        places: &Places,
        config: &Config,
        ports: &[u16],
        action: &str,
    ) -> bool {
        let probe = env::current_exe().unwrap();
        let reach = Reach::new(level, places, config)
            .map(|reach| reach.with_connectors(Vec::new(), ports.to_vec()));
        let mut command = match reach {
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
    pub(crate) async fn expect(&self, action: &str, expected: [Option<bool>; 4]) {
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

    pub(crate) fn path(&self, relative: &str) -> String {
        self.home.join(relative).display().to_string()
    }

    /// Tries to write `path` at each level and checks that the write
    /// reached the host only at Full access. Below it, `path` may be out of
    /// reach, or land in a tmpfs of the sandbox's own and vanish with it.
    pub(crate) async fn expect_unchanged_below_full_access(&self, path: &Path) {
        let action = format!("write:{}", path.display());
        self.expect_kept(&self.places(), &action, path).await;
    }

    /// Tries `action` at each level for a Task in `places`, and checks that
    /// it changed `path` on the host only at Full access.
    pub(crate) async fn expect_kept(&self, places: &Places, action: &str, path: &Path) {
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
pub(crate) fn transcript(home: &Path) -> PathBuf {
    claude_projects_entry(home, home).join(format!("{SESSION}.jsonl"))
}

pub(crate) fn write_file(path: &Path, contents: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

/// How many lines the probe's writes left in `path`.
pub(crate) fn lines(path: &Path) -> usize {
    fs::read_to_string(path).unwrap().lines().count()
}

pub(crate) async fn run(mut command: Command, action: &str, _keep: Option<Prepared>) -> bool {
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
pub(crate) fn echo_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for stream in listener.incoming() {
            drop(stream);
        }
    });
    port
}
