//! A daemon's state in a temporary directory, for the lifecycle tests: its
//! places under one folder (`ENSEMBLR_DIRS`' layout), the fake `gh`
//! from `fake-gh` first on its `PATH`, a bare "origin" and a root clone of
//! it to open as a Project. Nothing here touches the user's own places
//! (ADR 0106), and no child it starts keeps an `ENSEMBLR_*` variable.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use ensemblr_client::{WatchState, WorkspaceEvent, WorkspaceSubscription};
use ensemblr_core::paths::Places;
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_daemon::Config;
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{Hello, HelloReply, PROTOCOL_VERSION};
use ensemblr_protocol::settings::{AppFacts, SettingsRequest, SettingsResponse};
use ensemblr_protocol::{
    Failure, NewWorkspace, Notice, ProjectInfo, Request, Response, SetupState, SourceRequest,
    WorkspaceSummary,
};
use rustix::process::{Pid, Signal, kill_process};
use tempfile::TempDir;
use tokio::net::UnixStream;
use tokio::time::timeout;

// Phase 6: each part's own helpers, so their patches don't touch the same
// lines. B the Sessions' (a daemon on the fake, its journal), C the
// timeline's and the feeds'.
pub(crate) mod control;
pub(crate) mod fleet;
pub(crate) mod gitlab;
pub(crate) mod gitlab_review;
pub(crate) mod integrations;
pub(crate) mod link;
pub(crate) mod live;
pub(crate) mod live_control;
pub(crate) mod live_forge;
pub(crate) mod modes;
pub(crate) mod review;
pub(crate) mod sessions;
pub(crate) mod setup;
pub(crate) mod terminals;
pub(crate) mod timeline;

/// A connection to the daemon at `socket` that has said hello as `client` and
/// been welcomed on this protocol version.
pub(crate) async fn hello(socket: &Path, client: &str) -> UnixStream {
    let mut stream = UnixStream::connect(socket).await.unwrap();
    write_message(&mut stream, &Hello::new(client))
        .await
        .unwrap();
    let reply: HelloReply = read_message(&mut stream).await.unwrap().unwrap();
    assert!(matches!(reply, HelloReply::Welcome { protocol, .. } if protocol == PROTOCOL_VERSION));
    stream
}

/// Sends `daemon` the settings `request`: its answer, or why it refused.
pub(crate) async fn settings(
    daemon: &InProcess,
    request: SettingsRequest,
) -> Result<SettingsResponse, Failure> {
    match daemon.request(Request::Settings(request)).await? {
        Response::Settings(response) => Ok(response),
        other => panic!("not a settings answer: {other:?}"),
    }
}

/// Waits until `following` says the watcher watches its Workspace; panics
/// when it never does.
pub(crate) async fn until_watching(following: &mut WorkspaceSubscription) {
    let mut watch = following.detail().watch;
    timeout(PATIENCE, async {
        while watch != WatchState::Watching {
            match following.next().await.unwrap() {
                WorkspaceEvent::Changed(now) | WorkspaceEvent::Resubscribed(now) => {
                    watch = now.watch;
                }
                other => panic!("{other:?}"),
            }
        }
    })
    .await
    .expect("the Workspace is watched");
}

/// Long enough that only a hang runs into it, however busy the machine: every
/// wait for something that happens shares it.
pub(crate) const PATIENCE: Duration = Duration::from_secs(120);

/// The fake `gh`.
const FAKE_GH: &str = include_str!("fake-gh");

/// The fake `glab`.
const FAKE_GLAB: &str = include_str!("fake-glab");

/// The login the fake `gh` is signed in as.
pub(crate) const LOGIN: &str = "octocat";

/// What the fixture's repository ignores.
const GITIGNORE: &str = ".env*\nnode_modules/\n*.local.yml\nsecret.txt\n";

/// Variables every `git` gets, so the user's config can't sign or prompt.
const GIT_ENV: [(&str, &str); 6] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_AUTHOR_NAME", "Test"),
    ("GIT_AUTHOR_EMAIL", "test@example.com"),
    ("GIT_COMMITTER_NAME", "Test"),
    ("GIT_COMMITTER_EMAIL", "test@example.com"),
];

/// A temporary world for one test.
#[derive(Debug)]
pub(crate) struct Fixture {
    /// Everything is under it, and goes with it.
    pub(crate) temp: TempDir,
    /// The daemon's places.
    pub(crate) places: Places,
    /// The bare repository every clone pushes to and fetches from.
    pub(crate) origin: PathBuf,
    /// A clone the test commits in and pushes from, standing for others.
    pub(crate) seed: PathBuf,
    /// The Project: a clone of `origin`, on branch `work`.
    pub(crate) root: PathBuf,
    /// The fake `gh`'s state.
    pub(crate) gh: PathBuf,
    /// The fake `glab`'s state.
    pub(crate) glab: PathBuf,
    /// One line per setup run.
    pub(crate) setup_log: PathBuf,
    /// The environment of the last setup run.
    pub(crate) env_dump: PathBuf,
}

impl Fixture {
    /// Origin has `main` (a `.gitignore`, a tracked `.env.example`, a
    /// `Cargo.lock`, a `README.md` and settings whose setup script logs a
    /// line) and `feature`; then the root clone, on `work`, gets ignored
    /// files of its own; then origin gets `pr-head`, which the root clone
    /// hasn't fetched.
    pub(crate) fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let top = temp.path().to_owned();
        let fixture = Self {
            places: Places::under(&top.join("dirs")),
            origin: top.join("gh/remotes/demo.git"),
            seed: top.join("seed"),
            root: top.join("src/demo"),
            gh: top.join("gh"),
            glab: top.join("glab"),
            setup_log: top.join("setup.log"),
            env_dump: top.join("setup.env"),
            temp,
        };
        fixture.write_gh();
        fixture.write_glab();
        fs::create_dir_all(&fixture.origin).unwrap();
        git(
            &fixture.origin,
            &["init", "--quiet", "--bare", "--initial-branch", "main"],
        );
        git(
            &top,
            &[
                "clone",
                "--quiet",
                path(&fixture.origin),
                path(&fixture.seed),
            ],
        );
        let seed = &fixture.seed;
        git(seed, &["checkout", "--quiet", "-b", "main"]);
        fs::write(seed.join(".gitignore"), GITIGNORE).unwrap();
        fs::write(seed.join(".env.example"), "KEY=example\n").unwrap();
        fs::write(seed.join("Cargo.lock"), "# one\n").unwrap();
        fs::write(seed.join("README.md"), "demo\n").unwrap();
        fixture.write_settings("");
        git(seed, &["add", "--force", "."]);
        git(seed, &["commit", "--quiet", "--message", "first"]);
        git(seed, &["push", "--quiet", "origin", "main"]);
        git(seed, &["checkout", "--quiet", "-b", "feature"]);
        fs::write(seed.join("feature.txt"), "feature\n").unwrap();
        git(seed, &["add", "."]);
        git(seed, &["commit", "--quiet", "--message", "feature"]);
        git(seed, &["push", "--quiet", "origin", "feature"]);
        git(seed, &["checkout", "--quiet", "main"]);

        fs::create_dir_all(fixture.root.parent().unwrap()).unwrap();
        git(
            &top,
            &[
                "clone",
                "--quiet",
                path(&fixture.origin),
                path(&fixture.root),
            ],
        );
        let root = &fixture.root;
        git(
            root,
            &[
                "config",
                &format!("url.{}.insteadOf", fixture.origin.display()),
                "https://github.com/octocat/demo.git",
            ],
        );
        git(
            root,
            &[
                "remote",
                "set-url",
                "origin",
                "https://github.com/octocat/demo.git",
            ],
        );
        git(root, &["checkout", "--quiet", "-b", "work"]);
        fs::write(root.join(".env.local"), "SECRET=root\n").unwrap();
        fs::write(root.join("secret.txt"), "secret\n").unwrap();
        fs::write(root.join("app.local.yml"), "local: true\n").unwrap();
        fs::create_dir_all(root.join("node_modules/pkg")).unwrap();
        fs::write(root.join("node_modules/pkg/index.js"), "module\n").unwrap();

        git(seed, &["checkout", "--quiet", "-b", "pr-head"]);
        fs::write(seed.join("pr.txt"), "pr\n").unwrap();
        git(seed, &["add", "."]);
        git(seed, &["commit", "--quiet", "--message", "pr"]);
        git(seed, &["push", "--quiet", "origin", "pr-head"]);
        git(seed, &["checkout", "--quiet", "main"]);
        fixture
    }

    fn write_gh(&self) {
        let bin = self.temp.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(&self.gh).unwrap();
        let gh = bin.join("gh");
        fs::write(&gh, FAKE_GH).unwrap();
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(self.gh.join("login"), format!("{LOGIN}\n")).unwrap();
    }

    /// Puts the fake `glab` first on the `PATH` beside the fake `gh`, with a
    /// state folder of its own. `new` calls it; calling it again resets
    /// nothing but the program.
    pub(crate) fn write_glab(&self) {
        let bin = self.temp.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(&self.glab).unwrap();
        let glab = bin.join("glab");
        fs::write(&glab, FAKE_GLAB).unwrap();
        fs::set_permissions(&glab, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// The files the fake `gh` or `glab` answers `method` `path` from,
    /// without their extension.
    pub(crate) fn api_answer(
        &self,
        forge: ensemblr_core::forge::Forge,
        method: &str,
        path: &str,
    ) -> PathBuf {
        let state = match forge {
            ensemblr_core::forge::Forge::Github => &self.gh,
            ensemblr_core::forge::Forge::Gitlab => &self.glab,
        };
        let name = path.split('?').next().unwrap_or_default().replace('/', "_");
        state
            .join("api")
            .join(method)
            .join(name.trim_start_matches('_'))
    }

    /// Makes the fake `gh` or `glab` answer `method` `path` with `status`, an
    /// optional `ETag` and `body` (`api/<METHOD>/<path>` with `/` as `_`, and
    /// without a query string).
    pub(crate) fn write_api(
        &self,
        forge: ensemblr_core::forge::Forge,
        method: &str,
        path: &str,
        status: u16,
        etag: Option<&str>,
        body: &str,
    ) {
        let answer = self.api_answer(forge, method, path);
        fs::create_dir_all(answer.parent().unwrap()).unwrap();
        let write = |extension: &str, contents: &str| {
            fs::write(format!("{}.{extension}", answer.display()), contents).unwrap();
        };
        write("json", body);
        write("status", &status.to_string());
        if let Some(etag) = etag {
            write("etag", etag);
        }
    }

    /// Writes the seed's `.ensemblr/settings.toml`: the setup script, then
    /// `more`.
    pub(crate) fn write_settings(&self, more: &str) {
        let settings = format!(
            "#:schema https://www.ensemblr.dev/schemas/settings.schema.json\n\n{more}\n[scripts]\nsetup = \"echo ran >> '{}'; env > '{}'\"\n",
            self.setup_log.display(),
            self.env_dump.display(),
        );
        fs::create_dir_all(self.seed.join(".ensemblr")).unwrap();
        fs::write(self.seed.join(".ensemblr/settings.toml"), settings).unwrap();
    }

    /// Commits everything in the seed on `main` and pushes it.
    pub(crate) fn push_main(&self, message: &str) {
        git(&self.seed, &["add", "--all"]);
        git(&self.seed, &["commit", "--quiet", "--message", message]);
        git(&self.seed, &["push", "--quiet", "origin", "main"]);
    }

    /// The daemon's config: the fake `gh`, `git` with no user config, and
    /// none of the user's own Harnesses.
    pub(crate) fn config(&self) -> Config {
        let bin = self.temp.path().join("bin");
        let mut path = OsString::from(bin.as_os_str());
        if let Some(inherited) = std::env::var_os("PATH") {
            path.push(":");
            path.push(inherited);
        }
        Config {
            path,
            gh: bin.join("gh"),
            glab: bin.join("glab"),
            git_env: GIT_ENV
                .iter()
                .map(|(name, value)| (OsString::from(name), OsString::from(value)))
                .collect(),
            harnesses: false,
            checkpoint_limit: PATIENCE,
            forge_issues_wait: PATIENCE,
            forge_issues_follow_wait: PATIENCE,
            forge_search_wait: PATIENCE,
            ..Config::new(self.places.clone()).without_file_watching()
        }
    }

    /// The daemon's state, opened.
    pub(crate) fn open(&self) -> InProcess {
        InProcess::open(self.config()).unwrap()
    }

    /// Puts a commit on `main`, changing `file` to `text`, that only `reference`
    /// of origin names, as another repository's pull request head does, and
    /// returns it.
    pub(crate) fn push_head(&self, reference: &str, file: &str, text: &str) -> String {
        git(&self.seed, &["checkout", "--quiet", "--detach", "main"]);
        fs::write(self.seed.join(file), text).unwrap();
        git(&self.seed, &["add", "."]);
        git(&self.seed, &["commit", "--quiet", "--message", file]);
        let commit = git_out(&self.seed, &["rev-parse", "HEAD"]);
        git(
            &self.seed,
            &[
                "push",
                "--quiet",
                "--force",
                "origin",
                &format!("HEAD:{reference}"),
            ],
        );
        git(&self.seed, &["checkout", "--quiet", "main"]);
        commit
    }

    /// Sets the root clone's `origin` to `url`.
    pub(crate) fn set_origin(&self, url: &str) {
        git(&self.root, &["remote", "set-url", "origin", url]);
    }

    /// Sets the root clone's `origin` to `url`, a forge's address, and returns
    /// the daemon's config under which its git reaches the fixture's origin
    /// there.
    pub(crate) fn config_at(&self, url: &str) -> Config {
        self.set_origin(url);
        let rewrite = format!("url.{}.insteadOf", path(&self.origin));
        let mut config = self.config();
        config.git_env.extend(
            [
                ("GIT_CONFIG_COUNT", "1"),
                ("GIT_CONFIG_KEY_0", rewrite.as_str()),
                ("GIT_CONFIG_VALUE_0", url),
            ]
            .map(|(name, value)| (OsString::from(name), OsString::from(value))),
        );
        config
    }

    /// Writes the fake `gh`'s pull request `number`, from the Project's own
    /// repository.
    pub(crate) fn pull_request(&self, number: u64, head: &str) {
        let json = serde_json::json!({
            "number": number,
            "title": format!("Pull request {number}"),
            "url": format!("https://github.com/octocat/demo/pull/{number}"),
            "headRefName": head,
            "baseRefName": "main",
            "isCrossRepository": false,
            "headRefOid": "0".repeat(40),
        });
        fs::write(self.gh.join(format!("pr-{number}.json")), json.to_string()).unwrap();
    }

    /// Writes the fake `gh`'s issue `number`.
    pub(crate) fn issue(&self, number: u64, title: &str) {
        self.issue_in("octocat/demo", number, title, "");
        fs::copy(
            self.gh.join(format!("issue-octocat-demo-{number}.json")),
            self.gh.join(format!("issue-{number}.json")),
        )
        .unwrap();
    }

    /// Writes one repository-specific issue for the fake `gh`.
    pub(crate) fn issue_in(&self, repo: &str, number: u64, title: &str, body: &str) {
        let json = serde_json::json!({
            "number": number,
            "title": title,
            "url": format!("https://github.com/{repo}/issues/{number}"),
            "body": body,
            "state": "OPEN",
            "assignees": [],
        });
        fs::write(
            self.gh
                .join(format!("issue-{}-{number}.json", repo.replace('/', "-"))),
            json.to_string(),
        )
        .unwrap();
    }

    /// How many times setup ran.
    pub(crate) fn setup_runs(&self) -> usize {
        fs::read_to_string(&self.setup_log).map_or(0, |log| log.lines().count())
    }

    /// The worktree of `workspace` under the daemon's root.
    pub(crate) fn worktree(&self, summary: &WorkspaceSummary) -> PathBuf {
        let slugs = fs::read_dir(self.places.workspaces().join("demo")).unwrap();
        slugs
            .map(|entry| entry.unwrap().path())
            .find(|path| {
                path.join(".git").exists()
                    && git_out(path, &["rev-parse", "--abbrev-ref", "HEAD"])
                        == summary.branch.as_str()
            })
            .expect("the Workspace's worktree")
    }
}

/// Ends a daemon the test started, should the test fail before it stops
/// it: the daemon has a session of its own and would outlive the test.
pub(crate) struct Running(pub(crate) Option<Pid>);

impl Drop for Running {
    /// Asks the daemon, if one is still noted, to stop.
    fn drop(&mut self) {
        if let Some(pid) = self.0 {
            let _gone = kill_process(pid, Signal::TERM);
        }
    }
}

/// Non-sensitive app facts for a diagnostics bundle.
pub(crate) fn facts() -> AppFacts {
    AppFacts {
        version: "ensemblr-app 0.0.0".to_owned(),
        display: Some("wayland".to_owned()),
        chrome: "linux-csd".to_owned(),
        scale_percent: 150,
        window_width: 1280,
        window_height: 800,
        reduce_motion: false,
        increase_contrast: true,
        palette: "default".to_owned(),
    }
}

/// `path` as text, for an argument.
pub(crate) fn path(path: &Path) -> &str {
    path.to_str().unwrap()
}

fn git_command(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
            command.env_remove(name);
        }
    }
    command.current_dir(dir).args(args).envs(GIT_ENV);
    command
}

/// What `git args` in `dir` writes to its standard output; it must succeed.
fn git_stdout(dir: &Path, args: &[&str]) -> Vec<u8> {
    let output = git_command(dir, args).output().unwrap();
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

/// Runs `git args` in `dir`, which must succeed.
pub(crate) fn git(dir: &Path, args: &[&str]) {
    git_stdout(dir, args);
}

/// Runs `git args` in `dir` with `date` as the committer date, which must
/// succeed.
pub(crate) fn git_dated(dir: &Path, date: &str, args: &[&str]) {
    let output = git_command(dir, args)
        .env("GIT_COMMITTER_DATE", date)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// What `git args` in `dir` prints, trimmed; it must succeed.
pub(crate) fn git_out(dir: &Path, args: &[&str]) -> String {
    String::from_utf8(git_stdout(dir, args))
        .unwrap()
        .trim()
        .to_owned()
}

/// Whether `git args` in `dir` succeeds.
pub(crate) fn git_ok(dir: &Path, args: &[&str]) -> bool {
    git_command(dir, args).output().unwrap().status.success()
}

/// Opens `root` as a Project.
pub(crate) async fn add_project(daemon: &InProcess, root: &Path) -> ProjectInfo {
    match daemon
        .request(Request::AddProject {
            path: root.to_owned(),
        })
        .await
    {
        Ok(Response::Project { project }) => project,
        other => panic!("AddProject answered {other:?}"),
    }
}

/// A request for a Workspace of `project` from `source`.
pub(crate) fn new_workspace(project: ProjectId, source: SourceRequest) -> NewWorkspace {
    NewWorkspace {
        id: None,
        project,
        source,
        base: None,
        name: None,
        prompt: None,
    }
}

/// Creates a Workspace.
pub(crate) async fn create(
    daemon: &InProcess,
    new: NewWorkspace,
) -> Result<(WorkspaceSummary, Vec<Notice>), Failure> {
    match daemon.request(Request::CreateWorkspace(new)).await? {
        Response::Workspace { summary, notices } => Ok((summary, notices)),
        other => panic!("CreateWorkspace answered {other:?}"),
    }
}

/// Archives `workspace`: the bytes it reclaimed and its notices.
pub(crate) async fn archive(
    daemon: &InProcess,
    workspace: WorkspaceId,
) -> Result<(u64, Vec<Notice>), Failure> {
    match daemon
        .request(Request::ArchiveWorkspace { workspace })
        .await?
    {
        Response::Archived {
            bytes_reclaimed,
            notices,
            ..
        } => Ok((bytes_reclaimed, notices)),
        other => panic!("ArchiveWorkspace answered {other:?}"),
    }
}

/// The one archive folder of the Project `demo`.
pub(crate) fn archive_folder(fixture: &Fixture) -> PathBuf {
    let mut folders: Vec<_> = fs::read_dir(fixture.places.archived_contexts().join("demo"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(folders.len(), 1, "{folders:?}");
    folders.remove(0)
}

/// Every Workspace, live or archived.
pub(crate) async fn list(daemon: &InProcess, archived: bool) -> Vec<WorkspaceSummary> {
    match daemon
        .request(Request::ListWorkspaces {
            project: None,
            archived,
        })
        .await
    {
        Ok(Response::Workspaces { workspaces }) => workspaces,
        other => panic!("ListWorkspaces answered {other:?}"),
    }
}

/// `workspace`'s summary as the daemon has it now.
pub(crate) async fn summary(
    daemon: &InProcess,
    workspace: WorkspaceId,
) -> Option<WorkspaceSummary> {
    let mut all = list(daemon, false).await;
    all.extend(list(daemon, true).await);
    all.into_iter().find(|summary| summary.id == workspace)
}

/// Waits until `workspace`'s setup has finished, and says how.
pub(crate) async fn setup_done(daemon: &InProcess, workspace: WorkspaceId) -> SetupState {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let setup = summary(daemon, workspace)
            .await
            .map(|summary| summary.setup);
        match setup {
            Some(SetupState::NotRun | SetupState::Running) | None if Instant::now() < deadline => {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            Some(setup) => return setup,
            None => panic!("no Workspace {workspace}"),
        }
    }
}

/// A FIFO a fake `gh` or `glab` waits on before it answers.
pub(crate) struct Gate(PathBuf);

impl Gate {
    /// A gate at `path`, whose folder is made if it isn't there.
    pub(crate) fn new(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let made = Command::new("mkfifo").arg(&path).status();
        assert!(made.unwrap().success());
        Self(path)
    }

    /// Waits until a call waits at the gate and lets every later one pass.
    /// Those already waiting go on once the file returned is dropped.
    pub(crate) async fn reached(self) -> fs::File {
        let path = self.0.clone();
        let opened =
            tokio::task::spawn_blocking(move || fs::OpenOptions::new().write(true).open(path));
        let opened = timeout(PATIENCE, opened).await;
        let held = opened.expect("a call reaches the gate").unwrap().unwrap();
        fs::remove_file(&self.0).unwrap();
        held
    }
}
