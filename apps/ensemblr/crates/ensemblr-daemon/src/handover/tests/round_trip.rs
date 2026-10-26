//! A Workspace moves whole (plan §4.2 #1, #2, #6, #8, #9).

use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::Path;
use std::time::Instant;

use super::super::chunks::{self, MOVE_MOST};
use super::super::{HandoverError, PartReason};
use super::{files, git, round, two};
use crate::handover::rows;

/// What `git status` says of `worktree`, and what is staged.
fn status(worktree: &Path) -> (String, String) {
    (
        git(
            worktree,
            &["status", "--porcelain=v2", "--untracked-files=all"],
        ),
        git(worktree, &["diff", "--cached", "--name-only"]),
    )
}

#[tokio::test]
async fn a_workspace_with_commits_changes_and_untracked_files_arrives_the_same() {
    let temp = tempfile::tempdir().unwrap();
    let (one, two, workspace) = two(temp.path()).await;
    let here = one.worktree(workspace);
    for n in 1..=3 {
        fs::write(here.join(format!("commit{n}.txt")), format!("{n}\n")).unwrap();
        git(&here, &["add", "."]);
        git(&here, &["commit", "--quiet", "-m", &format!("commit {n}")]);
        let checkpoint = format!("refs/ensemblr/checkpoints/{workspace}/{n}");
        git(&here, &["update-ref", &checkpoint, "HEAD"]);
    }
    fs::write(here.join("README.md"), "demo, changed\n").unwrap();
    git(&here, &["mv", "old.txt", "new.txt"]);
    fs::remove_file(here.join("gone.txt")).unwrap();
    fs::create_dir_all(here.join("deep/er")).unwrap();
    fs::write(here.join("deep/er/new.rs"), "fn new() {}\n").unwrap();
    fs::write(here.join("run.sh"), "#!/bin/sh\n").unwrap();
    fs::set_permissions(here.join("run.sh"), fs::Permissions::from_mode(0o755)).unwrap();
    symlink("README.md", here.join("link")).unwrap();
    fs::write(here.join(".env"), "SECRET=1\n").unwrap();
    fs::create_dir_all(here.join("node_modules")).unwrap();
    fs::write(here.join("node_modules/x"), "x\n").unwrap();
    fs::write(here.join(".context/plan.md"), "the plan\n").unwrap();

    let part = one
        .store(workspace, PartReason::Release)
        .await
        .unwrap()
        .unwrap();
    round(&one, &two);
    let applied = two.apply(workspace).await.unwrap();

    assert_eq!(applied.bundle.as_ref(), Some(&part));
    assert_eq!(applied.orphaned, None);
    let there = two.worktree(workspace);
    assert_ne!(there, here);
    let branch = git(&here, &["branch", "--show-current"]);
    assert_eq!(git(&there, &["branch", "--show-current"]), branch);
    assert_eq!(
        git(&there, &["rev-parse", "HEAD"]),
        git(&here, &["rev-parse", "HEAD"])
    );
    // `git mv` staged the rename here; there it comes back unstaged.
    git(&here, &["reset", "--quiet"]);
    assert_eq!(status(&there), status(&here));
    assert_eq!(status(&there).1, "");
    let without_ignored = |dir: &Path| {
        files(dir)
            .into_iter()
            .filter(|(name, _, _)| name != ".env" && !name.starts_with("node_modules"))
            .collect::<Vec<_>>()
    };
    assert_eq!(files(&there), without_ignored(&here));
    assert!(!there.join(".env").exists());
    assert!(!there.join("node_modules").exists());
    assert_eq!(
        fs::read_to_string(there.join(".context/plan.md")).unwrap(),
        "the plan\n"
    );
    let checkpoints = |dir: &Path| {
        git(
            dir,
            &[
                "for-each-ref",
                &format!("refs/ensemblr/checkpoints/{workspace}/"),
            ],
        )
    };
    assert_eq!(checkpoints(&there), checkpoints(&here));
    assert_eq!(two.sync(workspace).holder, Some(two.port.machine));
}

#[tokio::test]
async fn a_clean_workspace_on_origins_tip_takes_its_head_from_the_record() {
    let temp = tempfile::tempdir().unwrap();
    let (one, two, workspace) = two(temp.path()).await;
    let here = one.worktree(workspace);

    let part = one
        .store(workspace, PartReason::Release)
        .await
        .unwrap()
        .unwrap();
    round(&one, &two);
    two.apply(workspace).await.unwrap();

    let there = two.worktree(workspace);
    assert_eq!(
        part.head.as_str(),
        git(&here, &["rev-parse", "origin/main"])
    );
    assert_eq!(git(&there, &["rev-parse", "HEAD"]), part.head.as_str());
    assert_eq!(
        git(&there, &["branch", "--show-current"]),
        part.branch.as_str()
    );
    assert_eq!(status(&there).0, "");
}

#[tokio::test]
async fn hooks_and_signing_in_either_clone_dont_stop_a_part() {
    let temp = tempfile::tempdir().unwrap();
    let (one, two, workspace) = two(temp.path()).await;
    for machine in [&one, &two] {
        let hooks = machine.top.join("hooks");
        fs::create_dir_all(&hooks).unwrap();
        for hook in [
            "pre-commit",
            "post-checkout",
            "reference-transaction",
            "post-index-change",
        ] {
            fs::write(hooks.join(hook), "#!/bin/sh\nexit 1\n").unwrap();
            fs::set_permissions(hooks.join(hook), fs::Permissions::from_mode(0o755)).unwrap();
        }
        git(
            &machine.root,
            &["config", "core.hooksPath", hooks.to_str().unwrap()],
        );
        git(&machine.root, &["config", "commit.gpgSign", "true"]);
        git(&machine.root, &["config", "gpg.program", "false"]);
    }
    fs::write(one.worktree(workspace).join("work.txt"), "work\n").unwrap();

    one.store(workspace, PartReason::Release)
        .await
        .unwrap()
        .unwrap();
    round(&one, &two);
    two.apply(workspace).await.unwrap();

    assert_eq!(
        fs::read_to_string(two.worktree(workspace).join("work.txt")).unwrap(),
        "work\n"
    );
}

#[tokio::test]
async fn a_bundle_over_the_servers_file_limit_goes_up_in_chunks_and_comes_back_whole() {
    let temp = tempfile::tempdir().unwrap();
    let (mut one, mut two, workspace) = two(temp.path()).await;
    (one.port.max_file, two.port.max_file) = (64 * 1024, 64 * 1024);
    let here = one.worktree(workspace);
    // xorshift64: bytes zlib can't shrink, so the bundle stays large.
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let noise: Vec<u8> = (0..400_000)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[0]
        })
        .collect();
    fs::write(here.join("noise.bin"), &noise).unwrap();

    let part = one
        .store(workspace, PartReason::Release)
        .await
        .unwrap()
        .unwrap();
    round(&one, &two);
    two.apply(workspace).await.unwrap();

    assert!(part.chunks.len() > 4, "{} chunks", part.chunks.len());
    assert!(part.chunks.iter().all(|chunk| chunk.size <= 64 * 1024));
    assert_eq!(
        part.chunks.iter().map(|chunk| chunk.size).sum::<u64>(),
        part.size
    );
    assert_eq!(
        fs::read(two.worktree(workspace).join("noise.bin")).unwrap(),
        noise
    );
}

#[tokio::test]
async fn a_bundle_over_two_gibibytes_doesnt_move() {
    let temp = tempfile::tempdir().unwrap();
    let (one, _two, _workspace) = two(temp.path()).await;
    let file = temp.path().join("bundle");
    fs::write(&file, "x").unwrap();
    let mut staged = ensemblr_sync::files::parts::Staged::default();

    let refused = chunks::upload(
        &one.port,
        (&file, MOVE_MOST + 1),
        (temp.path(), &mut staged),
    )
    .await;

    assert!(
        matches!(refused, Err(HandoverError::TooLarge { size, limit }) if size == MOVE_MOST + 1 && limit == MOVE_MOST),
        "{refused:?}"
    );
}

#[tokio::test]
async fn a_thousand_changed_files_move_in_under_ten_seconds() {
    let temp = tempfile::tempdir().unwrap();
    let (one, two, workspace) = two(temp.path()).await;
    let here = one.worktree(workspace);
    for n in 0..1000 {
        let directory = here.join(format!("files/{}", n % 20));
        fs::create_dir_all(&directory).unwrap();
        fs::write(
            directory.join(format!("{n}.txt")),
            format!("file {n}\n").repeat(20),
        )
        .unwrap();
    }

    let start = Instant::now();
    one.store(workspace, PartReason::Release)
        .await
        .unwrap()
        .unwrap();
    round(&one, &two);
    two.apply(workspace).await.unwrap();
    let took = start.elapsed();

    assert_eq!(files(&two.worktree(workspace)), files(&here));
    assert!(took.as_secs_f64() < 10.0, "took {took:?}");
}

#[tokio::test]
async fn an_unchanged_workspace_writes_no_idle_part_but_a_release_names_the_last() {
    let temp = tempfile::tempdir().unwrap();
    let (one, _two, workspace) = two(temp.path()).await;
    fs::write(one.worktree(workspace).join("work.txt"), "work\n").unwrap();

    let first = one
        .store(workspace, PartReason::Idle)
        .await
        .unwrap()
        .unwrap();
    let again = one.store(workspace, PartReason::Idle).await.unwrap();
    let released = one.store(workspace, PartReason::Release).await.unwrap();

    assert_eq!(again, None);
    assert_eq!(released.as_ref(), Some(&first));
    let sync = one.sync(workspace);
    assert_eq!(sync.chain, vec![first.clone()]);
    assert!(sync.latest.is_some_and(|latest| latest.released));
    assert!(rows::row(&one.shared, workspace).unwrap().digest.is_some());
}
