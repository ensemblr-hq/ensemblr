//! Archiving, restoring and deleting Workspaces, and the settings writer,
//! against a temporary origin and root clone with the fake `gh` (phase
//! plan §6.1 #10-13).

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;

use ensemblr_core::Lifecycle;
use ensemblr_core::layers::PersonalSetting;
use ensemblr_core::settings::{FILE, Scripts};
use ensemblr_protocol::{
    Capture, Failure, KeptBecause, Notice, Request, Response, SourceRequest, WorkState,
};
use support::{
    Fixture, add_project, archive, archive_folder, create, git_ok, git_out, list, new_workspace,
    setup_done,
};

/// A lock persists after restart and blocks both bulk deletion paths until unlocked.
#[tokio::test]
async fn locked_archives_block_bulk_deletion() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let (summary, _) = create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    let workspace = summary.id;
    let lock = Request::SetLocked {
        workspace,
        locked: true,
    };
    let remove = Request::RemoveProject {
        project: project.id,
    };

    assert_eq!(
        daemon.request(lock.clone()).await,
        Err(Failure::NotArchived)
    );
    daemon
        .request(Request::ArchiveWorkspace { workspace })
        .await
        .unwrap();
    assert!(matches!(
        daemon.request(lock).await,
        Ok(Response::Workspace { summary, .. }) if summary.locked
    ));
    daemon.close();

    let daemon = fixture.open();
    assert_eq!(
        daemon
            .request(Request::DeleteUnlockedWorkspace { workspace })
            .await,
        Err(Failure::WorkspaceLocked)
    );
    assert_eq!(
        daemon.request(remove.clone()).await,
        Err(Failure::ProjectHasLockedWorkspaces { count: 1 })
    );
    daemon
        .request(Request::SetLocked {
            workspace,
            locked: false,
        })
        .await
        .unwrap();
    assert_eq!(daemon.request(remove).await, Ok(Response::Done));
    daemon.close();
}

#[tokio::test]
async fn archiving_keeps_the_work_and_restoring_puts_it_back_unstaged() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let (summary, _) = create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    assert_eq!(
        setup_done(&daemon, summary.id).await,
        ensemblr_protocol::SetupState::Succeeded
    );
    let worktree = fixture.worktree(&summary);
    fs::write(worktree.join("README.md"), "changed\n").unwrap();
    fs::write(worktree.join("notes.txt"), "untracked\n").unwrap();
    fs::create_dir_all(worktree.join(".context/plans")).unwrap();
    fs::write(worktree.join(".context/plans/p.md"), "plan\n").unwrap();
    fs::write(worktree.join(".env.local"), "SECRET=mine\n").unwrap();
    let tip = git_out(&worktree, &["rev-parse", "HEAD"]);
    let snapshot = format!("refs/ensemblr/archived/{}", summary.id);

    let (bytes, _) = archive(&daemon, summary.id).await.unwrap();

    assert!(bytes > 0);
    assert!(!worktree.exists());
    assert!(git_ok(
        &fixture.root,
        &[
            "rev-parse",
            "--verify",
            &format!("refs/heads/{}", summary.branch)
        ]
    ));
    assert_eq!(
        git_out(&fixture.root, &["rev-parse", &format!("{snapshot}^")]),
        tip
    );
    let files = git_out(&fixture.root, &["ls-tree", "-r", "--name-only", &snapshot]);
    assert!(files.lines().any(|file| file == "notes.txt"), "{files}");
    assert!(!files.contains(".context"), "{files}");
    assert_eq!(
        git_out(&fixture.root, &["show", &format!("{snapshot}:README.md")]),
        "changed"
    );
    let folder = archive_folder(&fixture);
    assert_eq!(
        fs::read_to_string(folder.join(".context/plans/p.md")).unwrap(),
        "plan\n"
    );
    assert_eq!(
        fs::read_to_string(folder.join("files/.env.local")).unwrap(),
        "SECRET=mine\n"
    );
    assert!(folder.join("archive-metadata.json").exists());
    assert_eq!(list(&daemon, true).await[0].lifecycle, Lifecycle::Archived);
    assert_eq!(
        archive(&daemon, summary.id).await,
        Err(Failure::AlreadyArchived)
    );

    let restored = daemon
        .request(Request::RestoreWorkspace {
            workspace: summary.id,
        })
        .await;

    let Ok(Response::Workspace {
        summary: back,
        notices,
    }) = restored
    else {
        panic!("{restored:?}");
    };
    assert!(notices.is_empty(), "{notices:?}");
    assert_eq!(back.lifecycle, Lifecycle::Live);
    assert_eq!(git_out(&worktree, &["diff", "--name-only"]), "README.md");
    assert_eq!(git_out(&worktree, &["diff", "--cached", "--name-only"]), "");
    assert_eq!(
        git_out(&worktree, &["status", "--porcelain"]),
        "M README.md\n?? notes.txt"
    );
    assert_eq!(
        fs::read_to_string(worktree.join(".context/plans/p.md")).unwrap(),
        "plan\n"
    );
    assert_eq!(
        fs::read_to_string(worktree.join(".env.local")).unwrap(),
        "SECRET=mine\n"
    );
    assert_eq!(
        setup_done(&daemon, summary.id).await,
        ensemblr_protocol::SetupState::Succeeded
    );
    assert_eq!(fixture.setup_runs(), 2);
    daemon.close();
}

#[tokio::test]
async fn deleting_the_branch_on_archive_keeps_its_work_and_spares_an_adopted_one() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    daemon
        .request(Request::SetPersonalSetting {
            project: project.id,
            setting: PersonalSetting::DeleteLocalBranchOnArchive(Some(true)),
        })
        .await
        .unwrap();
    let (cut, _) = create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    let (adopted, _) = create(
        &daemon,
        new_workspace(
            project.id,
            SourceRequest::Branch {
                name: "feature".to_owned(),
                duplicate: false,
            },
        ),
    )
    .await
    .unwrap();
    let cut_worktree = fixture.worktree(&cut);
    fs::write(cut_worktree.join("unpushed.txt"), "committed\n").unwrap();
    git_out(&cut_worktree, &["add", "unpushed.txt"]);
    git_out(&cut_worktree, &["commit", "-qm", "unpushed"]);
    let unpushed = git_out(&cut_worktree, &["rev-parse", "HEAD"]);
    fs::write(cut_worktree.join("README.md"), "unsaved\n").unwrap();

    let (_, cut_notices) = archive(&daemon, cut.id).await.unwrap();
    let (_, adopted_notices) = archive(&daemon, adopted.id).await.unwrap();

    assert!(cut_notices.is_empty(), "{cut_notices:?}");
    assert!(!git_ok(
        &fixture.root,
        &[
            "rev-parse",
            "--verify",
            &format!("refs/heads/{}", cut.branch)
        ]
    ));
    // The snapshot is kept even so: it alone still reaches the unpushed
    // commit and the unsaved edit (ADR 0173).
    assert_eq!(
        git_out(
            &fixture.root,
            &["rev-parse", &format!("refs/ensemblr/archived/{}^", cut.id)]
        ),
        unpushed
    );
    assert_eq!(
        adopted_notices,
        [Notice::BranchKept {
            reason: KeptBecause::Adopted
        }]
    );
    assert!(git_ok(
        &fixture.root,
        &["rev-parse", "--verify", "refs/heads/feature"]
    ));
    assert!(git_ok(
        &fixture.root,
        &[
            "rev-parse",
            "--verify",
            &format!("refs/ensemblr/archived/{}", adopted.id)
        ]
    ));

    let restored = daemon
        .request(Request::RestoreWorkspace { workspace: cut.id })
        .await;

    let Ok(Response::Workspace { notices, .. }) = restored else {
        panic!("{restored:?}");
    };
    assert!(notices.is_empty(), "{notices:?}");
    assert_eq!(git_out(&cut_worktree, &["rev-parse", "HEAD"]), unpushed);
    assert_eq!(
        git_out(&cut_worktree, &["status", "--porcelain"]),
        "M README.md"
    );
    daemon.close();
}

#[tokio::test]
async fn a_snapshot_that_cant_be_kept_leaves_the_worktree() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let (summary, _) = create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    let worktree = fixture.worktree(&summary);
    fs::write(worktree.join("notes.txt"), "untracked\n").unwrap();
    let refs = fixture.root.join(".git/refs/ensemblr");
    fs::create_dir_all(&refs).unwrap();
    fs::set_permissions(&refs, fs::Permissions::from_mode(0o555)).unwrap();

    let archived = archive(&daemon, summary.id).await;

    fs::set_permissions(&refs, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        archived,
        Err(Failure::CaptureFailed {
            what: Capture::Snapshot
        })
    );
    assert!(worktree.join("notes.txt").exists());
    let live = list(&daemon, false).await;
    assert_eq!(
        (live[0].lifecycle, live[0].state),
        (Lifecycle::Live, WorkState::Ready)
    );
    assert!(
        fs::read_dir(fixture.places.archived_contexts().join("demo"))
            .unwrap()
            .next()
            .is_none()
    );
    daemon.close();
}

#[tokio::test]
async fn deleting_removes_everything_but_an_adopted_branch() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let (cut, _) = create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    let (adopted, _) = create(
        &daemon,
        new_workspace(
            project.id,
            SourceRequest::Branch {
                name: "feature".to_owned(),
                duplicate: false,
            },
        ),
    )
    .await
    .unwrap();
    let adopted_worktree = fixture.worktree(&adopted);
    archive(&daemon, cut.id).await.unwrap();
    let folder = archive_folder(&fixture);

    let deleted_cut = daemon
        .request(Request::DeleteWorkspace { workspace: cut.id })
        .await;
    let deleted_adopted = daemon
        .request(Request::DeleteWorkspace {
            workspace: adopted.id,
        })
        .await;

    assert_eq!(deleted_cut, Ok(Response::Done));
    assert_eq!(deleted_adopted, Ok(Response::Done));
    assert!(!folder.exists());
    assert!(!git_ok(
        &fixture.root,
        &[
            "rev-parse",
            "--verify",
            &format!("refs/ensemblr/archived/{}", cut.id)
        ]
    ));
    assert!(!git_ok(
        &fixture.root,
        &[
            "rev-parse",
            "--verify",
            &format!("refs/heads/{}", cut.branch)
        ]
    ));
    assert!(!adopted_worktree.exists());
    assert!(git_ok(
        &fixture.root,
        &["rev-parse", "--verify", "refs/heads/feature"]
    ));
    assert_eq!(list(&daemon, false).await, []);
    assert_eq!(list(&daemon, true).await, []);
    assert_eq!(
        git_out(&fixture.root, &["worktree", "list", "--porcelain"])
            .matches("worktree ")
            .count(),
        1
    );
    daemon.close();
}

#[tokio::test]
async fn the_settings_writer_keeps_the_rest_of_the_file_and_refuses_a_broken_one() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let (summary, _) = create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    let file = fixture.worktree(&summary).join(FILE);
    let before = fs::read_to_string(&file).unwrap();
    let scripts = Scripts {
        setup: Some("make setup".to_owned()),
        ..Scripts::default()
    };

    let written = daemon
        .request(Request::WriteScripts {
            workspace: summary.id,
            scripts: scripts.clone(),
        })
        .await;
    fs::write(&file, "this isn't [toml").unwrap();
    let refused = daemon
        .request(Request::WriteScripts {
            workspace: summary.id,
            scripts,
        })
        .await;

    assert!(
        matches!(written, Ok(Response::Workspace { .. })),
        "{written:?}"
    );
    assert_eq!(
        refused,
        Err(Failure::SettingsUnparseable { path: file.clone() })
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "this isn't [toml");
    assert!(before.starts_with("#:schema"));
    daemon.close();
}

/// What an archive that lost a race with a running build left (ADR 0154):
/// git took the worktree's `.git` and admin folder, the build's output
/// stayed, and the snapshot that attempt took is still at the archive ref.
#[tokio::test]
async fn a_worktree_git_half_removed_is_missing_and_archives_with_the_snapshot_it_left() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let (summary, _) = create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    let worktree = fixture.worktree(&summary);
    fs::write(worktree.join("notes.txt"), "untracked\n").unwrap();
    git_out(&worktree, &["add", "-A"]);
    git_out(&worktree, &["commit", "-qm", "snapshot"]);
    let snapshot = format!("refs/ensemblr/archived/{}", summary.id);
    git_out(&worktree, &["update-ref", &snapshot, "HEAD"]);
    git_out(&worktree, &["reset", "-q", "HEAD^"]);
    daemon.close();
    let dot_git = fs::read_to_string(worktree.join(".git")).unwrap();
    let admin = worktree.join(dot_git.trim().strip_prefix("gitdir:").unwrap().trim());
    fs::remove_dir_all(admin).unwrap();
    fs::remove_file(worktree.join(".git")).unwrap();
    fs::create_dir_all(worktree.join("target")).unwrap();
    fs::write(worktree.join("target/out"), "built\n").unwrap();

    let daemon = fixture.open();
    let missing = list(&daemon, false).await;
    let archived = archive(&daemon, summary.id).await;

    assert_eq!(missing[0].state, WorkState::Missing);
    let (bytes, _) = archived.unwrap();
    assert!(bytes > 0);
    assert!(!worktree.exists());
    assert_eq!(list(&daemon, true).await[0].lifecycle, Lifecycle::Archived);
    let restored = daemon
        .request(Request::RestoreWorkspace {
            workspace: summary.id,
        })
        .await;
    assert!(
        matches!(&restored, Ok(Response::Workspace { notices, .. }) if notices.is_empty()),
        "{restored:?}"
    );
    assert_eq!(
        git_out(&worktree, &["status", "--porcelain"]),
        "?? notes.txt"
    );
    daemon.close();
}

#[tokio::test]
async fn a_live_workspace_whose_worktree_went_missing_comes_back_from_its_branch() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let (summary, _) = create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    let worktree = fixture.worktree(&summary);
    daemon.close();
    fs::remove_dir_all(&worktree).unwrap();

    let daemon = fixture.open();
    let missing = list(&daemon, false).await;
    let restored = daemon
        .request(Request::RestoreWorkspace {
            workspace: summary.id,
        })
        .await;

    assert_eq!(missing[0].state, WorkState::Missing);
    assert!(
        matches!(restored, Ok(Response::Workspace { .. })),
        "{restored:?}"
    );
    assert!(worktree.join(".git").exists());
    assert_eq!(list(&daemon, false).await[0].state, WorkState::Ready);
    daemon.close();
}

#[tokio::test]
async fn a_snapshot_restore_couldnt_apply_survives_the_next_archive_until_delete() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let (summary, _) = create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    let worktree = fixture.worktree(&summary);
    fs::write(worktree.join("README.md"), "first archive\n").unwrap();
    archive(&daemon, summary.id).await.unwrap();
    let archived = format!("refs/ensemblr/archived/{}", summary.id);
    let first = git_out(&fixture.root, &["rev-parse", &archived]);
    // The branch moves on while archived, from the root checkout.
    let branch = format!("refs/heads/{}", summary.branch);
    let tree = git_out(&fixture.root, &["rev-parse", &format!("{branch}^{{tree}}")]);
    let moved = git_out(
        &fixture.root,
        &["commit-tree", &tree, "-p", &branch, "-m", "moved on"],
    );
    git_out(&fixture.root, &["update-ref", &branch, &moved]);

    let restored = daemon
        .request(Request::RestoreWorkspace {
            workspace: summary.id,
        })
        .await;
    let Ok(Response::Workspace { notices, .. }) = restored else {
        panic!("{restored:?}");
    };
    assert_eq!(notices, [Notice::ArchivedChangesNotApplied]);
    archive(&daemon, summary.id).await.unwrap();

    let unapplied = format!("refs/ensemblr/unapplied/{}-", summary.id);
    let aside = git_out(
        &fixture.root,
        &[
            "for-each-ref",
            "--format=%(objectname)",
            &format!("{unapplied}*"),
        ],
    );
    assert_eq!(aside, first);
    assert_ne!(git_out(&fixture.root, &["rev-parse", &archived]), first);

    let deleted = daemon
        .request(Request::DeleteWorkspace {
            workspace: summary.id,
        })
        .await;

    assert_eq!(deleted, Ok(Response::Done));
    assert_eq!(
        git_out(&fixture.root, &["for-each-ref", &format!("{unapplied}*")]),
        ""
    );
    daemon.close();
}
