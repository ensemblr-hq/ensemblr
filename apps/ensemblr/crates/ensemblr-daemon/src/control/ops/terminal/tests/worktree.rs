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

    for (answer, dir) in [(&here, None), (&below, Some("sub"))] {
        let job = answer["jobs"][0]["jobId"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap();
        let response = crate::agent::handle(
            &fixture.shared,
            ensemblr_protocol::AgentRequest::JobDetail { job },
        )
        .await
        .unwrap();
        let ensemblr_protocol::Response::Agent(ensemblr_protocol::AgentResponse::JobDetail(detail)) =
            response
        else {
            panic!("expected job detail");
        };
        assert_eq!(detail.worktree.as_deref(), Some("parser"));
        assert_eq!(detail.dir.as_deref(), dir);
        assert_eq!(detail.history.runs, 0);
    }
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

#[tokio::test]
async fn a_restart_from_a_child_stops_only_the_childs_setup() {
    use ensemblr_core::settings::Scripts;
    use ensemblr_core::terminal::{TerminalKind, TerminalState};
    use ensemblr_protocol::{Response, StartTerminal, TerminalRequest, TerminalResponse};

    let fixture = Fixture::new().await;
    let parser = fixture.child("parser");
    let folder = children::path(&fixture.shared, fixture.workspace, parser).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    let scripts = Scripts {
        setup: Some("sleep 60".to_owned()),
        ..Scripts::default()
    };
    crate::settings::write_scripts(&fixture.shared, fixture.workspace, &scripts)
        .await
        .unwrap();
    let start = |worktree| {
        terminals::start_as(
            &fixture.shared,
            fixture.workspace,
            worktree,
            StartTerminal::Setup,
            true,
            None,
        )
    };
    let root_setup = start(None).await.unwrap();
    let child_setup = start(Some(parser)).await.unwrap();

    super::super::stop_running_setup(
        &fixture.shared,
        fixture.workspace,
        Some(parser),
        ensemblr_policy::Spelling::Bare,
    )
    .await
    .unwrap();

    let Ok(Response::Terminal(TerminalResponse::List { terminals: all })) = terminals::handle(
        &fixture.shared,
        TerminalRequest::List {
            workspace: fixture.workspace,
        },
    )
    .await
    else {
        panic!("List answered something else");
    };
    let state_of = |id| all.iter().find(|info| info.id == id).unwrap();
    let (root_now, child_now) = (state_of(root_setup.id), state_of(child_setup.id));
    assert_eq!(root_now.kind, TerminalKind::Setup);
    assert_eq!(root_now.state, TerminalState::Running);
    assert_ne!(child_now.state, TerminalState::Running);
}

#[tokio::test]
async fn a_childs_setup_kind_names_the_childs_setup_and_not_the_roots() {
    use ensemblr_control::args::terminal::ScriptKind;
    use ensemblr_core::settings::Scripts;
    use ensemblr_protocol::StartTerminal;

    let fixture = Fixture::new().await;
    let parser = fixture.child("parser");
    let folder = children::path(&fixture.shared, fixture.workspace, parser).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    let scripts = Scripts {
        setup: Some("sleep 60".to_owned()),
        ..Scripts::default()
    };
    crate::settings::write_scripts(&fixture.shared, fixture.workspace, &scripts)
        .await
        .unwrap();
    let start = |worktree| {
        terminals::start_as(
            &fixture.shared,
            fixture.workspace,
            worktree,
            StartTerminal::Setup,
            true,
            None,
        )
    };
    let root_setup = start(None).await.unwrap();
    let child_setup = start(Some(parser)).await.unwrap();
    let manager = fixture.session(Lineage::ROOT, SessionModes::default());
    let leaf = Lineage {
        parent: Some(manager),
        root: Some(manager),
        depth: 2,
        ..Lineage::ROOT
    };
    let session = fixture.session_in(leaf, SessionModes::default(), Some(parser));
    let origin = fixture.origin(session, leaf);

    let (_, found) = super::super::find(
        &fixture.shared,
        &origin,
        None,
        Some(ScriptKind::Setup),
        None,
    )
    .await
    .unwrap();

    assert_eq!(found.id, child_setup.id);
    assert_ne!(found.id, root_setup.id);
}
