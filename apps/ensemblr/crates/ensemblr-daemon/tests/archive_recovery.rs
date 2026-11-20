//! Archive and restore never lose the user's work: a restore that failed or
//! was cut off can be run again, and an archive cut off after the worktree
//! went records the folder it already kept.
#[expect(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;

use ensemblr_core::Lifecycle;
use ensemblr_protocol::{Failure, Request, Response, SourceRequest};
use support::{
    Fixture, add_project, archive, archive_folder, create, git_out, list, new_workspace, path,
};

/// The restore's answer, with the Workspace's id.
async fn restore(
    daemon: &ensemblr_daemon::testing::InProcess,
    workspace: ensemblr_core::WorkspaceId,
) -> Result<Response, Failure> {
    daemon
        .request(Request::RestoreWorkspace { workspace })
        .await
}

#[tokio::test]
async fn a_restore_that_failed_after_the_checkout_runs_again_with_the_work_back() {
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
    fs::write(worktree.join("README.md"), "changed\n").unwrap();
    archive(&daemon, summary.id).await.unwrap();
    let snapshot = format!("refs/ensemblr/archived/{}", summary.id);
    let kept = git_out(&fixture.root, &["rev-parse", &snapshot]);
    // The branch moved on, so the restore must set the snapshot aside, and
    // that step can't write its ref: it fails after the worktree was added.
    let branch = format!("refs/heads/{}", summary.branch);
    let tree = git_out(&fixture.root, &["rev-parse", &format!("{branch}^{{tree}}")]);
    let moved = git_out(
        &fixture.root,
        &["commit-tree", &tree, "-p", &branch, "-m", "moved on"],
    );
    git_out(&fixture.root, &["update-ref", &branch, &moved]);
    let refs = fixture.root.join(".git/refs/ensemblr");
    fs::set_permissions(&refs, fs::Permissions::from_mode(0o555)).unwrap();

    let failed = restore(&daemon, summary.id).await;

    fs::set_permissions(&refs, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(failed.is_err(), "{failed:?}");
    assert!(!worktree.exists(), "the failed restore left its worktree");
    assert_eq!(git_out(&fixture.root, &["rev-parse", &snapshot]), kept);
    let again = restore(&daemon, summary.id).await;
    assert!(again.is_ok(), "{again:?}");
    daemon.close();
}

#[tokio::test]
async fn a_restore_cut_off_after_the_checkout_is_finished_by_the_next_one() {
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
    fs::write(worktree.join("README.md"), "changed\n").unwrap();
    archive(&daemon, summary.id).await.unwrap();
    // What a daemon killed right after `git worktree add` leaves.
    git_out(
        &fixture.root,
        &[
            "worktree",
            "add",
            "--quiet",
            path(&worktree),
            summary.branch.as_str(),
        ],
    );

    let restored = restore(&daemon, summary.id).await;

    assert!(restored.is_ok(), "{restored:?}");
    assert_eq!(
        fs::read_to_string(worktree.join("README.md")).unwrap(),
        "changed\n"
    );
    daemon.close();
}

#[tokio::test]
async fn archiving_again_after_a_cut_off_archive_records_the_folder_it_kept() {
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
    fs::create_dir_all(worktree.join(".context/plans")).unwrap();
    fs::write(worktree.join(".context/plans/p.md"), "plan\n").unwrap();
    fs::write(worktree.join("README.md"), "changed\n").unwrap();
    archive(&daemon, summary.id).await.unwrap();
    // Undo only the row: what is left when the daemon died between the
    // worktree's removal and the `Archived` row.
    restore(&daemon, summary.id).await.unwrap();
    let folder = archive_folder(&fixture);
    let snapshot = format!("refs/ensemblr/archived/{}", summary.id);
    let kept = git_out(&fixture.root, &["rev-parse", &snapshot]);
    daemon.close();
    git_out(
        &fixture.root,
        &["worktree", "remove", "--force", path(&worktree)],
    );

    let daemon = fixture.open();
    assert_eq!(list(&daemon, false).await.len(), 1);
    let again = archive(&daemon, summary.id).await;

    assert!(again.is_ok(), "{again:?}");
    assert_eq!(list(&daemon, true).await[0].lifecycle, Lifecycle::Archived);
    assert_eq!(archive_folder(&fixture), folder);
    assert_eq!(git_out(&fixture.root, &["rev-parse", &snapshot]), kept);
    let restored = restore(&daemon, summary.id).await;
    assert!(restored.is_ok(), "{restored:?}");
    assert_eq!(
        fs::read_to_string(worktree.join(".context/plans/p.md")).unwrap(),
        "plan\n"
    );
    daemon.close();
}

#[tokio::test]
async fn restoring_a_workspace_whose_archive_was_cut_off_puts_its_work_back() {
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
    fs::create_dir_all(worktree.join(".context/plans")).unwrap();
    fs::write(worktree.join(".context/plans/p.md"), "plan\n").unwrap();
    fs::write(worktree.join("README.md"), "changed\n").unwrap();
    archive(&daemon, summary.id).await.unwrap();
    restore(&daemon, summary.id).await.unwrap();
    daemon.close();
    // What a daemon killed between the worktree's removal and the archive's
    // row leaves: the folder and the snapshot, no row, no worktree.
    let store = rusqlite::Connection::open(fixture.places.database()).unwrap();
    store.execute("DELETE FROM archives", []).unwrap();
    drop(store);
    git_out(
        &fixture.root,
        &["worktree", "remove", "--force", path(&worktree)],
    );

    let daemon = fixture.open();
    let restored = restore(&daemon, summary.id).await;

    assert!(restored.is_ok(), "{restored:?}");
    assert_eq!(
        fs::read_to_string(worktree.join("README.md")).unwrap(),
        "changed\n"
    );
    assert_eq!(
        fs::read_to_string(worktree.join(".context/plans/p.md")).unwrap(),
        "plan\n"
    );
    daemon.close();
}
