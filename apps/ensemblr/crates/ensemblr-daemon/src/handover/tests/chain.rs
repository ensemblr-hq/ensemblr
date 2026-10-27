//! Parts in a chain, a missing base, and Orphaned refs (plan §4.2 #3, #4,
//! #5).

use std::fs;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::super::bundle::{self, REWRITE_AFTER};
use super::super::git::Git;
use super::super::{HandoverError, PartReason};
use super::{Machine, Server, files, git, origin, round, two};

#[tokio::test]
async fn a_chain_applies_whole_on_a_fresh_clone_and_its_last_part_alone_on_one_that_has_the_rest() {
    let temp = tempfile::tempdir().unwrap();
    let (one, two, workspace) = two(temp.path()).await;
    let here = one.worktree(workspace);
    let mut parts = Vec::new();
    for n in 0..3 {
        fs::write(here.join(format!("part{n}.txt")), format!("{n}\n")).unwrap();
        parts.push(
            one.store(workspace, PartReason::Idle)
                .await
                .unwrap()
                .unwrap(),
        );
    }
    round(&one, &two);
    two.apply(workspace).await.unwrap();
    fs::write(here.join("part3.txt"), "3\n").unwrap();
    parts.push(
        one.store(workspace, PartReason::Idle)
            .await
            .unwrap()
            .unwrap(),
    );
    round(&one, &two);

    let before = two.port.server.downloads.load(Ordering::Relaxed);
    two.apply(workspace).await.unwrap();
    let after = two.port.server.downloads.load(Ordering::Relaxed);
    let three = Machine::new(
        temp.path(),
        "three",
        &temp.path().join("origin.git"),
        &two.port.server,
    );
    round(&one, &three);
    let project = one.shared.state.records().workspaces[&workspace]
        .workspace
        .project;
    super::super::map_project(&three.shared, project, three.root.clone())
        .await
        .unwrap();
    three.apply(workspace).await.unwrap();

    assert_eq!(
        parts.iter().map(|part| part.part).collect::<Vec<_>>(),
        [0, 1, 2, 3]
    );
    assert_eq!(after - before, parts[3].chunks.len());
    assert_eq!(files(&two.worktree(workspace)), files(&here));
    assert_eq!(files(&three.worktree(workspace)), files(&here));
}

#[tokio::test]
async fn the_part_after_sixteen_is_a_part_0_again() {
    let temp = tempfile::tempdir().unwrap();
    let (one, _two, workspace) = two(temp.path()).await;
    let here = one.worktree(workspace);
    let mut numbers = Vec::new();
    for n in 0..=REWRITE_AFTER {
        fs::write(here.join("counter.txt"), format!("{n}\n")).unwrap();
        let part = one
            .store(workspace, PartReason::Idle)
            .await
            .unwrap()
            .unwrap();
        numbers.push(part.part);
    }

    let expected: Vec<u32> = (0..16).chain([0]).collect();
    assert_eq!(numbers, expected);
    assert_eq!(one.sync(workspace).chain.len(), 1);
}

#[tokio::test]
async fn a_part_whose_base_origin_no_longer_has_is_refused_naming_the_commit() {
    let temp = tempfile::tempdir().unwrap();
    let top = temp.path();
    let server = Arc::new(Server::default());
    let origin = origin(top);
    let (one, two) = (
        Machine::new(top, "one", &origin, &server),
        Machine::new(top, "two", &origin, &server),
    );
    let seed = top.join("seed");
    let first = git(&seed, &["rev-parse", "HEAD"]);
    fs::write(seed.join("README.md"), "moved on\n").unwrap();
    git(&seed, &["commit", "--quiet", "-am", "second"]);
    git(&seed, &["push", "--quiet", "origin", "main"]);
    let second = git(&seed, &["rev-parse", "HEAD"]);
    let project = one.add_project().await;
    let workspace = one.create(project).await;
    fs::write(one.worktree(workspace).join("work.txt"), "work\n").unwrap();
    let part = one
        .store(workspace, PartReason::Release)
        .await
        .unwrap()
        .unwrap();
    git(
        &seed,
        &[
            "push",
            "--quiet",
            "--force",
            "origin",
            &format!("{first}:main"),
        ],
    );
    git(&origin, &["reflog", "expire", "--expire=now", "--all"]);
    git(&origin, &["gc", "--quiet", "--prune=now"]);
    round(&one, &two);
    super::super::map_project(&two.shared, project, two.root.clone())
        .await
        .unwrap();

    let refused = two.apply(workspace).await;

    assert_eq!(
        part.prerequisites
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        std::slice::from_ref(&second)
    );
    assert!(
        matches!(&refused, Err(HandoverError::BaseMissing(oid)) if *oid == second),
        "{refused:?}"
    );
}

#[tokio::test]
async fn changes_made_after_the_lease_left_are_kept_as_an_orphaned_ref_every_machine_gets() {
    let temp = tempfile::tempdir().unwrap();
    let (one, two, workspace) = two(temp.path()).await;
    one.store(workspace, PartReason::Release)
        .await
        .unwrap()
        .unwrap();
    round(&one, &two);
    two.apply(workspace).await.unwrap();
    let here = one.worktree(workspace);
    fs::write(here.join("late.txt"), "made after the move\n").unwrap();
    fs::write(here.join("README.md"), "edited after the move\n").unwrap();
    two.store(workspace, PartReason::Release)
        .await
        .unwrap()
        .unwrap();
    round(&two, &one);

    let applied = one.apply(workspace).await.unwrap();

    let name = applied.orphaned.clone().unwrap();
    assert!(
        name.starts_with(&format!(
            "refs/ensemblr/orphaned/{workspace}/{}/",
            one.port.machine
        )),
        "{name}"
    );
    assert_eq!(
        git(&here, &["show", &format!("{name}:late.txt")]),
        "made after the move"
    );
    assert_eq!(
        git(&here, &["show", &format!("{name}:README.md")]),
        "edited after the move"
    );
    assert!(!here.join("late.txt").exists());
    assert_eq!(
        fs::read_to_string(here.join("README.md")).unwrap(),
        "demo\n"
    );
    let orphans = one.sync(workspace).orphans;
    assert_eq!(orphans.len(), 1);
    assert_eq!(orphans[0].name, name);
    assert_eq!(orphans[0].machine, one.port.machine);

    round(&one, &two);
    fs::write(two.worktree(workspace).join("more.txt"), "more\n").unwrap();
    two.store(workspace, PartReason::Idle)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        git(&two.root, &["rev-parse", &name]),
        git(&one.root, &["rev-parse", &name])
    );
}

#[tokio::test]
async fn an_orphaned_ref_in_the_same_second_gets_a_number_and_none_is_overwritten() {
    let temp = tempfile::tempdir().unwrap();
    let (one, _two, workspace) = two(temp.path()).await;
    let git_one = Git {
        config: &one.shared.config,
        dir: &one.root,
    };
    let head = git_one.resolve("HEAD").await.unwrap();
    let name = format!(
        "refs/ensemblr/orphaned/{workspace}/{}/20261026T120000Z",
        one.port.machine
    );

    let first = bundle::create_orphan(git_one, &name, &head).await.unwrap();
    let second = bundle::create_orphan(git_one, &name, &head).await.unwrap();
    let overwrite = git_one.create_ref(&first, &head).await;

    assert_eq!(first, name);
    assert_eq!(second, format!("{name}-1"));
    assert!(overwrite.is_err());
    assert!(one.orphan(workspace).await.unwrap().is_some());
    assert_eq!(one.orphan(workspace).await.unwrap(), None);
}
