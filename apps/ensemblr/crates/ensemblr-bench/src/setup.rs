//! The temporary root, its git repos and `gh`, and the daemon on it
//! (ADR 0106): nothing under `~/Ensemblr` or the user's own places, and no
//! child keeps an inherited `ENSEMBLR_*` variable.
//!
//! When the app is measured, the root also gets the long transcript its
//! steps open and fling through (phase 8's §4): a Session of the first
//! Workspace that a daemon of its own, playing `markdown-mix` a thousand
//! times faster than real time, fills past 10,000 entries through the real
//! normalizer and store before the measured daemon starts. Its id is in
//! [`LONG_FILE`] under the root.

use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ensemblr_client::{Client, NewWorkspace, SourceRequest, WorkspacesEvent, places};
use ensemblr_core::SessionId;
use ensemblr_core::env::is_inherited_ensemblr;
use ensemblr_core::paths::{self, Places};
use ensemblr_core::product::Product;
use tempfile::TempDir;

use crate::{BenchError, Options, terminals};

/// What the bench calls itself in the daemon's log.
pub(crate) const CLIENT_NAME: &str = concat!("ensemblr-bench ", env!("CARGO_PKG_VERSION"));

/// Where the temporary root goes by default: real disk, so the store's
/// fsyncs are measured, and outside `~/Ensemblr`, which holds this
/// checkout and its `target/`.
const DEFAULT_PARENT: &str = "/var/tmp";

/// The bench's `gh`: signed in as `bench`, and nothing else works, so the
/// real `gh` and the network are never touched.
const GH: &str = "#!/bin/sh\n# ensemblr-bench's stand-in for gh.\nif [ \"$1 $2\" = \"api user\" ]; then echo bench; exit 0; fi\nexit 2\n";

/// The root's `config.json`: the setup wizard done, as for a returning
/// user. Left unset, the wizard opens whenever the daemon's config lands,
/// and landing after the bench selects its Workspace it covers the chat
/// for the whole run.
const CONFIG: &str =
    r#"{ "schemaVersion": 1, "app": { "onboarding": { "completedAt": "2026-01-01T00:00:00Z" } } }"#;

/// Every `git` gets these, the daemon's included, so the user's config
/// can't sign, prompt or run hooks.
const GIT_ENV: [(&str, &str); 6] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_AUTHOR_NAME", "bench"),
    ("GIT_AUTHOR_EMAIL", "bench@localhost"),
    ("GIT_COMMITTER_NAME", "bench"),
    ("GIT_COMMITTER_EMAIL", "bench@localhost"),
];

/// How many files each repo gets.
const FILES: usize = 30;

/// How many more the first repo gets for the palette's file index, a
/// hundred to a folder, when the app runs (phase 15).
const PALETTE_FILES: usize = 10_000;

/// Between two attempts to reach a starting daemon.
const READY_POLL: Duration = Duration::from_millis(5);

/// How long a daemon may take to answer, or to exit when asked.
const PATIENCE: Duration = Duration::from_secs(20);

/// The fake's stamp interval: every 4th text or thinking delta.
const STAMP_EVERY: &str = "4";

/// The fake's slow mode: every event waits 5 ms behind one lock.
const STALL_MS: &str = "5";

/// Where under the root the long transcript's Session is named.
const LONG_FILE: &str = "long-session";

/// What the long transcript plays.
const LONG_MODEL: &str = "fake/markdown-mix";

/// How much faster than real time its daemon plays.
const LONG_RATE: &str = "1000";

/// How many entries it holds at least.
const LONG_ENTRIES: u64 = 10_000;

/// How long seeding it may take.
const LONG_PATIENCE: Duration = Duration::from_secs(300);

/// Refuses `parent` when it is, or is under, a place Ensemblr Next never
/// touches in `home`: `~/Ensemblr` (this checkout among it), or
/// Ensemblr's and Concierge's config and data.
pub(crate) fn guard(parent: &Path, home: &Path) -> Result<(), BenchError> {
    let places = Places::under(parent);
    let channel = Product::built().channel;
    let forbidden = paths::forbidden(&places, home, channel).or_else(|| {
        paths::forbidden_resolved(&places, home, channel, |path| {
            fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
        })
    });
    match forbidden {
        Some(place) => Err(BenchError::Setup(format!(
            "the temporary root can't go in {}: {} is a place Ensemblr Next never touches",
            parent.display(),
            place.display()
        ))),
        None => Ok(()),
    }
}

/// The temporary root: the daemon's places (`ENSEMBLR_NEXT_DIRS`), with
/// [`CONFIG`] as their `config.json`, `bin/gh` and the repos under `src/`.
#[derive(Debug)]
pub(crate) struct Root {
    dir: TempDir,
}

impl Root {
    /// Makes one in `parent`, `/var/tmp` when `None`.
    pub(crate) fn create(parent: Option<&Path>) -> Result<Self, BenchError> {
        let parent = parent.unwrap_or_else(|| Path::new(DEFAULT_PARENT));
        if let Some(home) = places::home() {
            guard(parent, &home)?;
            // A symlink could still lead there.
            guard(
                &fs::canonicalize(parent)
                    .map_err(|error| setup_failed("the root's parent", &error))?,
                &home,
            )?;
        }
        let dir = tempfile::Builder::new()
            .prefix("ensemblr-bench-")
            .tempdir_in(parent)
            .map_err(|error| setup_failed("the temporary root", &error))?;
        let root = Self { dir };
        let bin = root.path().join("bin");
        fs::create_dir_all(&bin).map_err(|error| setup_failed("bin/", &error))?;
        fs::write(bin.join("gh"), GH).map_err(|error| setup_failed("bin/gh", &error))?;
        fs::set_permissions(bin.join("gh"), fs::Permissions::from_mode(0o755))
            .map_err(|error| setup_failed("bin/gh", &error))?;
        let places = Places::under(root.path());
        fs::create_dir_all(&places.config_dir)
            .and_then(|()| fs::write(places.config_file(), CONFIG))
            .map_err(|error| setup_failed("config.json", &error))?;
        Ok(root)
    }

    /// Its path.
    pub(crate) fn path(&self) -> &Path {
        self.dir.path()
    }

    /// Keeps it on disk, and answers its path.
    pub(crate) fn keep(self) -> PathBuf {
        self.dir.keep()
    }
}

/// A [`BenchError::Setup`] for `what`.
pub(crate) fn setup_failed(what: &str, error: &dyn std::fmt::Display) -> BenchError {
    BenchError::Setup(format!("{what}: {error}"))
}

/// The variables that point git at another repository, which a hook can
/// export; the daemon's `ELSEWHERE` list.
pub const GIT_ELSEWHERE: [&str; 8] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_PREFIX",
    "GIT_NAMESPACE",
];

/// `command` without the inherited variables it must not keep: every
/// `ENSEMBLR_*` (ADR 0106), the [`GIT_ELSEWHERE`] ones and `JOURNAL_STREAM`,
/// which would send the daemon's log to the journal.
pub(crate) fn scrub(command: &mut Command, inherited: &[(OsString, OsString)]) {
    for (name, _) in inherited {
        if is_inherited_ensemblr(name)
            || name == "JOURNAL_STREAM"
            || GIT_ELSEWHERE.iter().any(|elsewhere| name == elsewhere)
        {
            command.env_remove(name);
        }
    }
}

/// `program`, scrubbed of this process's inherited variables.
pub(crate) fn command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    scrub(&mut command, &std::env::vars_os().collect::<Vec<_>>());
    command
}

/// Runs `git args` in `dir`, returning its standard output.
pub(crate) async fn git_output(dir: &Path, args: &[&str]) -> Result<Vec<u8>, BenchError> {
    let mut command = command("git");
    command.current_dir(dir).args(args).envs(GIT_ENV);
    let output = tokio::process::Command::from(command)
        .output()
        .await
        .map_err(|error| setup_failed("git", &error))?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    Err(BenchError::Setup(format!(
        "git {args:?} in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&output.stderr).trim()
    )))
}

/// Runs `git args` in `dir`.
pub(crate) async fn git(dir: &Path, args: &[&str]) -> Result<(), BenchError> {
    git_output(dir, args).await.map(drop)
}

/// `src/p<n>` for each of `projects`: a repo on `main` with [`FILES`]
/// small files and, given a `printer`, its `.ensemblr/settings.toml`
/// (phase 9) in one commit; the first also the diff fixture's base and
/// [`PALETTE_FILES`] more, when `diff` asks for the app's fixtures (phases
/// 10 and 15).
pub(crate) async fn repos(
    root: &Root,
    projects: u32,
    printer: Option<&Path>,
    diff: bool,
) -> Result<Vec<PathBuf>, BenchError> {
    let settings = printer.map(terminals::settings).transpose()?;
    let mut repos = Vec::new();
    for project in 0..projects {
        let repo = root.path().join("src").join(format!("p{project}"));
        fs::create_dir_all(repo.join("src")).map_err(|error| setup_failed("a repo", &error))?;
        if let Some(settings) = &settings {
            fs::create_dir_all(repo.join(".ensemblr"))
                .map_err(|error| setup_failed("a repo", &error))?;
            fs::write(repo.join(".ensemblr/settings.toml"), settings)
                .map_err(|error| setup_failed("a repo's settings", &error))?;
        }
        git(&repo, &["init", "--quiet", "--initial-branch", "main"]).await?;
        for file in 0..FILES {
            let body = format!("pub fn f{file}() -> u32 {{\n    {file}\n}}\n");
            fs::write(repo.join("src").join(format!("f{file}.rs")), body)
                .map_err(|error| setup_failed("a repo's file", &error))?;
        }
        if diff && project == 0 {
            crate::diff::seed_base(&repo)
                .map_err(|error| setup_failed("the diff fixture's base", &error))?;
            many_files(&repo).map_err(|error| setup_failed("the palette's files", &error))?;
        }
        git(&repo, &["add", "."]).await?;
        git(
            &repo,
            &["commit", "--quiet", "--no-gpg-sign", "--message", "bench"],
        )
        .await?;
        repos.push(repo);
    }
    Ok(repos)
}

/// [`PALETTE_FILES`] small files under `repo/notes/`, a hundred to a
/// folder.
fn many_files(repo: &Path) -> std::io::Result<()> {
    for file in 0..PALETTE_FILES {
        let folder = repo.join("notes").join(format!("n{:03}", file / 100));
        if file % 100 == 0 {
            fs::create_dir_all(&folder)?;
        }
        fs::write(folder.join(format!("note-{file}.md")), "A note.\n")?;
    }
    Ok(())
}

/// The daemon's command on `root`: no inherited `ENSEMBLR_*`, its places
/// under `root`, `root/bin` first on its `PATH`, and the fake on.
pub(crate) fn daemon_command(
    options: &Options,
    root: &Path,
    inherited: &[(OsString, OsString)],
) -> Command {
    let environment = Product::built().channel.spec().environment;
    let mut command = Command::new(&options.daemon);
    scrub(&mut command, inherited);
    let mut path = root.join("bin").into_os_string();
    if let Some((_, inherited)) = inherited.iter().find(|(name, _)| name == "PATH") {
        path.push(":");
        path.push(inherited);
    }
    command
        .env(environment.dirs, root)
        .env("PATH", path)
        .envs(GIT_ENV)
        .env(environment.fake_harness, "1")
        .env(environment.fake_scripts, &options.scripts)
        .env(environment.fake_rate, options.rate.to_string())
        .env(environment.fake_seed, options.seed.to_string())
        .env(environment.fake_stamp_every, STAMP_EVERY)
        .stdin(Stdio::null());
    if options.slow {
        command.env(environment.fake_stall_ms, STALL_MS);
    }
    command
}

/// A daemon the bench started, and its client.
#[derive(Debug)]
pub(crate) struct Daemon {
    child: tokio::process::Child,
    /// Its process.
    pub(crate) pid: u32,
    /// From spawning it to its first `Status` answer.
    pub(crate) ready: Duration,
    /// The client it answered.
    pub(crate) client: Client,
}

impl Daemon {
    /// Starts the daemon on `root` with `extra` variables, as
    /// [`Self::spawn`] does. When `options` measure the app and the long
    /// transcript the app opens isn't there yet, it seeds that first.
    ///
    /// # Errors
    ///
    /// What seeding or [`Self::spawn`] fails with, and
    /// [`BenchError::Setup`] when seeding takes over 5 minutes.
    pub(crate) async fn start_with(
        options: &Options,
        root: &Path,
        extra: &[(&str, &str)],
    ) -> Result<Self, BenchError> {
        if options.app.is_some() && long_session(root).is_none() {
            tokio::time::timeout(LONG_PATIENCE, seed_long(options, root))
                .await
                .map_err(|_| {
                    BenchError::Setup("seeding the long transcript took over 5 minutes".to_owned())
                })??;
        }
        Self::spawn(options, root, extra).await
    }

    /// Starts the daemon on `root` with `extra` variables, and waits until
    /// it answers `Status`. Its output goes to `root/daemon.out`; it logs
    /// to `root/data/daemon.log`. `options` name the daemon's binary.
    ///
    /// # Errors
    ///
    /// [`BenchError::Setup`] when `daemon.out` can't be opened, the daemon
    /// can't be spawned, it exits before it answers, or it doesn't answer
    /// in 20 s.
    pub(crate) async fn spawn(
        options: &Options,
        root: &Path,
        extra: &[(&str, &str)],
    ) -> Result<Self, BenchError> {
        let out = OpenOptions::new()
            .create(true)
            .append(true)
            .open(root.join("daemon.out"))
            .map_err(|error| setup_failed("daemon.out", &error))?;
        let err = out
            .try_clone()
            .map_err(|error| setup_failed("daemon.out", &error))?;
        let mut command = daemon_command(options, root, &std::env::vars_os().collect::<Vec<_>>());
        command.envs(extra.iter().copied()).stdout(out).stderr(err);
        let socket = Places::under(root).socket;
        let started = Instant::now();
        let mut child = tokio::process::Command::from(command)
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| setup_failed(&options.daemon.display().to_string(), &error))?;
        let pid = child.id().unwrap_or_default();
        let client = tokio::time::timeout(PATIENCE, first_answer(&mut child, &socket, root))
            .await
            .map_err(|_| BenchError::Setup("the daemon didn't answer in 20 s".to_owned()))??;
        let ready = started.elapsed();
        Ok(Self {
            child,
            pid,
            ready,
            client,
        })
    }

    /// Asks the daemon to stop, and waits until it has exited.
    pub(crate) async fn stop(mut self) -> Result<(), BenchError> {
        let stopped = self.client.stop().await;
        let exited = tokio::time::timeout(PATIENCE, self.child.wait()).await;
        match (stopped, exited) {
            (Ok(()), Ok(Ok(_))) => Ok(()),
            (Err(error), _) => Err(BenchError::Run(format!("stopping the daemon: {error}"))),
            (_, _) => Err(BenchError::Run(
                "the daemon didn't exit when asked".to_owned(),
            )),
        }
    }
}

/// The long transcript's Session under `root`, once setup seeded it.
pub(crate) fn long_session(root: &Path) -> Option<SessionId> {
    fs::read_to_string(root.join(LONG_FILE))
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// Seeds the long transcript in the first repo's first Workspace, which
/// `load::workspaces` keeps: a daemon at [`LONG_RATE`] plays
/// [`LONG_MODEL`], a turn and `continue` at a time, until the Session
/// holds [`LONG_ENTRIES`], and stops.
async fn seed_long(options: &Options, root: &Path) -> Result<(), BenchError> {
    let fake_rate = Product::built().channel.spec().environment.fake_rate;
    let daemon = Daemon::spawn(options, root, &[(fake_rate, LONG_RATE)]).await?;
    let client = &daemon.client;
    let seeding = |what: &'static str| {
        move |error: ensemblr_client::ClientError| {
            BenchError::Setup(format!("seeding the long transcript, {what}: {error}"))
        }
    };
    let project = client
        .add_project(root.join("src").join("p0"))
        .await
        .map_err(seeding("adding its Project"))?;
    let workspace = client
        .create_workspace(NewWorkspace {
            id: None,
            project: project.id,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: Some(crate::load::name(0)),
            prompt: None,
        })
        .await
        .map_err(seeding("creating its Workspace"))?
        .summary
        .id;
    let mut summaries = client
        .subscribe_workspaces()
        .await
        .map_err(seeding("subscribing"))?;
    let session = client
        .start_session(workspace, LONG_MODEL, "go")
        .await
        .map_err(seeding("starting it"))?
        .id;
    let mut held = 0;
    loop {
        // Idle, and holding more than before: the turn ended.
        let event = summaries.next().await.map_err(seeding("following it"))?;
        let WorkspacesEvent::SessionsChanged(changed) = event else {
            continue;
        };
        let idle = changed.iter().any(|summary| {
            summary.id == session && matches!(summary.state, ensemblr_client::SessionState::Idle)
        });
        if !idle {
            continue;
        }
        let newest = client
            .read_timeline(session, None, 1)
            .await
            .map_err(seeding("reading it"))?
            .entries
            .last()
            .map_or(0, |entry| entry.seq.0);
        if newest >= LONG_ENTRIES {
            break;
        }
        if newest > held {
            held = newest;
            client
                .send_message(session, "continue")
                .await
                .map_err(seeding("continuing it"))?;
        }
    }
    drop(summaries);
    daemon.stop().await?;
    fs::write(root.join(LONG_FILE), session.to_string())
        .map_err(|error| setup_failed(LONG_FILE, &error))
}

/// Connects and asks `Status` every [`READY_POLL`] until the daemon
/// answers, or fails when it exits first.
async fn first_answer(
    child: &mut tokio::process::Child,
    socket: &Path,
    root: &Path,
) -> Result<Client, BenchError> {
    loop {
        if let Ok(client) = Client::connect(socket, CLIENT_NAME).await
            && client.status().await.is_ok()
        {
            return Ok(client);
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(BenchError::Setup(format!(
                "the daemon exited ({status}); see {}",
                root.join("data/daemon.log").display()
            )));
        }
        tokio::time::sleep(READY_POLL).await;
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::{OsStr, OsString};
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::{Root, daemon_command, guard, scrub};
    use crate::Options;

    fn inherited() -> Vec<(OsString, OsString)> {
        [
            ("ENSEMBLR_CONTROL_TOKEN", "secret"),
            ("ENSEMBLR_CONTROL_URL", "http://127.0.0.1:1"),
            ("ENSEMBLR_NEXT_DIRS", "/home/u/.local/share/ensemblr-next"),
            ("ENSEMBLR_NEXT_FAKE_STALL_MS", "100"),
            ("JOURNAL_STREAM", "8:1234"),
            ("PATH", "/usr/bin"),
            ("HOME", "/home/u"),
        ]
        .into_iter()
        .map(|(name, value)| (name.into(), value.into()))
        .collect()
    }

    /// What `command` sets `name` to.
    fn set(command: &Command, name: &str) -> Option<PathBuf> {
        command
            .get_envs()
            .find(|(key, _)| *key == OsStr::new(name))
            .and_then(|(_, value)| value.map(PathBuf::from))
    }

    /// Whether `command` removes `name`.
    fn removes(command: &Command, name: &str) -> bool {
        command
            .get_envs()
            .any(|(key, value)| key == OsStr::new(name) && value.is_none())
    }

    #[test]
    fn a_child_keeps_no_inherited_ensemblr_variable() {
        let mut command = Command::new("true");

        scrub(&mut command, &inherited());

        let removed: Vec<_> = command
            .get_envs()
            .filter(|(_, value)| value.is_none())
            .map(|(name, _)| name.to_owned())
            .collect();
        assert_eq!(
            removed,
            [
                "ENSEMBLR_CONTROL_TOKEN",
                "ENSEMBLR_CONTROL_URL",
                "ENSEMBLR_NEXT_DIRS",
                "ENSEMBLR_NEXT_FAKE_STALL_MS",
                "JOURNAL_STREAM"
            ]
        );
    }

    #[test]
    fn a_child_keeps_no_inherited_git_repository_variable() {
        let mut command = Command::new("true");
        let inherited = [("GIT_DIR".into(), "/real/.git".into())];

        scrub(&mut command, &inherited);

        assert!(removes(&command, "GIT_DIR"));
    }

    #[test]
    fn the_daemon_gets_its_root_the_fake_and_the_benchs_gh() {
        let options = Options {
            daemon: "/x/ensemblr-daemon".into(),
            scripts: "/x/scripts".into(),
            rate: 2.5,
            ..Options::default()
        };

        let command = daemon_command(&options, Path::new("/var/tmp/b"), &inherited());

        let path = |value: &str| Some(PathBuf::from(value));
        assert_eq!(set(&command, "ENSEMBLR_NEXT_DIRS"), path("/var/tmp/b"));
        assert_eq!(set(&command, "PATH"), path("/var/tmp/b/bin:/usr/bin"));
        assert_eq!(set(&command, "ENSEMBLR_NEXT_FAKE_HARNESS"), path("1"));
        assert_eq!(
            set(&command, "ENSEMBLR_NEXT_FAKE_SCRIPTS"),
            path("/x/scripts")
        );
        assert_eq!(set(&command, "ENSEMBLR_NEXT_FAKE_RATE"), path("2.5"));
        assert_eq!(set(&command, "ENSEMBLR_NEXT_FAKE_STAMP_EVERY"), path("4"));
        assert!(removes(&command, "ENSEMBLR_NEXT_FAKE_STALL_MS"));
        assert!(removes(&command, "ENSEMBLR_CONTROL_TOKEN"));
        assert_eq!(set(&command, "GIT_CONFIG_GLOBAL"), path("/dev/null"));
    }

    #[test]
    fn slow_mode_stalls_every_event_5_ms() {
        let options = Options {
            slow: true,
            ..Options::default()
        };

        let command = daemon_command(&options, Path::new("/var/tmp/b"), &inherited());

        assert_eq!(
            set(&command, "ENSEMBLR_NEXT_FAKE_STALL_MS"),
            Some("5".into())
        );
    }

    #[test]
    fn the_root_never_goes_under_ensemblr_or_the_users_places() {
        let home = Path::new("/home/u");

        assert!(guard(Path::new("/var/tmp"), home).is_ok());
        assert!(guard(Path::new("/home/u/Ensemblr-next"), home).is_ok());
        for refused in [
            "/home/u/Ensemblr",
            "/home/u/Ensemblr/workspaces/concierge/schubert/target",
            "/home/u/ensemblr/x",
            "/home/u/.local/share/concierge",
            "/home/u/.config/ensemblr",
            "/home/u/x/../Ensemblr",
        ] {
            assert!(guard(Path::new(refused), home).is_err(), "{refused}");
        }
    }

    #[test]
    fn a_root_holds_the_benchs_gh_and_goes_with_it() {
        let parent = tempfile::tempdir().unwrap();

        let root = Root::create(Some(parent.path())).unwrap();
        let path = root.path().to_owned();

        assert!(path.starts_with(parent.path()));
        assert!(
            path.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("ensemblr-bench-")
        );
        let gh = Command::new(path.join("bin/gh"))
            .args(["api", "user"])
            .output()
            .unwrap();
        assert_eq!(gh.stdout, b"bench\n");
        let other = Command::new(path.join("bin/gh"))
            .args(["pr", "view"])
            .status()
            .unwrap();
        assert_eq!(other.code(), Some(2));
        drop(root);
        assert!(!path.exists());
    }

    #[test]
    fn a_roots_config_has_the_setup_wizard_done() {
        use ensemblr_core::config::{parse, resolve::resolve_raw, spec::SettingId};
        use ensemblr_core::paths::Places;
        use std::fs;

        let parent = tempfile::tempdir().unwrap();
        let root = Root::create(Some(parent.path())).unwrap();

        let text = fs::read_to_string(Places::under(root.path()).config_file()).unwrap();
        let loaded = parse(&text).unwrap();
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
        let done = resolve_raw(&loaded.raw)
            .into_iter()
            .find(|resolved| resolved.id == SettingId::OnboardingCompletedAt)
            .unwrap();
        assert!(done.value.is_string(), "{:?}", done.value);
    }
}
