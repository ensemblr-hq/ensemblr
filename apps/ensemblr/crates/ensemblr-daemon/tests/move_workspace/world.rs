//! Two daemons for the Move tests: each its own places, fake Harness and
//! temporary Harness homes, one journal between them, the second reached
//! through a route a test can cut, as an SSH stream drops.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use ensemblr_client::{
    Client, Dial, DialError, Dialing, NewWorkspace, Reader, SessionSummary, SourceRequest, Writer,
};
use ensemblr_core::{EnvironmentId, ProjectId, SessionId, WorkspaceId};
use ensemblr_daemon::{Config, Daemon, Homes};
use ensemblr_fake_harness::{FakeConfig, FakeJournal, Script};
use ensemblr_protocol::{SetupState, WorkState, WorkspaceSummary};
use tokio::net::UnixStream;
use tokio::task::AbortHandle;

use crate::support::sessions::{Follow, fake};
use crate::support::{Fixture, git, git_out};

/// The address both Projects say they came from, as two clones of one
/// GitHub repository do.
const SHARED_ORIGIN: &str = "git@github.com:Octocat/Demo.git";

/// What the fake's turn does in the Workspace: commits one file (never
/// pushed), edits a tracked one, makes an untracked one and a note in
/// `.context/`.
const WORK: &str = "printf 'one\\n' > committed.txt && git add committed.txt && \
git -c user.name=Test -c user.email=test@example.com commit -q -m 'An unpushed commit' && \
printf 'edited\\n' > Cargo.lock && printf 'untracked\\n' > notes.txt && \
mkdir -p .context && printf 'a note\\n' > .context/notes.md";

/// A route to a daemon's socket that a test can cut: bytes go through an
/// in-memory pipe, the open connections end, and while it is down every
/// dial fails.
pub(crate) struct Link {
    socket: PathBuf,
    down: AtomicBool,
    taps: Mutex<Vec<AbortHandle>>,
}

impl Link {
    fn new(socket: &Path) -> Self {
        Self {
            socket: socket.to_owned(),
            down: AtomicBool::new(false),
            taps: Mutex::default(),
        }
    }

    /// Ends every open connection and refuses new ones.
    pub(crate) fn cut(&self) {
        self.down.store(true, Ordering::SeqCst);
        for tap in self
            .taps
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain(..)
        {
            tap.abort();
        }
    }

    /// Lets the client dial again.
    pub(crate) fn heal(&self) {
        self.down.store(false, Ordering::SeqCst);
    }
}

impl Dial for Link {
    fn dial(&self) -> Dialing<'_> {
        Box::pin(async move {
            let refused = |source| DialError::Socket {
                socket: self.socket.clone(),
                source,
            };
            if self.down.load(Ordering::SeqCst) {
                return Err(refused(io::ErrorKind::ConnectionRefused.into()));
            }
            let stream = UnixStream::connect(&self.socket).await.map_err(refused)?;
            let (mut socket_in, mut socket_out) = stream.into_split();
            let (near, far) = tokio::io::duplex(64 * 1024);
            let (mut far_in, mut far_out) = tokio::io::split(far);
            let up = tokio::spawn(async move {
                let _copied = tokio::io::copy(&mut far_in, &mut socket_out).await;
            });
            let down = tokio::spawn(async move {
                let _copied = tokio::io::copy(&mut socket_in, &mut far_out).await;
            });
            self.taps
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .extend([up.abort_handle(), down.abort_handle()]);
            let (reader, writer) = tokio::io::split(near);
            Ok((Box::new(reader) as Reader, Box::new(writer) as Writer))
        })
    }

    fn describe(&self) -> String {
        format!("test route to {}", self.socket.display())
    }
}

/// One Environment: a daemon on the fake, its places, a client through a
/// cuttable route, and its clone of the Project.
pub(crate) struct Env {
    pub(crate) fixture: Fixture,
    pub(crate) daemon: Daemon,
    pub(crate) link: Arc<Link>,
    pub(crate) client: Client,
    pub(crate) project: ProjectId,
    pub(crate) environment: EnvironmentId,
}

impl Env {
    async fn start(fixture: Fixture, fake: &FakeConfig) -> Self {
        let homes = fixture.temp.path().join("homes");
        let config = Config {
            fake: Some(fake.clone()),
            harness_homes: Homes {
                home: homes.join("home"),
                codex: homes.join("codex"),
                pi: homes.join("pi"),
            },
            ..fixture.config()
        };
        let daemon = Daemon::start(config).await.unwrap();
        let link = Arc::new(Link::new(daemon.socket()));
        let client = Client::dial(link.clone(), "move test").await.unwrap();
        let environment = client.status().await.unwrap().environment;
        let project = client.add_project(&fixture.root).await.unwrap().id;
        Self {
            fixture,
            daemon,
            link,
            client,
            project,
            environment,
        }
    }

    /// A new Workspace of the Project, once nothing runs in it.
    pub(crate) async fn create(&self) -> WorkspaceSummary {
        let made = self
            .client
            .create_workspace(NewWorkspace {
                id: None,
                project: self.project,
                source: SourceRequest::DefaultBranch,
                base: None,
                name: None,
                prompt: None,
            })
            .await
            .unwrap()
            .summary;
        self.ready(made.id).await
    }

    /// `workspace`'s summary once nothing runs in it: ready, its setup over.
    pub(crate) async fn ready(&self, workspace: WorkspaceId) -> WorkspaceSummary {
        let mut waited = 0;
        loop {
            let found = self.find(workspace, false).await;
            if let Some(summary) = found.filter(|summary| {
                summary.state == WorkState::Ready
                    && !matches!(summary.setup, SetupState::NotRun | SetupState::Running)
            }) {
                return summary;
            }
            waited += 1;
            assert!(waited < 1500, "waited too long for {workspace} to be ready");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// `workspace` as this Environment lists it, live or archived.
    pub(crate) async fn find(
        &self,
        workspace: WorkspaceId,
        archived: bool,
    ) -> Option<WorkspaceSummary> {
        self.client
            .list_workspaces(None, archived)
            .await
            .unwrap()
            .into_iter()
            .find(|summary| summary.id == workspace)
    }

    /// Every Workspace this Environment lists, live or archived.
    pub(crate) async fn all(&self) -> Vec<WorkspaceId> {
        let mut all = self.client.list_workspaces(None, false).await.unwrap();
        all.extend(self.client.list_workspaces(None, true).await.unwrap());
        all.into_iter().map(|summary| summary.id).collect()
    }

    /// Plays `script` in a new Session of `workspace` until it is idle.
    pub(crate) async fn play(
        &self,
        workspace: WorkspaceId,
        script: &str,
    ) -> (SessionSummary, Follow) {
        let started = self
            .client
            .start_session(workspace, format!("fake/{script}"), "go")
            .await
            .unwrap();
        let mut follow = self.follow(started.id).await;
        follow.until_idle().await;
        (started, follow)
    }

    /// Follows `session`.
    pub(crate) async fn follow(&self, session: SessionId) -> Follow {
        let subscription = self.client.subscribe_session(session).await.unwrap();
        let view = subscription.view().clone();
        Follow { subscription, view }
    }

    /// Stops the daemon.
    pub(crate) async fn shutdown(self) {
        drop(self.client);
        self.daemon.shutdown().await;
    }
}

/// The source and the target, with one journal between their fakes.
pub(crate) struct Pair {
    pub(crate) source: Env,
    pub(crate) target: Env,
    pub(crate) journal: FakeJournal,
}

impl Pair {
    /// A source with `run_scripts` (TOML) in its settings, and a target
    /// whose Project is a clone of the source's origin: the same history,
    /// as two clones of one repository have.
    pub(crate) async fn new(run_scripts: &str) -> Self {
        let journal = FakeJournal::default();
        let fake = fake_config(&journal);

        let one = Fixture::new();
        one.write_settings("");
        let settings = one.seed.join(".ensemblr/settings.toml");
        let text = fs::read_to_string(&settings).unwrap();
        fs::write(&settings, format!("{text}\n{run_scripts}")).unwrap();
        one.push_main("run scripts");
        git(&one.root, &["pull", "--quiet", "origin", "main"]);
        let origin = one.origin.clone();
        let two = Fixture::new();
        fs::remove_dir_all(&two.root).unwrap();
        git(
            two.temp.path(),
            &[
                "clone",
                "--quiet",
                crate::support::path(&origin),
                crate::support::path(&two.root),
            ],
        );
        git(&two.root, &["checkout", "--quiet", "-b", "work"]);
        git(&two.root, &["remote", "set-url", "origin", SHARED_ORIGIN]);

        let source = Env::start(one, &fake).await;
        let target = Env::start(two, &fake).await;
        Self {
            source,
            target,
            journal,
        }
    }

    /// Points the source's Project at the address the target's has. Done
    /// after its Workspaces exist, since nothing here may reach GitHub.
    pub(crate) fn share_origin(&self) {
        git(
            &self.source.fixture.root,
            &["remote", "set-url", "origin", SHARED_ORIGIN],
        );
    }

    /// Lets the target's git fetch from the shared address without reaching
    /// GitHub: its clone's `ssh` is a stand-in that serves the source's
    /// origin, whatever host it is asked for.
    pub(crate) fn serve_origin_to_target(&self) {
        use std::os::unix::fs::PermissionsExt as _;

        let stand_in = self.target.fixture.temp.path().join("serve-origin");
        let origin = crate::support::path(&self.source.fixture.origin);
        fs::write(
            &stand_in,
            format!("#!/bin/sh\nexec git upload-pack '{origin}'\n"),
        )
        .unwrap();
        fs::set_permissions(&stand_in, fs::Permissions::from_mode(0o755)).unwrap();
        let root = &self.target.fixture.root;
        git(root, &["config", "ssh.variant", "simple"]);
        git(
            root,
            &["config", "core.sshCommand", crate::support::path(&stand_in)],
        );
    }

    /// A Workspace on the source whose Session ran the fake's turn, and
    /// that Session. With `big`, `.context/` holds a file of 20 MiB, so the
    /// package takes three chunks.
    pub(crate) async fn worked(&self, big: bool) -> (WorkspaceSummary, SessionSummary, Follow) {
        let made = self.source.create().await;
        let (session, follow) = self.source.play(made.id, "move-work").await;
        let summary = self.source.ready(made.id).await;
        if big {
            let context = self.source.fixture.worktree(&summary).join(".context");
            fs::create_dir_all(&context).unwrap();
            fs::write(context.join("big.bin"), pattern(20 * 1024 * 1024)).unwrap();
        }
        (summary, session, follow)
    }
}

/// The fake: the bench's scripts and the Move's turn, running its Bash
/// calls, with `journal`.
fn fake_config(journal: &FakeJournal) -> FakeConfig {
    let base = fake(50.0);
    let mut scripts = (*base.scripts).clone();
    let step = serde_json::json!({
        "step": "tool", "name": "Bash", "input": { "command": WORK }, "result": "ok"
    });
    scripts.insert(
        "move-work".to_owned(),
        Script::parse(Path::new("move-work.jsonl"), &step.to_string()).unwrap(),
    );
    let said = serde_json::json!({ "step": "text", "literal": "Nothing to change yet." });
    scripts.insert(
        "move-talk".to_owned(),
        Script::parse(Path::new("move-talk.jsonl"), &said.to_string()).unwrap(),
    );
    FakeConfig {
        scripts: Arc::new(scripts),
        exec_bash: true,
        journal: Some(journal.clone()),
        ..base
    }
}

/// `len` bytes that don't repeat within a chunk.
fn pattern(len: usize) -> Vec<u8> {
    (0..len)
        .map(|at| u8::try_from((at * 7919 + at / 251) % 251).unwrap())
        .collect()
}

/// What a Workspace is on one Environment: its files, branch, head, status
/// and Ensemblr's refs.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Snapshot {
    /// Every file git knows or would add (the ignored left out), and every
    /// file of `.context/`, with its bytes.
    pub(crate) files: BTreeMap<String, Vec<u8>>,
    pub(crate) branch: String,
    pub(crate) head: String,
    pub(crate) status: String,
    /// The checkpoints' refs, name and tip. (`refs/ensemblr/wip/…`, which
    /// the source's Prepare leaves on its own clone, isn't a checkpoint.)
    pub(crate) refs: String,
}

impl Snapshot {
    pub(crate) fn of(worktree: &Path) -> Self {
        let mut files = BTreeMap::new();
        let listed = git_out(
            worktree,
            &["ls-files", "--cached", "--others", "--exclude-standard"],
        );
        for name in listed.lines() {
            files.insert(name.to_owned(), fs::read(worktree.join(name)).unwrap());
        }
        walk(&worktree.join(".context"), ".context", &mut files);
        Self {
            files,
            branch: git_out(worktree, &["rev-parse", "--abbrev-ref", "HEAD"]),
            head: git_out(worktree, &["rev-parse", "HEAD"]),
            status: git_out(worktree, &["status", "--porcelain"]),
            refs: git_out(
                worktree,
                &[
                    "for-each-ref",
                    "--format=%(refname) %(objectname)",
                    "refs/ensemblr/checkpoints/",
                ],
            ),
        }
    }
}

fn walk(dir: &Path, name: &str, files: &mut BTreeMap<String, Vec<u8>>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let entry = entry.unwrap();
        let name = format!("{name}/{}", entry.file_name().to_string_lossy());
        if entry.file_type().unwrap().is_dir() {
            walk(&entry.path(), &name, files);
        } else {
            files.insert(name, fs::read(entry.path()).unwrap());
        }
    }
}
