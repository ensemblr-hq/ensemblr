//! The hand-over between two or three Machines in one process (plan §4.2):
//! each a daemon's state in a temporary directory with its own clone of a
//! bare origin, the Sync server a fake that keeps blobs in memory, and a
//! round a copy of one Machine's events into the other's log, as the
//! engine's ingest does. In-crate, since the parts are the daemon's own.
//! No test touches the network, a real server or the user's places.

mod chain;
mod files;
mod places;
mod round_trip;

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::future::{Future, ready};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ensemblr_core::events::{self, WorkspaceEvent};
use ensemblr_core::paths::Places;
use ensemblr_core::sync::{BundleRecord, WorkspaceSync};
use ensemblr_core::{MachineId, ProjectId, WorkspaceId};
use ensemblr_event::{BlobHash, BlobRef, Recorded};
use ensemblr_log::{Continuity, Subjects, Table};
use ensemblr_protocol::{NewWorkspace, Request, Response, SourceRequest, SyncStatus};

use super::history::Homes;
use super::{Applied, HandoverError, PREFIX, PartReason};
use crate::config::Config;
use crate::ops;
use crate::shared::Shared;
use crate::sync::port::{Claim, SyncPort, SyncProblem};

/// Variables every `git` gets, so no user or system config signs or
/// prompts.
const GIT_ENV: [(&str, &str); 6] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_AUTHOR_NAME", "Test"),
    ("GIT_AUTHOR_EMAIL", "test@example.com"),
    ("GIT_COMMITTER_NAME", "Test"),
    ("GIT_COMMITTER_EMAIL", "test@example.com"),
];

/// What every Machine's `origin` says it is, so its Project has a remote.
const REMOTE_URL: &str = "https://github.com/octocat/demo.git";

/// `git <args>` in `dir`, with the tests' variables and none of
/// Ensemblr's: its output, trimmed; the test fails if it fails.
pub(super) fn git(dir: &Path, args: &[&str]) -> String {
    let output = git_command(dir, args).output().unwrap();
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// `git <args>` in `dir`, ready to run.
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

/// The blobs the fake server holds, shared by every Machine's port.
#[derive(Debug, Default)]
pub(super) struct Server {
    blobs: Mutex<HashMap<BlobHash, Vec<u8>>>,
    /// How many downloads every port made.
    pub(super) downloads: AtomicUsize,
}

/// One Machine's port to the fake server.
#[derive(Debug)]
pub(super) struct FakePort {
    pub(super) server: Arc<Server>,
    pub(super) machine: MachineId,
    pub(super) max_file: u64,
}

impl FakePort {
    fn put(&self, files: &[&Path]) -> Result<Vec<BlobRef>, SyncProblem> {
        let mut refs = Vec::new();
        for file in files {
            let bytes = fs::read(file).map_err(|error| SyncProblem::Io(error.to_string()))?;
            let size = bytes.len() as u64;
            if size > self.max_file {
                return Err(SyncProblem::TooLarge {
                    size,
                    limit: self.max_file,
                });
            }
            let hash = BlobHash::of(&bytes);
            self.server.blobs.lock().unwrap().insert(hash, bytes);
            refs.push(BlobRef {
                hash,
                size,
                seal: None,
            });
        }
        Ok(refs)
    }

    fn get(&self, blob: &BlobRef, to: &Path) -> Result<(), SyncProblem> {
        self.server.downloads.fetch_add(1, Ordering::Relaxed);
        let bytes = self.server.blobs.lock().unwrap().get(&blob.hash).cloned();
        let bytes = bytes.ok_or_else(|| SyncProblem::Refused("no such blob".to_owned()))?;
        ensemblr_sync::files::disk::write_whole(to, &bytes, PREFIX)
            .map_err(|error| SyncProblem::Io(error.to_string()))
    }
}

impl SyncPort for FakePort {
    fn round(&self, _within: Duration) -> impl Future<Output = Result<(), SyncProblem>> + Send {
        ready(Ok(()))
    }

    fn claim(
        &self,
        _workspace: WorkspaceId,
    ) -> impl Future<Output = Result<Claim, SyncProblem>> + Send {
        ready(Err(SyncProblem::Offline))
    }

    fn renew(
        &self,
        _workspace: WorkspaceId,
        _lease: u64,
    ) -> impl Future<Output = Result<Claim, SyncProblem>> + Send {
        ready(Err(SyncProblem::Offline))
    }

    fn release(
        &self,
        _workspace: WorkspaceId,
        _lease: u64,
    ) -> impl Future<Output = Result<(), SyncProblem>> + Send {
        ready(Ok(()))
    }

    fn upload(
        &self,
        files: &[&Path],
    ) -> impl Future<Output = Result<Vec<BlobRef>, SyncProblem>> + Send {
        ready(self.put(files))
    }

    fn download(
        &self,
        blob: &BlobRef,
        to: &Path,
    ) -> impl Future<Output = Result<(), SyncProblem>> + Send {
        ready(self.get(blob, to))
    }

    fn max_file(&self) -> u64 {
        self.max_file
    }

    fn status(&self) -> SyncStatus {
        SyncStatus::Synced { at: 0 }
    }

    fn this_machine(&self) -> Option<MachineId> {
        Some(self.machine)
    }

    fn others(&self) -> bool {
        true
    }
}

/// A Machine: a daemon's state, its clone of origin opened as a Project,
/// its port and its Harnesses' homes.
pub(super) struct Machine {
    pub(super) top: PathBuf,
    pub(super) shared: Arc<Shared>,
    pub(super) root: PathBuf,
    pub(super) port: FakePort,
    pub(super) homes: Homes,
}

/// A clone of `origin` at `path` whose `origin` names GitHub, so its
/// Project gets a remote, and still fetches from the bare repository.
pub(super) fn clone_of(origin: &Path, path: &Path) {
    let parent = path.parent().unwrap();
    fs::create_dir_all(parent).unwrap();
    git(
        parent,
        &[
            "clone",
            "--quiet",
            origin.to_str().unwrap(),
            path.to_str().unwrap(),
        ],
    );
    git(path, &["remote", "set-url", "origin", REMOTE_URL]);
    let local = format!("url.{}.insteadOf", origin.display());
    git(path, &["config", &local, REMOTE_URL]);
}

impl Machine {
    /// Opens a Machine named `name` under `top`, with a clone of `origin`
    /// of its own, and the fake `gh` that clones origin.
    pub(super) fn new(top: &Path, name: &str, origin: &Path, server: &Arc<Server>) -> Self {
        let top = top.join(name);
        let root = top.join("src/demo");
        clone_of(origin, &root);
        let gh = top.join("bin/gh");
        fs::create_dir_all(gh.parent().unwrap()).unwrap();
        // `gh repo clone <repo> <destination>`, from the bare origin.
        fs::write(
            &gh,
            format!(
                "#!/bin/sh\n[ \"$1 $2\" = \"repo clone\" ] || exit 2\nexec git clone --quiet '{}' \"$4\"\n",
                origin.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
        let config = Config {
            gh,
            git_env: GIT_ENV
                .iter()
                .map(|(name, value)| (OsString::from(name), OsString::from(value)))
                .collect(),
            harnesses: false,
            ..Config::new(Places::under(&top.join("dirs")))
        };
        let shared = Shared::open(config).unwrap();
        let machine = shared
            .state
            .store()
            .read(|sql| Ok(ensemblr_log::machine_id(sql)?))
            .unwrap();
        let home = top.join("home");
        Self {
            homes: Homes {
                codex: home.join(".codex"),
                pi: home.join(".pi/agent"),
                home,
            },
            port: FakePort {
                server: Arc::clone(server),
                machine,
                max_file: 64 * 1024 * 1024,
            },
            shared,
            root,
            top,
        }
    }

    /// Opens its clone as a Project.
    pub(super) async fn add_project(&self) -> ProjectId {
        match ops::handle(
            &self.shared,
            Request::AddProject {
                path: self.root.clone(),
            },
        )
        .await
        {
            Ok(Response::Project { project }) => project.id,
            other => panic!("{other:?}"),
        }
    }

    /// Creates a Workspace of `project` from its default branch.
    pub(super) async fn create(&self, project: ProjectId) -> WorkspaceId {
        let created = ops::handle(
            &self.shared,
            Request::CreateWorkspace(NewWorkspace {
                id: None,
                project,
                source: SourceRequest::DefaultBranch,
                base: None,
                name: Some("move me".to_owned()),
                prompt: None,
            }),
        )
        .await;
        match created {
            Ok(Response::Workspace { summary, .. }) => summary.id,
            other => panic!("{other:?}"),
        }
    }

    /// `workspace`'s worktree here.
    pub(super) fn worktree(&self, workspace: WorkspaceId) -> PathBuf {
        self.shared.state.records().workspaces[&workspace]
            .place
            .path
            .clone()
    }

    /// Writes a part of `workspace` for `reason`.
    pub(super) async fn store(
        &self,
        workspace: WorkspaceId,
        reason: PartReason,
    ) -> Result<Option<BundleRecord>, HandoverError> {
        super::store_part_with(&self.shared, &self.port, &self.homes, workspace, reason).await
    }

    /// Brings `workspace` here from its parts.
    pub(super) async fn apply(&self, workspace: WorkspaceId) -> Result<Applied, HandoverError> {
        super::apply_latest_with(&self.shared, &self.port, &self.homes, workspace).await
    }

    /// Keeps this Machine's changes to `workspace` as an Orphaned ref.
    pub(super) async fn orphan(
        &self,
        workspace: WorkspaceId,
    ) -> Result<Option<String>, HandoverError> {
        super::keep_orphan_with(&self.shared, &self.port, workspace).await
    }

    /// `workspace`'s sync, as this Machine's log folds it.
    pub(super) fn sync(&self, workspace: WorkspaceId) -> WorkspaceSync {
        super::rows::workspace(&self.shared, workspace)
            .unwrap()
            .sync
    }

    /// Records a Session of `workspace` on `harness`, whose conversation
    /// is `id`.
    pub(super) fn open_session(
        &self,
        workspace: WorkspaceId,
        harness: ensemblr_core::session::HarnessId,
        id: ensemblr_core::HarnessSessionId,
    ) -> ensemblr_core::SessionId {
        let session = ensemblr_core::SessionId::from_uuid(uuid::Uuid::now_v7());
        let event = WorkspaceEvent::SessionOpened {
            session,
            harness,
            model: None,
            thinking: None,
            harness_session: Some(id),
            branch_of: None,
            modes: ensemblr_core::modes::SessionModes::OFF,
            lineage: ensemblr_core::control::Lineage::ROOT,
        };
        crate::workspaces::record(&self.shared, workspace, &event, |_| Ok(())).unwrap();
        session
    }
}

/// A round between Machines: every event `from`'s log holds that `to`'s
/// lacks goes into `to`'s, through a connection of its own, as the
/// engine's ingest puts other Machines' events in.
pub(super) fn round(from: &Machine, to: &Machine) {
    let table = Table::new(Subjects::Tagged {
        known: &events::KINDS,
    });
    let mut recorded: Vec<Recorded<String>> = Vec::new();
    from.shared
        .state
        .store()
        .read(|sql| {
            for kind in events::KINDS {
                recorded.extend(table.kind_events(sql, kind, None, usize::MAX >> 1)?);
            }
            Ok(())
        })
        .unwrap();
    let mut connection = rusqlite::Connection::open(to.shared.config.places.database()).unwrap();
    connection.busy_timeout(Duration::from_secs(5)).unwrap();
    let transaction = connection.transaction().unwrap();
    let mut last = ensemblr_log::latest(&transaction).unwrap();
    let now = u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap();
    for event in &recorded {
        table
            .insert_foreign(&transaction, &mut last, now, event, Continuity::Gaps)
            .unwrap();
    }
    transaction.commit().unwrap();
}

/// Two Machines with one origin; the first has a Workspace, which the
/// second's Project maps to its own clone.
pub(super) async fn two(top: &Path) -> (Machine, Machine, WorkspaceId) {
    let server = Arc::new(Server::default());
    let origin = origin(top);
    let (one, two) = (
        Machine::new(top, "one", &origin, &server),
        Machine::new(top, "two", &origin, &server),
    );
    let project = one.add_project().await;
    let workspace = one.create(project).await;
    round(&one, &two);
    let mapped = super::map_project(&two.shared, project, two.root.clone()).await;
    assert!(mapped.is_ok(), "{mapped:?}");
    (one, two, workspace)
}

/// A bare origin with `main`: a README, a source file and a `.gitignore`
/// that ignores `.env` and `node_modules/`.
pub(super) fn origin(top: &Path) -> PathBuf {
    let origin = top.join("origin.git");
    fs::create_dir_all(&origin).unwrap();
    git(
        &origin,
        &["init", "--quiet", "--bare", "--initial-branch", "main"],
    );
    let seed = top.join("seed");
    git(
        top,
        &[
            "clone",
            "--quiet",
            origin.to_str().unwrap(),
            seed.to_str().unwrap(),
        ],
    );
    git(&seed, &["checkout", "--quiet", "-b", "main"]);
    fs::write(seed.join(".gitignore"), ".env\nnode_modules/\n").unwrap();
    fs::write(seed.join("README.md"), "demo\n").unwrap();
    fs::create_dir_all(seed.join("src")).unwrap();
    fs::write(seed.join("src/lib.rs"), "pub fn one() {}\n").unwrap();
    fs::write(seed.join("old.txt"), "to be renamed\n").unwrap();
    fs::write(seed.join("gone.txt"), "to be deleted\n").unwrap();
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "--quiet", "--message", "first"]);
    git(&seed, &["push", "--quiet", "origin", "main"]);
    origin
}

/// Every file under `dir` but `.git` and `.context`, with its bytes, or
/// its link's target, and whether it is executable.
pub(super) fn files(dir: &Path) -> Vec<(String, Vec<u8>, bool)> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_owned()];
    while let Some(at) = pending.pop() {
        for entry in fs::read_dir(&at).unwrap().flatten() {
            let path = entry.path();
            let name = path
                .strip_prefix(dir)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if name == ".git" || name == ".context" {
                continue;
            }
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_symlink() {
                found.push((
                    name,
                    fs::read_link(&path)
                        .unwrap()
                        .into_os_string()
                        .into_encoded_bytes(),
                    false,
                ));
            } else {
                let mode = fs::metadata(&path).unwrap().permissions().mode();
                found.push((name, fs::read(&path).unwrap(), mode & 0o100 != 0));
            }
        }
    }
    found.sort();
    found
}
