//! What a Session in a Child worktree starts runs in that child's folder
//! (ADR 0205): its queued jobs, and the environment its terminals get.

use std::ffi::OsString;

use ensemblr_control::args::terminal::RunQueued;
use ensemblr_core::control::Lineage;
use ensemblr_core::env::{ROOT_WORKTREE, WORKSPACE_PATH};
use ensemblr_core::modes::SessionModes;

use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::terminals;
use crate::workspaces::children;

fn var(env: &[(OsString, Option<OsString>)], name: &str) -> Option<OsString> {
    env.iter()
        .rev()
        .find(|(key, _)| key == name)
        .and_then(|(_, value)| value.clone())
}

#[tokio::test]
async fn a_terminal_in_a_child_gets_the_childs_folder_and_names_the_root() {
    let fixture = Fixture::new().await;
    let parser = fixture.child("parser");
    let folder = children::path(&fixture.shared, fixture.workspace, parser).unwrap();

    let (cwd, child_env) =
        terminals::environment_in(&fixture.shared, fixture.workspace, Some(parser))
            .await
            .unwrap();
    let (root_cwd, root_env) = terminals::environment_in(&fixture.shared, fixture.workspace, None)
        .await
        .unwrap();

    assert_eq!(cwd, folder);
    assert_eq!(
        var(&child_env, WORKSPACE_PATH),
        Some(folder.into_os_string())
    );
    assert_eq!(
        var(&child_env, ROOT_WORKTREE),
        Some(fixture.worktree.clone().into_os_string())
    );
    assert_eq!(root_cwd, fixture.worktree);
    assert_eq!(
        var(&root_env, WORKSPACE_PATH),
        Some(fixture.worktree.clone().into_os_string())
    );
    assert_eq!(
        var(&root_env, ROOT_WORKTREE),
        None,
        "the root names no other root"
    );
}

#[tokio::test]
async fn a_child_that_is_gone_starts_no_terminal() {
    let fixture = Fixture::new().await;
    let gone = ensemblr_core::WorktreeId::from_uuid(uuid::Uuid::now_v7());

    let refused = terminals::environment_in(&fixture.shared, fixture.workspace, Some(gone)).await;

    assert!(matches!(
        refused,
        Err(ensemblr_protocol::Failure::WorktreeNotFound)
    ));
}

#[tokio::test]
async fn a_job_queued_in_a_child_runs_in_its_folder_and_cwd_is_relative_to_it() {
    let fixture = Fixture::new().await;
    let parser = fixture.child("parser");
    let folder = children::path(&fixture.shared, fixture.workspace, parser).unwrap();
    std::fs::create_dir_all(folder.join("sub")).unwrap();
    let session = fixture.session_in(Lineage::ROOT, SessionModes::default(), Some(parser));
    let origin = fixture.origin(session, Lineage::ROOT);
    let queue = |cwd: Option<&str>| RunQueued {
        command: "pwd".to_owned(),
        cwd: cwd.map(str::to_owned),
        label: None,
        wait: None,
        timeout_ms: Some(60_000),
    };

    let here = super::super::queue::run_queued(&fixture.shared, &origin, queue(None))
        .await
        .unwrap();
    let below = super::super::queue::run_queued(&fixture.shared, &origin, queue(Some("sub")))
        .await
        .unwrap();

    let folder = folder.canonicalize().unwrap();
    let printed = |answer: &serde_json::Value| {
        answer["jobs"][0]["tail"]
            .as_str()
            .unwrap()
            .trim()
            .to_owned()
    };
    assert_eq!(printed(&here), folder.to_string_lossy());
    assert_eq!(printed(&below), folder.join("sub").to_string_lossy());
}

#[tokio::test]
async fn a_job_queued_in_a_child_gets_the_childs_environment() {
    let fixture = Fixture::new().await;
    let parser = fixture.child("parser");
    let folder = children::path(&fixture.shared, fixture.workspace, parser).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    let session = fixture.session_in(Lineage::ROOT, SessionModes::default(), Some(parser));
    let origin = fixture.origin(session, Lineage::ROOT);
    let args = RunQueued {
        command: "printenv ENSEMBLR_WORKSPACE_PATH ENSEMBLR_ROOT_WORKTREE".to_owned(),
        cwd: None,
        label: None,
        wait: None,
        timeout_ms: Some(60_000),
    };

    let answer = super::super::queue::run_queued(&fixture.shared, &origin, args)
        .await
        .unwrap();

    let tail = answer["jobs"][0]["tail"].as_str().unwrap().to_owned();
    let lines: Vec<&str> = tail.lines().map(str::trim).collect();
    assert_eq!(
        lines.first().copied(),
        Some(&*folder.to_string_lossy()),
        "{tail}"
    );
    assert_eq!(
        lines.get(1).copied(),
        Some(&*fixture.worktree.to_string_lossy()),
        "{tail}"
    );
}

#[tokio::test]
async fn a_sibling_in_another_worktree_may_not_type_into_a_tokenless_shell() {
    let fixture = Fixture::new().await;
    let other = fixture.child("other");
    let manager = fixture.session(Lineage::ROOT, SessionModes::default());
    let leaf = Lineage {
        parent: Some(manager),
        root: Some(manager),
        depth: 2,
        ..Lineage::ROOT
    };
    let here = fixture.session_in(leaf, SessionModes::default(), None);
    let there = fixture.session_in(leaf, SessionModes::default(), Some(other));
    let (here, there) = (fixture.origin(here, leaf), fixture.origin(there, leaf));
    let terminal = ensemblr_core::terminal::TerminalId::from_uuid(uuid::Uuid::now_v7());
    crate::state::lock(&fixture.shared.control.server.started)
        .insert(terminal, (fixture.workspace, here.tree(), true));

    assert!(super::super::may_type(&fixture.shared, &here, terminal).is_ok());
    let denied = super::super::may_type(&fixture.shared, &there, terminal).unwrap_err();

    assert_eq!(denied.code, ensemblr_control::Code::DeniedScope);
}
