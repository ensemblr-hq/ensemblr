//! The target's side against a real git repository and a real bundle: the
//! package is built by hand here, so these tests don't need the source's
//! half.

use std::ffi::OsString;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use ensemblr_core::control::Lineage;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::paths::Places;
use ensemblr_core::review::anchor::{Side, anchor};
use ensemblr_core::review::comment::CommentAuthor;
use ensemblr_core::review::{CommentId, ContentHash, ReviewEvent, TodoId};
use ensemblr_core::session::HarnessId;
use ensemblr_core::{
    BoardColumn, BranchName, EnvironmentId, HarnessSessionId, Lifecycle, MoveId, NameState,
    Ownership, ProjectId, SessionId, Source, WorkspaceId, WorkspaceName,
};
use ensemblr_event::Hlc;
use ensemblr_protocol::{
    BlobChunk, MoveFailure, MoveManifest, Request, Response, ReviewRequest, ServerFrame,
    SetupState, Update, WorkspaceSummary,
};

use super::{apply, commit, discard, pending, receive, recovered, staging_dir, write};
use crate::config::{Config, Homes};
use crate::git::read::tests::git;
use crate::moves::ledger::{self, InState};
use crate::moves::pack::{Digest, Kind, Writer};
use crate::moves::state::{LocalRows, MovedEvent, MovedState};
use crate::ops;
use crate::shared::Shared;

/// A target daemon with one Project, and everything a Move brings.
struct World {
    directory: tempfile::TempDir,
    shared: Arc<Shared>,
    project: ProjectId,
    root: PathBuf,
    homes: Homes,
    workspace: WorkspaceId,
    session: SessionId,
    conversation: HarnessSessionId,
    mv: MoveId,
    /// The package and its digest.
    package: (Vec<u8>, Digest),
    bundle_head: String,
}

/// The target's repository with one commit, and a daemon with it as a
/// Project.
async fn target(top: &Path) -> (Arc<Shared>, ProjectId, PathBuf, Homes) {
    let root = top.join("repo");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("base.txt"), "base\n").unwrap();
    git(&root, &["init", "--quiet", "--initial-branch", "main"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "--quiet", "--message", "base"]);
    let homes = Homes {
        home: top.join("home"),
        codex: top.join("codex"),
        pi: top.join("pi"),
        muse: top.join("muse"),
    };
    let config = Config {
        gh: top.join("no-gh"),
        git_env: crate::GIT_ENV
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect(),
        harnesses: false,
        harness_homes: homes.clone(),
        ..Config::new(Places::under(&top.join("dirs"))).without_file_watching()
    };
    let shared = Shared::open(config).unwrap();
    let Ok(Response::Project { project }) =
        ops::handle(&shared, Request::AddProject { path: root.clone() }).await
    else {
        panic!("no Project");
    };
    (shared, project.id, root, homes)
}

/// The source's clone of `root`: a branch with a commit, a checkpoint and a
/// WIP commit on top of it, bundled the way a Move's bundle is. Answers the
/// bundle and the branch's tip.
fn bundle_of(top: &Path, root: &Path, workspace: WorkspaceId) -> (PathBuf, String) {
    let source = top.join("source");
    git(top, &["clone", "--quiet", root.to_str().unwrap(), "source"]);
    git(&source, &["checkout", "--quiet", "-b", "feature"]);
    fs::write(source.join("a.txt"), "committed\n").unwrap();
    git(&source, &["add", "."]);
    git(&source, &["commit", "--quiet", "--message", "work"]);
    let head = git(&source, &["rev-parse", "HEAD"]);
    git(&source, &["checkout", "--quiet", "-b", "wip"]);
    fs::write(source.join("wip.txt"), "uncommitted\n").unwrap();
    git(&source, &["add", "."]);
    git(&source, &["commit", "--quiet", "--message", "wip"]);
    let wip = format!("refs/ensemblr/wip/{workspace}");
    let checkpoint = format!("refs/ensemblr/checkpoints/{workspace}/1");
    git(&source, &["update-ref", &wip, "wip"]);
    git(&source, &["update-ref", &checkpoint, &head]);
    git(&source, &["checkout", "--quiet", "feature"]);
    let main = git(&source, &["rev-parse", "main"]);
    let bundle = top.join("out.bundle");
    let exclude = format!("^{main}");
    git(
        &source,
        &[
            "bundle",
            "create",
            "--quiet",
            bundle.to_str().unwrap(),
            &wip,
            &checkpoint,
            "refs/heads/feature",
            &exclude,
        ],
    );
    (bundle, head)
}

/// The Workspace's events as the source's log would send them.
fn moved_todo() -> TodoId {
    TodoId::from_uuid(uuid::Uuid::from_u128(9))
}

fn moved_state(ids: (WorkspaceId, SessionId, HarnessSessionId), transcript: bool) -> MovedState {
    let (_, session, conversation) = ids;
    let branch = BranchName::new("feature").unwrap();
    let mut payloads = vec![
        ensemblr_event::to_json(&WorkspaceEvent::Created {
            pickup: None,
            project: ProjectId::from_uuid(uuid::Uuid::now_v7()),
            name: WorkspaceName::new("Moving").unwrap(),
            naming: NameState::default(),
            branch: branch.clone(),
            ownership: Ownership::Cut,
            base: None,
            source: Source::Branch {
                name: branch,
                duplicate: false,
            },
            column: BoardColumn::default(),
            issues: Vec::new(),
        })
        .unwrap(),
    ];
    if transcript {
        payloads.push(
            ensemblr_event::to_json(&WorkspaceEvent::SessionOpened {
                session,
                harness: HarnessId::ClaudeCode,
                model: None,
                thinking: None,
                harness_session: Some(conversation),
                branch_of: None,
                modes: SessionModes::default(),
                lineage: Lineage::default(),
                worktree: None,
            })
            .unwrap(),
        );
    }
    payloads.push(
        ensemblr_event::to_json(&WorkspaceEvent::Review(ReviewEvent::TodoAdded {
            todo: moved_todo(),
            text: "changelog".to_owned(),
        }))
        .unwrap(),
    );
    payloads.push(
        ensemblr_event::to_json(&WorkspaceEvent::Review(ReviewEvent::CommentAdded {
            comment: CommentId::from_uuid(uuid::Uuid::from_u128(7)),
            path: "a.txt".parse().unwrap(),
            anchor: anchor(Side::New, None, ContentHash::from_bytes([0; 20]), &[]),
            body: "why".to_owned(),
            author: CommentAuthor::User,
            at: 1,
        }))
        .unwrap(),
    );
    let machine = uuid::Uuid::now_v7().to_string();
    MovedState {
        events: payloads
            .into_iter()
            .zip(1_u64..)
            .map(|(payload, sequence)| MovedEvent {
                machine: machine.clone(),
                sequence,
                at: Hlc::new(1_000 + sequence, 0).to_packed(),
                payload,
            })
            .collect(),
        rows: LocalRows::default(),
        // Apply refuses a package naming a Session its events never open.
        sessions: if transcript { vec![session] } else { vec![] },
        bundle: None,
    }
}

/// The package of `bundle`, `.context/` and `state`, with a Claude Code
/// transcript when `transcript`.
fn package_of(
    bundle: &Path,
    state: &MovedState,
    ids: (SessionId, HarnessSessionId),
    transcript: bool,
) -> (Vec<u8>, Digest) {
    let mut writer = Writer::new(Vec::new()).unwrap();
    writer
        .add(
            Kind::Bundle,
            "bundle",
            0o600,
            fs::metadata(bundle).unwrap().len(),
            &mut File::open(bundle).unwrap(),
        )
        .unwrap();
    writer
        .add_bytes(Kind::Context, "notes.md", 0o644, b"from the source\n")
        .unwrap();
    if transcript {
        let (_, conversation) = ids;
        let top = bundle.parent().unwrap();
        let homes = Homes {
            home: top.join("source-home"),
            codex: top.join("source-codex"),
            pi: top.join("source-pi"),
            muse: top.join("source-muse"),
        };
        let worktree = top.join("source");
        let entry = ensemblr_sandbox::claude_projects_entry(&homes.home, &worktree);
        fs::create_dir_all(&entry).unwrap();
        fs::write(
            entry.join(format!("{}.jsonl", conversation.uuid())),
            b"{\"type\":\"user\"}\n",
        )
        .unwrap();
        let found = crate::workspace_bundle::transcripts_of(
            &homes,
            &vec![(HarnessId::ClaudeCode, conversation.to_base())],
            &worktree,
        )
        .unwrap();
        for file in found {
            writer
                .add(
                    Kind::Transcript,
                    &file.name,
                    file.mode,
                    file.len,
                    &mut File::open(file.path).unwrap(),
                )
                .unwrap();
        }
    }
    writer
        .add_bytes(
            Kind::State,
            "state.json",
            0o600,
            &serde_json::to_vec(state).unwrap(),
        )
        .unwrap();
    writer.finish().unwrap()
}

async fn world(transcript: bool) -> World {
    let directory = tempfile::tempdir().unwrap();
    let top = fs::canonicalize(directory.path()).unwrap();
    let (shared, project, root, homes) = target(&top).await;
    let workspace = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
    let session = SessionId::from_uuid(uuid::Uuid::now_v7());
    let conversation = HarnessSessionId::from_uuid(uuid::Uuid::now_v7());
    let (bundle, bundle_head) = bundle_of(&top, &root, workspace);
    let state = moved_state((workspace, session, conversation), transcript);
    let package = package_of(&bundle, &state, (session, conversation), transcript);
    World {
        directory,
        shared,
        project,
        root,
        homes,
        workspace,
        session,
        conversation,
        mv: MoveId::from_uuid(uuid::Uuid::now_v7()),
        package,
        bundle_head,
    }
}

impl World {
    fn manifest(&self) -> MoveManifest {
        MoveManifest {
            mv: self.mv,
            workspace: self.workspace,
            from: EnvironmentId::from_uuid(uuid::Uuid::now_v7()),
            from_machine: "source".to_owned(),
            name: WorkspaceName::new("Moving").unwrap(),
            branch: BranchName::new("feature").unwrap(),
            origin: "example.com/a/b".to_owned(),
            origin_url: "https://example.com/a/b.git".to_owned(),
            harnesses: vec![HarnessId::ClaudeCode],
            sessions: 1,
            size: self.package.1.size,
            hash: self.package.1.hash.clone(),
            skipped: Vec::new(),
        }
    }

    /// Receives the package whole, in chunks of `piece` bytes.
    async fn send(&self, piece: usize) {
        self.send_as(self.manifest(), piece).await;
    }

    /// Receives the package whole under `manifest`, in chunks of `piece`
    /// bytes.
    async fn send_as(&self, manifest: MoveManifest, piece: usize) {
        receive(&self.shared, manifest, self.project).await.unwrap();
        let mut offset = 0_u64;
        for part in self.package.0.chunks(piece) {
            let chunk = BlobChunk::new(offset, part);
            offset = write(&self.shared, self.mv, chunk.offset, &chunk.bytes)
                .await
                .unwrap();
        }
        assert_eq!(offset, self.package.1.size);
    }

    /// Rebuilds the package from the same bundle and ids, with `state` and no
    /// transcript.
    fn repackage(&mut self, state: &MovedState) {
        let top = fs::canonicalize(self.directory.path()).unwrap();
        self.package = package_of(
            &top.join("out.bundle"),
            state,
            (self.session, self.conversation),
            false,
        );
    }

    /// The folder `Apply` will choose for the Workspace, and the folder Claude
    /// Code's transcripts for it go in, made.
    fn chosen_entry(&self) -> (PathBuf, PathBuf) {
        let name = WorkspaceName::new("Moving").unwrap();
        let chosen =
            crate::workspaces::allocate(&self.shared, self.project, self.workspace, &name).unwrap();
        let entry = ensemblr_sandbox::claude_projects_entry(&self.homes.home, &chosen.path);
        fs::create_dir_all(&entry).unwrap();
        (chosen.path, entry)
    }

    /// The Ensemblr refs the clone holds, one a line.
    fn refs(&self) -> String {
        git(
            &self.root,
            &["for-each-ref", "refs/ensemblr/", "--format=%(refname)"],
        )
    }

    fn state_of(&self) -> InState {
        ledger::in_get(&self.shared, self.mv)
            .unwrap()
            .unwrap()
            .state
    }
}

#[tokio::test]
async fn an_arrival_applies_without_going_live_and_commits_once_idempotently() {
    let world = world(true).await;
    world.send(4096).await;

    let worktree = apply(&world.shared, world.mv).await.unwrap();

    assert_eq!(world.state_of(), InState::Applied);
    assert!(
        !world
            .shared
            .state
            .records()
            .workspaces
            .contains_key(&world.workspace),
        "an applied arrival isn't a Workspace yet"
    );
    assert_eq!(git(&worktree, &["branch", "--show-current"]), "feature");
    assert_eq!(git(&worktree, &["rev-parse", "HEAD"]), world.bundle_head);
    assert_eq!(
        fs::read_to_string(worktree.join("a.txt")).unwrap(),
        "committed\n"
    );
    assert_eq!(git(&worktree, &["status", "--porcelain"]), "?? wip.txt");
    assert_eq!(
        fs::read_to_string(worktree.join(".context/notes.md")).unwrap(),
        "from the source\n"
    );
    assert!(worktree.join(".context/.gitignore").exists());
    assert!(
        world
            .refs()
            .contains(&format!("refs/ensemblr/checkpoints/{}/1", world.workspace))
    );
    let transcript = ensemblr_sandbox::claude_projects_entry(&world.homes.home, &worktree)
        .join(format!("{}.jsonl", world.conversation.uuid()));
    assert_eq!(
        fs::read_to_string(&transcript).unwrap(),
        "{\"type\":\"user\"}\n"
    );
    let waiting = pending(&world.shared);
    assert_eq!((waiting.len(), waiting[0].applied), (1, true));
    assert_eq!(apply(&world.shared, world.mv).await.unwrap(), worktree);

    let summary = commit(&world.shared, world.mv).await.unwrap();

    assert_eq!(summary.id, world.workspace);
    assert_eq!(
        summary.project, world.project,
        "the fold takes the target's Project"
    );
    assert_eq!(summary.lifecycle, Lifecycle::Live);
    assert_eq!(world.state_of(), InState::Committed);
    assert_eq!(pending(&world.shared), []);
    assert!(!staging_dir(&world.shared, world.mv).exists());
    let again = commit(&world.shared, world.mv).await.unwrap();
    assert_eq!(again.id, summary.id);
    let session_known = world.shared.state.records().workspaces[&world.workspace]
        .workspace
        .sessions
        .contains_key(&world.session);
    assert!(session_known);
    assert_eq!(
        discard(&world.shared, world.mv).await,
        Err(MoveFailure::Committed)
    );
    assert!(worktree.exists());
}

#[tokio::test]
async fn a_committed_arrival_shows_its_review_without_a_restart() {
    let world = world(true).await;
    world.send(4096).await;
    apply(&world.shared, world.mv).await.unwrap();

    commit(&world.shared, world.mv).await.unwrap();

    let records = &world.shared.review.records;
    assert_eq!(
        records.read(world.workspace, |state| state.comments.len()),
        1
    );
    let handled = crate::review::handle(
        &world.shared,
        ReviewRequest::SetTodoDone {
            workspace: world.workspace,
            todo: moved_todo(),
            done: true,
        },
    )
    .await;
    assert!(handled.is_ok(), "{handled:?}");
}

#[tokio::test]
async fn receive_refuses_a_live_workspace_and_write_keeps_order() {
    let world = world(false).await;
    let mut other = world.manifest();
    other.mv = MoveId::from_uuid(uuid::Uuid::now_v7());
    assert_eq!(
        write(&world.shared, world.mv, 0, "").await,
        Err(MoveFailure::Unknown)
    );

    receive(&world.shared, world.manifest(), world.project)
        .await
        .unwrap();
    let first = BlobChunk::new(0, &world.package.0[..10]);
    assert_eq!(
        write(&world.shared, world.mv, 0, &first.bytes).await,
        Ok(10)
    );
    assert_eq!(
        write(&world.shared, world.mv, 0, &first.bytes).await,
        Err(MoveFailure::OutOfOrder { expected: 10 })
    );
    assert!(matches!(
        write(&world.shared, world.mv, 10, "***").await,
        Err(MoveFailure::Failed { .. })
    ));
    // A receive asked again resumes; another Move of the same Workspace waits.
    assert!(
        receive(&world.shared, world.manifest(), world.project)
            .await
            .is_ok()
    );
    assert!(matches!(
        receive(&world.shared, other, world.project).await,
        Err(MoveFailure::Failed { .. })
    ));
    assert!(
        matches!(
            apply(&world.shared, world.mv).await,
            Err(MoveFailure::OutOfOrder { expected: 10 })
        ),
        "a package that isn't all here isn't applied"
    );
    assert_eq!(world.state_of(), InState::Receiving, "the upload can go on");
    let rest = BlobChunk::new(10, &world.package.0[10..]);
    assert_eq!(
        write(&world.shared, world.mv, rest.offset, &rest.bytes).await,
        Ok(world.package.1.size)
    );
    assert!(apply(&world.shared, world.mv).await.is_ok());
}

#[tokio::test]
async fn a_corrupted_package_fails_its_hash_and_discard_leaves_nothing() {
    let mut world = world(false).await;
    let last = world.package.0.len() / 2;
    world.package.0[last] ^= 0xff;
    world.send(8192).await;

    assert_eq!(
        apply(&world.shared, world.mv).await,
        Err(MoveFailure::HashMismatch)
    );

    assert_eq!(world.state_of(), InState::Receiving);
    assert_eq!(discard(&world.shared, world.mv).await, Ok(()));
    assert_eq!(world.state_of(), InState::Discarded);
    assert!(!staging_dir(&world.shared, world.mv).exists());
    assert_eq!(
        discard(&world.shared, world.mv).await,
        Ok(()),
        "asked twice"
    );
}

#[tokio::test]
async fn a_diverged_branch_is_refused_before_anything_is_written() {
    let world = world(false).await;
    // The target's clone has its own commit on the branch the bundle carries.
    git(&world.root, &["checkout", "--quiet", "-b", "feature"]);
    fs::write(world.root.join("mine.txt"), "mine\n").unwrap();
    git(&world.root, &["add", "."]);
    git(&world.root, &["commit", "--quiet", "--message", "mine"]);
    git(&world.root, &["checkout", "--quiet", "main"]);
    let tip = git(&world.root, &["rev-parse", "feature"]);
    world.send(8192).await;

    let refused = apply(&world.shared, world.mv).await;

    assert_eq!(
        refused,
        Err(MoveFailure::BranchDiverged {
            branch: BranchName::new("feature").unwrap()
        })
    );
    assert_eq!(
        git(&world.root, &["rev-parse", "feature"]),
        tip,
        "the branch didn't move"
    );
    assert_eq!(world.refs(), "", "no ref was made");
    let worktrees = git(&world.root, &["worktree", "list", "--porcelain"]);
    assert_eq!(
        worktrees.matches("worktree ").count(),
        1,
        "no worktree was made"
    );

    assert_eq!(discard(&world.shared, world.mv).await, Ok(()));
    assert_eq!(git(&world.root, &["rev-parse", "feature"]), tip);
}

#[tokio::test]
async fn a_package_whose_manifest_names_another_branch_than_its_bundle_is_refused() {
    let world = world(false).await;
    git(&world.root, &["checkout", "--quiet", "-b", "feature"]);
    fs::write(world.root.join("mine.txt"), "mine\n").unwrap();
    git(&world.root, &["add", "."]);
    git(&world.root, &["commit", "--quiet", "--message", "mine"]);
    git(&world.root, &["checkout", "--quiet", "main"]);
    let tip = git(&world.root, &["rev-parse", "feature"]);
    let mut manifest = world.manifest();
    manifest.branch = BranchName::new("fresh").unwrap();
    world.send_as(manifest, 8192).await;

    assert!(matches!(
        apply(&world.shared, world.mv).await,
        Err(MoveFailure::Failed { .. })
    ));
    assert_eq!(
        git(&world.root, &["rev-parse", "feature"]),
        tip,
        "the branch didn't move"
    );
}

#[tokio::test]
async fn a_package_whose_bundle_record_names_another_branch_is_refused() {
    let mut world = world(false).await;
    let head: ensemblr_core::bundle::GitOid = world.bundle_head.parse().unwrap();
    let mut state = moved_state((world.workspace, world.session, world.conversation), false);
    state.bundle = Some(ensemblr_core::bundle::BundleRecord {
        part: 0,
        head: head.clone(),
        branch: BranchName::new("other").unwrap(),
        base: None,
        wip: head,
        prerequisites: Vec::new(),
        refs: Vec::new(),
        chunks: [],
        size: 0,
    });
    world.repackage(&state);
    git(&world.root, &["branch", "other", "main"]);
    let before = git(&world.root, &["rev-parse", "other"]);
    world.send(8192).await;

    assert!(matches!(
        apply(&world.shared, world.mv).await,
        Err(MoveFailure::Failed { .. })
    ));
    assert_eq!(
        git(&world.root, &["rev-parse", "other"]),
        before,
        "the record's branch didn't move"
    );
}

#[tokio::test]
async fn a_project_with_a_move_on_its_way_in_is_not_removed() {
    let world = world(false).await;
    world.send(8192).await;
    apply(&world.shared, world.mv).await.unwrap();

    assert!(matches!(
        crate::projects::remove(&world.shared, world.project).await,
        Err(ensemblr_protocol::Failure::ProjectHasWorkspaces { count: 1 })
    ));
}

#[tokio::test]
async fn a_package_whose_record_names_a_ref_outside_its_workspace_never_deletes_it() {
    let mut world = world(false).await;
    let head: ensemblr_core::bundle::GitOid = world.bundle_head.parse().unwrap();
    let mut state = moved_state((world.workspace, world.session, world.conversation), false);
    state.bundle = Some(ensemblr_core::bundle::BundleRecord {
        part: 0,
        head: head.clone(),
        branch: BranchName::new("feature").unwrap(),
        base: None,
        wip: head.clone(),
        prerequisites: Vec::new(),
        refs: vec![ensemblr_core::bundle::BundledRef {
            name: "refs/heads/main".to_owned(),
            tip: head,
        }],
        chunks: [],
        size: 0,
    });
    world.repackage(&state);
    let before = git(&world.root, &["rev-parse", "main"]);
    world.send(8192).await;

    assert!(matches!(
        apply(&world.shared, world.mv).await,
        Err(MoveFailure::Failed { .. })
    ));
    discard(&world.shared, world.mv).await.unwrap();
    assert_eq!(
        git(&world.root, &["rev-parse", "main"]),
        before,
        "a ref the clone had stays"
    );
}

#[tokio::test]
async fn a_package_naming_a_session_its_workspace_does_not_hold_is_refused() {
    let mut world = world(false).await;
    let mut state = moved_state((world.workspace, world.session, world.conversation), false);
    state
        .sessions
        .push(SessionId::from_uuid(uuid::Uuid::now_v7()));
    world.repackage(&state);
    world.send(8192).await;
    let applied = apply(&world.shared, world.mv).await;
    assert!(matches!(applied, Err(MoveFailure::Failed { .. })));
}

#[tokio::test]
async fn a_branch_the_clone_holds_behind_the_bundles_head_is_taken_forward() {
    let world = world(false).await;
    git(&world.root, &["branch", "feature", "main"]);
    let before = git(&world.root, &["rev-parse", "feature"]);
    world.send(8192).await;

    let worktree = apply(&world.shared, world.mv).await.unwrap();

    assert_eq!(git(&worktree, &["rev-parse", "HEAD"]), world.bundle_head);
    assert_eq!(
        git(&world.root, &["rev-parse", "feature"]),
        world.bundle_head
    );
    discard(&world.shared, world.mv).await.unwrap();
    assert_eq!(git(&world.root, &["rev-parse", "feature"]), before);
}

#[tokio::test]
async fn a_package_without_a_record_fetches_the_base_branch_its_bundle_builds_on() {
    let directory = tempfile::tempdir().unwrap();
    let top = fs::canonicalize(directory.path()).unwrap();
    let (shared, project, root, homes) = target(&top).await;
    let origin = top.join("origin.git");
    let (root_at, origin_at) = (root.to_str().unwrap(), origin.to_str().unwrap());
    git(&top, &["clone", "--quiet", "--bare", root_at, "origin.git"]);
    git(&root, &["remote", "add", "origin", origin_at]);
    let ahead = top.join("ahead");
    git(&top, &["clone", "--quiet", origin_at, "ahead"]);
    fs::write(ahead.join("newer.txt"), "newer\n").unwrap();
    git(&ahead, &["add", "."]);
    git(&ahead, &["commit", "--quiet", "--message", "newer"]);
    git(&ahead, &["push", "--quiet", "origin", "main"]);
    let newer = git(&ahead, &["rev-parse", "HEAD"]);
    let ids = (
        WorkspaceId::from_uuid(uuid::Uuid::now_v7()),
        SessionId::from_uuid(uuid::Uuid::now_v7()),
        HarnessSessionId::from_uuid(uuid::Uuid::now_v7()),
    );
    let (bundle, bundle_head) = bundle_of(&top, &origin, ids.0);
    let mut state = moved_state(ids, false);
    let mut created: serde_json::Value = serde_json::from_str(&state.events[0].payload).unwrap();
    created["base"] = "main".into();
    state.events[0].payload = created.to_string();
    let world = World {
        package: package_of(&bundle, &state, (ids.1, ids.2), false),
        directory,
        shared,
        project,
        root,
        homes,
        workspace: ids.0,
        session: ids.1,
        conversation: ids.2,
        mv: MoveId::from_uuid(uuid::Uuid::now_v7()),
        bundle_head,
    };
    let lacks = Command::new("git")
        .args(["cat-file", "-e", &format!("{newer}^{{commit}}")])
        .current_dir(&world.root)
        .envs(crate::GIT_ENV)
        .status()
        .unwrap();
    assert!(
        !lacks.success(),
        "the clone lacks what the bundle builds on"
    );
    world.send(8192).await;

    let worktree = apply(&world.shared, world.mv).await.unwrap();

    assert_eq!(git(&worktree, &["rev-parse", "HEAD"]), world.bundle_head);
    assert_eq!(git(&worktree, &["rev-parse", "HEAD~1"]), newer);
}

#[tokio::test]
async fn discard_after_apply_leaves_no_worktree_no_ref_no_branch_and_puts_a_transcript_back() {
    let world = world(true).await;
    world.send(8192).await;
    let (chosen, entry) = world.chosen_entry();
    let old = entry.join(format!("{}.jsonl", world.conversation.uuid()));
    fs::write(&old, "the old transcript\n").unwrap();

    let worktree = apply(&world.shared, world.mv).await.unwrap();
    assert_eq!(worktree, chosen);
    assert_eq!(fs::read_to_string(&old).unwrap(), "{\"type\":\"user\"}\n");

    assert_eq!(discard(&world.shared, world.mv).await, Ok(()));

    assert!(!worktree.exists());
    assert_eq!(world.refs(), "");
    assert_eq!(git(&world.root, &["branch", "--list", "feature"]), "");
    assert_eq!(
        git(&world.root, &["worktree", "list", "--porcelain"])
            .matches("worktree ")
            .count(),
        1
    );
    assert_eq!(fs::read_to_string(&old).unwrap(), "the old transcript\n");
    assert!(
        !world
            .shared
            .state
            .records()
            .workspaces
            .contains_key(&world.workspace)
    );
    assert_eq!(pending(&world.shared), []);
}

#[tokio::test]
async fn a_transcript_place_holding_a_link_is_refused_before_it_is_journaled() {
    let world = world(true).await;
    world.send(8192).await;
    let (_, entry) = world.chosen_entry();
    let elsewhere = world.directory.path().join("elsewhere.txt");
    fs::write(&elsewhere, "not a transcript\n").unwrap();
    let link = entry.join(format!("{}.jsonl", world.conversation.uuid()));
    std::os::unix::fs::symlink(&elsewhere, &link).unwrap();

    assert!(apply(&world.shared, world.mv).await.is_err());
    assert_eq!(discard(&world.shared, world.mv).await, Ok(()));
    assert!(link.symlink_metadata().unwrap().is_symlink());
    assert_eq!(pending(&world.shared), []);
}

#[tokio::test]
async fn a_discard_that_cannot_put_a_transcript_back_leaves_the_arrival_uncommittable() {
    let world = world(true).await;
    world.send(8192).await;
    let (_, entry) = world.chosen_entry();
    let old = entry.join(format!("{}.jsonl", world.conversation.uuid()));
    fs::write(&old, "the old transcript\n").unwrap();
    apply(&world.shared, world.mv).await.unwrap();
    fs::remove_file(&old).unwrap();
    fs::create_dir(&old).unwrap();

    assert!(discard(&world.shared, world.mv).await.is_err());

    assert_eq!(world.state_of(), InState::Applying);
    assert!(
        apply(&world.shared, world.mv).await.is_err(),
        "not answered as applied"
    );
    fs::remove_dir(&old).unwrap();
    assert_eq!(discard(&world.shared, world.mv).await, Ok(()));
    assert_eq!(world.state_of(), InState::Discarded);
    assert_eq!(fs::read_to_string(&old).unwrap(), "the old transcript\n");
}

#[tokio::test]
async fn recover_discards_an_applying_arrival_and_sweeps_a_stale_receiving_one() {
    let world = world(false).await;
    world.send(8192).await;
    let worktree = apply(&world.shared, world.mv).await.unwrap();
    // A crash in the middle of Apply: the row says `applying`.
    assert!(
        ledger::in_advance(
            &world.shared,
            world.mv,
            &[InState::Applied],
            InState::Applying
        )
        .unwrap()
    );

    recovered(&world.shared).await;

    assert_eq!(world.state_of(), InState::Discarded);
    assert!(!worktree.exists());
    assert_eq!(world.refs(), "");
    assert_eq!(git(&world.root, &["branch", "--list", "feature"]), "");

    // An arrival still receiving after an hour goes; a fresh one stays.
    let other = {
        let mut manifest = world.manifest();
        manifest.mv = MoveId::from_uuid(uuid::Uuid::now_v7());
        manifest.workspace = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
        manifest
    };
    receive(&world.shared, other.clone(), world.project)
        .await
        .unwrap();
    recovered(&world.shared).await;
    assert_eq!(
        ledger::in_get(&world.shared, other.mv)
            .unwrap()
            .unwrap()
            .state,
        InState::Receiving
    );
    world
        .shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "UPDATE moves_in SET at = at - 7200 WHERE mv = ?1",
                [other.mv.to_string()],
            )?;
            Ok(())
        })
        .unwrap();
    recovered(&world.shared).await;
    assert_eq!(
        ledger::in_get(&world.shared, other.mv)
            .unwrap()
            .unwrap()
            .state,
        InState::Discarded
    );
    assert!(!staging_dir(&world.shared, other.mv).exists());
}

#[tokio::test]
async fn commit_and_discard_refuse_an_arrival_behind_the_same_operation_barrier() {
    let world = world(false).await;
    world.send(8192).await;
    let worktree = apply(&world.shared, world.mv).await.unwrap();
    let barrier = world.shared.state.workspace_lock(world.workspace).unwrap();
    let (committed, discarded) = tokio::join!(
        commit(&world.shared, world.mv),
        discard(&world.shared, world.mv)
    );
    assert!(committed.is_err(), "Commit crossed the operation barrier");
    assert!(discarded.is_err(), "Discard crossed the operation barrier");
    assert_eq!(world.state_of(), InState::Applied);
    assert!(worktree.exists());
    drop(barrier);
    assert_eq!(
        commit(&world.shared, world.mv).await.unwrap().id,
        world.workspace
    );
    assert_eq!(
        discard(&world.shared, world.mv).await,
        Err(MoveFailure::Committed)
    );
    assert!(worktree.exists());
}

#[tokio::test]
async fn discard_cannot_undo_an_apply_waiting_at_the_git_barrier() {
    let world = world(false).await;
    world.send(8192).await;
    let lock = world.shared.state.project_lock(world.project);
    let barrier = lock.lock().await;
    let shared = Arc::clone(&world.shared);
    let mv = world.mv;
    let applying = tokio::spawn(async move { apply(&shared, mv).await });
    tokio::time::timeout(crate::PATIENCE, async {
        while world.state_of() != InState::Applying {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let refused = tokio::time::timeout(crate::PATIENCE, discard(&world.shared, mv))
        .await
        .expect("Discard must refuse, not wait behind Apply's git operation");
    assert!(refused.is_err());
    assert_eq!(world.state_of(), InState::Applying);
    drop(barrier);
    let worktree = applying.await.unwrap().unwrap();
    assert!(worktree.exists());
    discard(&world.shared, mv).await.unwrap();
    assert!(!worktree.exists());
}

#[test]
fn concurrent_commit_retries_and_discard_cannot_cross_a_paused_commit() {
    use std::task::Poll;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .max_blocking_threads(1)
        .build()
        .unwrap()
        .block_on(async {
            let world = world(true).await;
            world.send(8192).await;
            let worktree = apply(&world.shared, world.mv).await.unwrap();
            let (entered, reached) = tokio::sync::oneshot::channel();
            let (release, resume) = tokio::sync::oneshot::channel::<()>();
            let blocker = tokio::task::spawn_blocking(move || {
                entered.send(()).unwrap();
                let _ = resume.blocking_recv();
            });
            reached.await.unwrap();
            // The first Commit is suspended at its state.json read, before publishing anything.
            let mut first = Box::pin(commit(&world.shared, world.mv));
            let pending = std::future::poll_fn(|cx| Poll::Ready(first.as_mut().poll(cx))).await;
            assert!(pending.is_pending());
            let second =
                tokio::time::timeout(crate::PATIENCE, commit(&world.shared, world.mv)).await;
            let discarded =
                tokio::time::timeout(crate::PATIENCE, discard(&world.shared, world.mv)).await;
            release.send(()).unwrap();
            blocker.await.unwrap();
            assert!(
                matches!(second, Ok(Err(_))),
                "a retry must refuse the active Commit"
            );
            assert!(
                matches!(discarded, Ok(Err(_))),
                "Discard must refuse the active Commit"
            );
            assert_eq!(first.await.unwrap().id, world.workspace);
            assert_eq!(world.state_of(), InState::Committed);
            assert!(worktree.exists());
            assert_eq!(
                commit(&world.shared, world.mv).await.unwrap().id,
                world.workspace
            );
        });
}

/// Records a Move back, then drops its Commit future right after the record.
/// Returns its world, new worktree and exact old archive directory.
async fn recorded_back() -> (World, PathBuf, PathBuf) {
    let world = world(false).await;
    world.send(8192).await;
    let path = apply(&world.shared, world.mv).await.unwrap();
    commit(&world.shared, world.mv).await.unwrap();
    setup_reaches(&world, SetupState::NotConfigured).await;
    record_back(world, &path).await
}

/// Archives `world` at `path` and records its next arrival, held before copy.
async fn record_back(mut world: World, path: &Path) -> (World, PathBuf, PathBuf) {
    fs::write(path.join(".worktreeinclude"), ".env*\n").unwrap();
    fs::write(world.root.join(".git/info/exclude"), ".env*\n").unwrap();
    fs::write(path.join(".env.kept"), "KEPT=1\n").unwrap();
    crate::workspaces::archive(&world.shared, world.workspace)
        .await
        .unwrap();
    let archive = world.shared.state.records().workspaces[&world.workspace]
        .archive
        .clone()
        .unwrap();
    fs::create_dir_all(archive.directory.parent().unwrap().join("unrelated")).unwrap();
    fs::write(world.root.join(".env.checkout"), "CHECKOUT=1\n").unwrap();
    world.mv = MoveId::from_uuid(uuid::Uuid::now_v7());
    world.send(8192).await;
    let path = apply(&world.shared, world.mv).await.unwrap();
    fs::write(path.join(".worktreeinclude"), ".env*\n").unwrap();
    fs::create_dir_all(path.join(".ensemblr")).unwrap();
    fs::write(path.join(".ensemblr/settings.toml"), "[scripts]\nsetup = 'test -f .env.kept && test -f .env.checkout && echo ran >> setup.log'\n").unwrap();
    let pause = crate::workspaces::pause::Pause {
        at: crate::workspaces::pause::PauseAt::AfterRecord,
        ..Default::default()
    };
    *world.shared.creation_pause.lock().unwrap() = Some(pause.clone());
    let owned = Arc::clone(&world.shared);
    let mv = world.mv;
    let task = tokio::spawn(async move { commit(&owned, mv).await });
    pause.reached.notified().await;
    task.abort();
    let _ = task.await;
    (world, path, archive.directory)
}

/// Reopens the same store after dropping every task and Shared owned by `world`.
fn restart(mut world: World) -> World {
    let config = world.shared.config.clone();
    world.shared.close();
    drop(world.shared);
    world.shared = Shared::open(config).unwrap();
    world
}

/// Waits, on the hub's updates, until `world`'s Workspace shows setup as `wanted`.
async fn setup_reaches(world: &World, wanted: SetupState) {
    let (subscriber, mut received) = crate::hub::tests::subscriber(1, 1, 64);
    let (_, now, _) = world.shared.live.hub.subscribe_summaries(subscriber);
    let there =
        |summary: &WorkspaceSummary| summary.id == world.workspace && summary.setup == wanted;
    if now.iter().any(there) {
        return;
    }
    tokio::time::timeout(crate::PATIENCE, async {
        while let Some(frame) = received.recv().await {
            if let ServerFrame::Update {
                update: Update::WorkspaceChanged { summary },
                ..
            } = frame
                && there(&summary)
            {
                return;
            }
        }
        panic!("the hub's feed ended");
    })
    .await
    .expect("setup never got there");
}

/// Whether the journal of `world`'s arrival owes nothing more.
fn owes_nothing(world: &World) -> bool {
    let row = ledger::in_get(&world.shared, world.mv).unwrap().unwrap();
    let created: super::created::Created = serde_json::from_str(&row.created).unwrap();
    created.finish.is_none()
}

/// Checks files, exact archive cleanup and setup `log` for `world` at `path` and `archive`.
fn finished_back(world: &World, path: &Path, archive: &Path, log: &str) {
    assert_eq!(
        fs::read_to_string(path.join(".env.kept")).unwrap(),
        "KEPT=1\n"
    );
    assert_eq!(
        fs::read_to_string(path.join(".env.checkout")).unwrap(),
        "CHECKOUT=1\n"
    );
    assert!(!archive.exists(), "old archive remains");
    assert!(archive.parent().unwrap().join("unrelated").exists());
    assert!(!world.refs().contains("refs/ensemblr/archived/"));
    assert_eq!(fs::read_to_string(path.join("setup.log")).unwrap(), log);
    let subject = ensemblr_event::Subject {
        kind: ensemblr_core::events::WORKSPACE,
        id: world.workspace.uuid(),
    };
    let count = world
        .shared
        .state
        .store()
        .subject_events(subject)
        .unwrap()
        .iter()
        .filter_map(|event| ensemblr_event::from_json::<WorkspaceEvent>(&event.payload).ok())
        .filter(|event| matches!(event, WorkspaceEvent::Arrived { mv, .. } if *mv == world.mv))
        .count();
    assert_eq!(count, 1, "Commit replayed Arrived");
}

#[tokio::test]
async fn restart_after_record_finishes_a_move_back_once() {
    let (mut world, path, archive) = recorded_back().await;
    world = restart(world);
    recovered(&world.shared).await;
    setup_reaches(&world, SetupState::Succeeded).await;
    finished_back(&world, &path, &archive, "ran\n");
    commit(&world.shared, world.mv).await.unwrap();
    assert!(owes_nothing(&world));
    world = restart(world);
    recovered(&world.shared).await;
    finished_back(&world, &path, &archive, "ran\n");
    world.shared.close();
}

#[tokio::test]
async fn commit_retry_finishes_without_restart() {
    let (world, path, archive) = recorded_back().await;
    commit(&world.shared, world.mv).await.unwrap();
    setup_reaches(&world, SetupState::Succeeded).await;
    finished_back(&world, &path, &archive, "ran\n");
    world.shared.close();
}

#[tokio::test]
async fn repeated_commit_keeps_setup_pending_across_two_interrupted_recoveries() {
    let (mut world, path, archive) = recorded_back().await;
    for _ in 0..2 {
        let pause = hold_setup(&world);
        recovered(&world.shared).await;
        pause.reached.notified().await;
        commit(&world.shared, world.mv).await.unwrap();
        assert!(!owes_nothing(&world));
        assert!(
            world.shared.state.records().workspaces[&world.workspace]
                .mark
                .is_none()
        );
        world = restart(world);
    }
    recovered(&world.shared).await;
    setup_reaches(&world, SetupState::Succeeded).await;
    assert!(owes_nothing(&world));
    assert_eq!(
        fs::read_to_string(path.join("setup.log")).unwrap(),
        "ran\nran\nran\n"
    );
    finished_back(&world, &path, &archive, "ran\nran\nran\n");
    world = restart(world);
    recovered(&world.shared).await;
    commit(&world.shared, world.mv).await.unwrap();
    assert!(!world.shared.state.setups().contains_key(&world.workspace));
    finished_back(&world, &path, &archive, "ran\nran\nran\n");
    world.shared.close();
}

/// Holds `world`'s next setup after its script exits, before durable settlement.
fn hold_setup(world: &World) -> crate::workspaces::pause::Pause {
    let pause = crate::workspaces::pause::Pause {
        at: crate::workspaces::pause::PauseAt::SetupSettling,
        ..Default::default()
    };
    *world.shared.creation_pause.lock().unwrap() = Some(pause.clone());
    pause
}

#[tokio::test]
async fn only_definitive_setup_results_settle_an_arrival() {
    for (settings, state, pending) in [
        ("", SetupState::NotConfigured, false),
        (
            "[scripts]\nsetup = 'exit 7'\n",
            SetupState::Failed { status: Some(7) },
            false,
        ),
        (
            "[scripts]\nsetup = 'kill -TERM $$'\n",
            SetupState::Failed { status: None },
            true,
        ),
    ] {
        let (mut world, path, _) = recorded_back().await;
        fs::write(path.join(".ensemblr/settings.toml"), settings).unwrap();
        world = restart(world);
        commit(&world.shared, world.mv).await.unwrap();
        setup_reaches(&world, state).await;
        assert_eq!(!owes_nothing(&world), pending);
        assert!(
            world.shared.state.records().workspaces[&world.workspace]
                .mark
                .is_none()
        );
        if !pending {
            world = restart(world);
            recovered(&world.shared).await;
            commit(&world.shared, world.mv).await.unwrap();
            assert!(!world.shared.state.setups().contains_key(&world.workspace));
        }
        world.shared.close();
    }
}

#[tokio::test]
async fn one_unreadable_file_does_not_stop_setup() {
    use std::os::unix::fs::PermissionsExt as _;
    let (mut world, path, _) = recorded_back().await;
    fs::write(
        path.join(".ensemblr/settings.toml"),
        "[scripts]\nsetup = 'echo ran >> setup.log'\n",
    )
    .unwrap();
    let source = world.root.join(".env.checkout");
    fs::set_permissions(&source, fs::Permissions::from_mode(0o000)).unwrap();
    world = restart(world);
    recovered(&world.shared).await;
    setup_reaches(&world, SetupState::Succeeded).await;
    assert!(!path.join(".env.checkout").exists());
    assert!(path.join(".env.kept").exists());
    world.shared.close();
}

#[tokio::test]
async fn an_archive_outside_the_root_is_left_and_setup_comes() {
    let (mut world, path, archive) = recorded_back().await;
    let outside = world.directory.path().join("outside");
    fs::create_dir(&outside).unwrap();
    world
        .shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "UPDATE moves_in SET created = json_set(created, '$.finish.CopyAndClean.old.directory', ?2) WHERE mv = ?1",
                rusqlite::params![world.mv.to_string(), outside.to_str().unwrap()],
            )?;
            Ok(())
        })
        .unwrap();
    world = restart(world);
    recovered(&world.shared).await;
    setup_reaches(&world, SetupState::Succeeded).await;
    assert!(outside.exists() && archive.exists());
    assert!(path.join(".env.checkout").exists());
    world.shared.close();
}

#[tokio::test]
async fn an_arrival_archived_again_owes_nothing() {
    let (world, path, _) = recorded_back().await;
    crate::workspaces::archive(&world.shared, world.workspace)
        .await
        .unwrap();
    commit(&world.shared, world.mv).await.unwrap();
    assert!(owes_nothing(&world));
    assert!(!path.exists());
    assert!(!world.shared.state.setups().contains_key(&world.workspace));
    world.shared.close();
}

#[tokio::test]
async fn old_committed_rows_do_not_run_setup() {
    let mut world = world(false).await;
    world.send(8192).await;
    let path = apply(&world.shared, world.mv).await.unwrap();
    commit(&world.shared, world.mv).await.unwrap();
    crate::workspaces::stop_setups(&world.shared);
    world
        .shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "UPDATE moves_in SET created = json_remove(created, '$.finish') WHERE mv = ?1",
                [world.mv.to_string()],
            )?;
            Ok(())
        })
        .unwrap();
    fs::create_dir_all(path.join(".ensemblr")).unwrap();
    fs::write(
        path.join(".ensemblr/settings.toml"),
        "[scripts]\nsetup = 'echo unexpected > setup.log'\n",
    )
    .unwrap();
    assert_eq!(
        ledger::in_unfinished(&world.shared).unwrap(),
        Vec::<MoveId>::new()
    );
    world = restart(world);
    recovered(&world.shared).await;
    commit(&world.shared, world.mv).await.unwrap();
    assert!(!path.join("setup.log").exists());
    assert!(!world.shared.state.setups().contains_key(&world.workspace));
    world.shared.close();
}

#[tokio::test]
async fn recovery_retires_the_old_arrival_before_a_subscriber_during_copy() {
    let (world, path, _) = recorded_back().await;
    let setup = hold_setup(&world);
    commit(&world.shared, world.mv).await.unwrap();
    setup.reached.notified().await;
    let old = world.mv;
    let (world, path, archive) = record_back(world, &path).await;
    let world = restart(world);
    world
        .shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "UPDATE moves_in SET at = CASE WHEN mv = ?1 THEN 1 ELSE 2 END",
                [old.to_string()],
            )?;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        ledger::in_unfinished(&world.shared).unwrap(),
        vec![old, world.mv]
    );
    let pause = crate::workspaces::pause::Pause {
        at: crate::workspaces::pause::PauseAt::BeforeArrivalCopy,
        ..Default::default()
    };
    *world.shared.creation_pause.lock().unwrap() = Some(pause.clone());
    let shared = Arc::clone(&world.shared);
    let recovery = tokio::spawn(async move { recovered(&shared).await });
    pause.reached.notified().await;
    assert!(ledger::in_get(&world.shared, old).unwrap().unwrap().at > 2);
    crate::workspaces::opened(&world.shared, world.workspace);
    assert!(!world.shared.state.setups().contains_key(&world.workspace));
    pause.resume.notify_one();
    recovery.await.unwrap();
    setup_reaches(&world, SetupState::Succeeded).await;
    finished_back(&world, &path, &archive, "ran\n");
    assert_eq!(
        ledger::in_unfinished(&world.shared).unwrap(),
        Vec::<MoveId>::new()
    );
    world.shared.close();
}
