//! The Workspace ops against a real daemon in a temporary directory
//! (phase 12's §8 test 9, the Workspace half): Linear's rules on the
//! double, a path that leads out, the board, the focus broadcasts, the
//! settings patch, the gate's verdict.

pub(crate) mod fixture;

use std::path::Path;
use std::sync::Arc;

use ensemblr_control::args;
use ensemblr_control::{Envelope, LeaseId, Op, OpArgs, Origin, OriginKind, Reply};
use ensemblr_core::control::Lineage;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::paths::Places;
use ensemblr_policy::Spelling;
use ensemblr_protocol::{ControlUpdate, FocusPanel, FocusTarget};
use serde_json::{Value, json};

use self::fixture::{Fixture, updates};
use super::trackers::double::{Account, Double};
use crate::config::Config;
use crate::control::dispatch::dispatcher;
use crate::shared::Shared;

/// Runs `op` with `arguments` for `origin`, past the dispatcher.
pub(crate) async fn run(shared: &Arc<Shared>, origin: &Origin, op: Op, arguments: Value) -> Reply {
    let parsed = args::parse(op, arguments).map_err(|envelope: Envelope| envelope)?;
    let OpArgs::Workspace(parsed) = parsed else {
        panic!("{op:?} isn't a Workspace op");
    };
    super::run(shared, origin, parsed).await
}

/// Opens a daemon with no Harness and no file watching, its places under
/// `top`, so opening `top` again restarts it.
///
/// # Arguments
///
/// * `top` - the folder the daemon's places go under.
///
/// # Returns
///
/// The daemon's state.
///
/// # Panics
///
/// When the daemon can't be opened.
pub(crate) fn open_harnessless(top: &Path) -> Arc<Shared> {
    Shared::open(Config {
        harnesses: false,
        ..Config::new(Places::under(&top.join("dirs"))).without_file_watching()
    })
    .unwrap()
}

/// Returns the control status carried by `reply`, or a failure label.
fn status(reply: &Reply) -> &str {
    reply
        .as_ref()
        .ok()
        .and_then(|answer| answer["status"].as_str())
        .unwrap_or("not ok")
}

/// Installs `accounts` in `shared` through the seam and returns their write-recording double.
fn connect(shared: &Shared, accounts: Vec<Account>) -> Arc<Double> {
    let double = Arc::new(Double {
        accounts,
        ..Double::default()
    });
    shared
        .control
        .policy
        .workspace
        .linear
        .connect(Arc::clone(&double) as Arc<dyn crate::integrations::tracker::TrackerAccounts>);
    double
}

#[tokio::test]
async fn linear_says_it_isnt_connected_until_an_account_is() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::OFF);
    let reply = run(&fixture.shared, &origin, Op::LinearListIssues, json!({})).await;
    assert_eq!(status(&reply), "not-connected");
    let linked = run(&fixture.shared, &origin, Op::GetLinkedIssue, json!({})).await;
    assert_eq!(linked.ok(), Some(json!({"issue": null})));
}

/// Requires each caller to list before creating, even when another caller already populated the team's cache.
#[tokio::test]
async fn a_new_issue_needs_a_prior_list_by_the_same_caller() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let double = connect(shared, vec![Double::account("acme", "eng", &["ENG-1"])]);
    let caller_a = fixture.root(SessionModes::OFF);
    let caller_b = fixture.root(SessionModes::OFF);
    assert_ne!(caller_a.session(), caller_b.session());
    let listed = run(shared, &caller_a, Op::LinearListIssues, json!({})).await;
    assert_eq!(status(&listed), "ok");
    assert_eq!(listed.unwrap()["issues"][0]["teamId"], "eng");
    let metadata = run(shared, &caller_a, Op::LinearGetMetadata, json!({})).await;
    assert_eq!(status(&metadata), "ok");
    let request = json!({"teamId":"eng", "title":"A new thing", "stateId":"eng-backlog"});
    let refused = run(shared, &caller_b, Op::LinearCreateIssue, request.clone()).await;
    assert_eq!(status(&refused), "refused", "{refused:?}");
    assert!(double.writes.lock().unwrap().is_empty());
    let listed = run(shared, &caller_b, Op::LinearListIssues, json!({})).await;
    assert_eq!(status(&listed), "ok");
    let created = run(shared, &caller_b, Op::LinearCreateIssue, request).await;
    assert_eq!(status(&created), "ok", "{created:?}");
    assert_eq!(
        *double.writes.lock().unwrap(),
        vec![("create".to_owned(), "acme".to_owned(), "eng".to_owned())]
    );
}

/// Refuses unknown containers, mismatched accounts and initial states that are not open.
#[tokio::test]
async fn a_new_issue_needs_a_known_team_matching_account_and_open_state() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let double = connect(shared, vec![Double::account("acme", "eng", &["ENG-1"])]);
    let origin = fixture.root(SessionModes::OFF);
    let create = |state: Option<&str>| {
        let mut new = json!({"teamId": "eng", "title": "A new thing"});
        if let Some(state) = state {
            new["stateId"] = json!(state);
        }
        new
    };

    let listed = run(shared, &origin, Op::LinearListIssues, json!({})).await;
    assert_eq!(status(&listed), "ok");
    assert!(
        listed.as_ref().unwrap()["issues"][0]
            .get("description")
            .is_none()
    );
    let _metadata = run(shared, &origin, Op::LinearGetMetadata, json!({})).await;
    let started = run(
        shared,
        &origin,
        Op::LinearCreateIssue,
        create(Some("eng-in-progress")),
    )
    .await;
    assert_eq!(status(&started), "refused");
    let unknown = run(
        shared,
        &origin,
        Op::LinearCreateIssue,
        create(Some("nowhere")),
    )
    .await;
    assert_eq!(status(&unknown), "refused");
    let wrong_team = json!({"teamId": "ops", "title": "x"});
    assert_eq!(
        status(&run(shared, &origin, Op::LinearCreateIssue, wrong_team).await),
        "refused"
    );
    let mismatch = json!({"teamId": "eng", "title": "x", "accountId": "other"});
    assert_eq!(
        status(&run(shared, &origin, Op::LinearCreateIssue, mismatch).await),
        "refused"
    );
    assert_eq!(double.writes.lock().unwrap().len(), 0, "nothing was filed");

    let filed = run(
        shared,
        &origin,
        Op::LinearCreateIssue,
        create(Some("eng-backlog")),
    )
    .await;
    assert_eq!(status(&filed), "ok", "{filed:?}");
    assert_eq!(double.writes.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn an_issue_is_never_closed_and_an_unknown_state_fails_closed() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let double = connect(shared, vec![Double::account("acme", "eng", &["ENG-1"])]);
    let origin = fixture.root(SessionModes::OFF);
    let update = |state: &str| json!({"issueId": "ENG-1", "stateId": state, "title": "Renamed"});

    let done = run(shared, &origin, Op::LinearUpdateIssue, update("eng-done")).await;
    assert_eq!(status(&done), "refused");
    let open = done.unwrap()["states"].as_array().unwrap().len();
    assert_eq!(open, 4, "the team's states that don't close it");
    let canceled = run(
        shared,
        &origin,
        Op::LinearUpdateIssue,
        update("eng-canceled"),
    )
    .await;
    assert_eq!(status(&canceled), "refused");
    let untyped = run(
        shared,
        &origin,
        Op::LinearUpdateIssue,
        update("eng-mystery"),
    )
    .await;
    assert_eq!(status(&untyped), "refused");
    let unknown = run(shared, &origin, Op::LinearUpdateIssue, update("gone")).await;
    assert_eq!(status(&unknown), "refused");
    assert_eq!(double.writes.lock().unwrap().len(), 0, "not even the title");

    let review = run(
        shared,
        &origin,
        Op::LinearUpdateIssue,
        update("eng-in-review"),
    )
    .await;
    assert_eq!(status(&review), "ok", "{review:?}");
}

/// Writes exactly once to the named account, covering both the first and second connected accounts.
#[tokio::test]
async fn a_new_issue_for_a_team_two_accounts_see_is_refused_until_one_is_named() {
    for selected in ["personal", "work"] {
        let fixture = Fixture::new().await;
        let shared = &fixture.shared;
        let double = connect(
            shared,
            vec![
                Double::account("personal", "eng", &["ENG-1"]),
                Double::account("work", "eng", &["ENG-2"]),
            ],
        );
        let origin = fixture.root(SessionModes::OFF);
        let _listed = run(shared, &origin, Op::LinearListIssues, json!({})).await;
        let _metadata = run(shared, &origin, Op::LinearGetMetadata, json!({})).await;

        let unnamed = json!({"teamId": "eng", "title": "x"});
        let ambiguous = run(shared, &origin, Op::LinearCreateIssue, unnamed).await;
        assert_eq!(status(&ambiguous), "refused", "{ambiguous:?}");
        assert_eq!(double.writes.lock().unwrap().len(), 0, "nothing was filed");

        let named = json!({"teamId": "eng", "title": "x", "accountId": selected});
        let filed = run(shared, &origin, Op::LinearCreateIssue, named).await;
        assert_eq!(status(&filed), "ok", "{filed:?}");
        assert_eq!(
            *double.writes.lock().unwrap(),
            vec![("create".to_owned(), selected.to_owned(), "eng".to_owned())]
        );
    }
}

#[tokio::test]
async fn an_account_signed_out_since_the_team_was_seen_is_not_one_to_choose() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    connect(
        shared,
        vec![
            Double::account("personal", "eng", &["ENG-1"]),
            Double::account("work", "eng", &["ENG-2"]),
        ],
    );
    let origin = fixture.root(SessionModes::OFF);
    let _listed = run(shared, &origin, Op::LinearListIssues, json!({})).await;
    let _metadata = run(shared, &origin, Op::LinearGetMetadata, json!({})).await;
    // "personal" signs out; the team's cached accounts still hold it.
    let double = connect(shared, vec![Double::account("work", "eng", &["ENG-2"])]);

    let unnamed = json!({"teamId": "eng", "title": "x"});
    let filed = run(shared, &origin, Op::LinearCreateIssue, unnamed).await;

    assert_eq!(status(&filed), "ok", "{filed:?}");
    assert_eq!(double.writes.lock().unwrap()[0].1, "work");
}

#[tokio::test]
async fn an_issue_in_two_accounts_is_refused_until_one_is_named() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    connect(
        shared,
        vec![
            Double::account("acme", "eng", &["ENG-1"]),
            Double::account("other", "eng2", &["ENG-1"]),
        ],
    );
    let origin = fixture.root(SessionModes::OFF);

    let ambiguous = run(
        shared,
        &origin,
        Op::LinearGetIssue,
        json!({"issueId": "ENG-1"}),
    )
    .await;
    assert_eq!(status(&ambiguous), "refused");
    assert_eq!(ambiguous.unwrap()["accounts"], json!(["acme", "other"]));
    let named = json!({"issueId": "ENG-1", "accountId": "other"});
    let found = run(shared, &origin, Op::LinearGetIssue, named).await;
    assert_eq!(status(&found), "ok");
    assert_eq!(found.unwrap()["issue"]["accountId"], "other");
    let comment = json!({"issueId": "ENG-1", "commentBody": "Looked into it."});
    assert_eq!(
        status(&run(shared, &origin, Op::LinearCreateComment, comment).await),
        "refused"
    );
}

#[tokio::test]
async fn an_issue_whose_comments_overflow_the_payload_keeps_its_newest() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let mut acme = Double::account("acme", "eng", &["ENG-1"]);
    let comment = |n: usize, body: String| super::trackers::IssueComment {
        id: format!("c-{n}"),
        body,
        author: None,
        created_at: format!("2026-11-0{n}T09:00:00Z"),
    };
    // Old comments past the whole payload, then a short newest one.
    acme.issues[0].comments = (1..=4)
        .map(|n| comment(n, "x".repeat(10_000)))
        .chain([comment(5, "latest".to_owned())])
        .collect();
    connect(shared, vec![acme]);
    let origin = fixture.root(SessionModes::OFF);

    let read = run(
        shared,
        &origin,
        Op::LinearGetIssue,
        json!({"issueId": "ENG-1"}),
    )
    .await
    .unwrap();

    let kept = read["issue"]["comments"].as_array().unwrap();
    assert_eq!(kept.last().unwrap()["body"], "latest", "{read}");
    assert!(read["omittedComments"].as_u64().unwrap() >= 1);
}

#[tokio::test]
async fn a_tab_whose_path_leads_out_of_the_workspace_is_refused() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::OFF);
    #[cfg(unix)]
    std::os::unix::fs::symlink(fixture.temp.path(), fixture.worktree.join("out")).unwrap();

    let escaped = run(
        &fixture.shared,
        &origin,
        Op::OpenTab,
        json!({"variant": "file", "filePath": "out/repo/README.md"}),
    )
    .await;
    assert!(
        matches!(&escaped, Err(envelope) if envelope.code == ensemblr_control::Code::InvalidArgs),
        "{escaped:?}"
    );
    let lexical = args::parse(
        Op::OpenTab,
        json!({"variant": "diff", "filePath": "../repo/README.md"}),
    );
    assert!(lexical.is_err());

    let mut app = fixture.app();
    let opened = run(
        &fixture.shared,
        &origin,
        Op::OpenTab,
        json!({"variant": "file", "filePath": "README.md"}),
    )
    .await
    .unwrap();
    assert_eq!(opened["title"], "README.md");
    assert!(matches!(
        updates(&mut app).as_slice(),
        [ControlUpdate::Focus {
            target: FocusTarget::OpenView { .. },
            ..
        }]
    ));
}

/// Checks Board status changes and the readable name returned by the listing tool.
#[tokio::test]
async fn the_board_moves_and_reads_the_workspaces_column() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::OFF);
    let shared = &fixture.shared;

    let moved = run(
        shared,
        &origin,
        Op::SetWorkspaceStatus,
        json!({"status": "in-review"}),
    )
    .await
    .unwrap();
    assert_eq!(moved["status"], "in-review");
    let read = run(shared, &origin, Op::GetWorkspaceStatus, json!({}))
        .await
        .unwrap();
    assert_eq!(read["status"], "in-review");
    let listed = run(shared, &origin, Op::ListWorkspaces, json!({}))
        .await
        .unwrap();
    assert_eq!(listed["workspaces"][0]["name"], "Control tests");
    let elsewhere = json!({"workspaceId": "0190f0e2-6c1e-7b1a-9f00-0000000000ff"});
    let missing = run(shared, &origin, Op::GetWorkspaceStatus, elsewhere).await;
    assert!(matches!(missing, Err(envelope) if envelope.code == ensemblr_control::Code::NotFound));
}

#[tokio::test]
async fn a_focus_request_reaches_every_app_and_says_when_none_is_open() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::OFF);
    let shared = &fixture.shared;

    let alone = run(shared, &origin, Op::FocusPanel, json!({"panel": "changes"}))
        .await
        .unwrap();
    assert_eq!(alone["focused"], false);
    assert!(alone["note"].is_string());

    let mut app = fixture.app();
    let shown = run(shared, &origin, Op::FocusPanel, json!({"panel": "checks"}))
        .await
        .unwrap();
    assert_eq!(shown, json!({"focused": true}));
    assert_eq!(
        updates(&mut app),
        [ControlUpdate::Focus {
            workspace: fixture.workspace,
            target: FocusTarget::Panel {
                panel: FocusPanel::Checks
            }
        }]
    );
    let Some(session) = origin.session() else {
        panic!("a Session");
    };
    let tab = json!({"chatTabId": session.to_string()});
    assert_eq!(
        run(shared, &origin, Op::FocusTab, tab).await.unwrap(),
        json!({"focused": true})
    );
    let unknown = json!({"chatTabId": "0190f0e2-6c1e-7b1a-9f00-0000000000ff"});
    assert!(run(shared, &origin, Op::FocusTab, unknown).await.is_err());
}

#[tokio::test]
async fn the_concierge_brings_a_linked_projects_tab_forward() {
    let fixture = Fixture::new().await;
    let session = fixture.session(Lineage::ROOT, SessionModes::OFF);
    let project = fixture.shared.state.records().workspaces[&fixture.workspace]
        .workspace
        .project;
    let task = Origin {
        kind: OriginKind::Concierge {
            task: "task-1".to_owned(),
            title: "Plan".to_owned(),
            lease: LeaseId::from_bytes([1; 16]),
            projects: vec![project],
        },
        workspace: None,
        lineage: Lineage::ROOT,
        has_chat_tab: false,
        spelling: Spelling::Mcp,
    };
    let tab = args::parse(Op::FocusTab, json!({"chatTabId": session.to_string()})).unwrap();
    let mut app = fixture.app();

    let reply = dispatcher(&fixture.shared).call(Arc::new(task), tab).await;

    assert_eq!(reply.unwrap(), json!({"focused": true}));
    assert_eq!(
        updates(&mut app),
        [ControlUpdate::Focus {
            workspace: fixture.workspace,
            target: FocusTarget::Tab { session }
        }]
    );
}

#[tokio::test]
async fn a_settings_patch_saves_what_it_may_and_refuses_the_users_keys() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::OFF);
    let shared = &fixture.shared;

    let read = run(shared, &origin, Op::GetAppSettings, json!({}))
        .await
        .unwrap();
    assert!(read["git"].is_object(), "{read}");
    let saved = run(
        shared,
        &origin,
        Op::UpdateAppSettings,
        json!({"git": {"setUpstreamOnPush": false}}),
    )
    .await
    .unwrap();
    assert_eq!(saved["git"]["setUpstreamOnPush"], false);
    for invalid in [
        json!({"git": {"glow": true}}),
        json!({"general": {"desktopNotifications": "yes"}}),
        json!({"appearance": {"theme": "ultraviolet"}}),
        json!({"providers": {"piReadOnlyTools": []}}),
    ] {
        let refused = run(shared, &origin, Op::UpdateAppSettings, invalid.clone()).await;
        assert!(
            matches!(&refused, Err(envelope) if envelope.code == ensemblr_control::Code::InvalidArgs),
            "{invalid}: {refused:?}"
        );
    }
}

#[tokio::test]
async fn the_gate_check_gives_the_permission_paths_verdict() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let terminal = fixture.terminal();
    let read = json!({"tool": "Read"});
    let answer = run(shared, &terminal, Op::CheckPlanModeTool, read)
        .await
        .unwrap();
    assert_eq!(answer["allowed"], true);
    let plan = json!({"tool": "EnterPlanMode"});
    let refused = run(shared, &terminal, Op::CheckPlanModeTool, plan)
        .await
        .unwrap();
    assert_eq!(refused["allowed"], false);
    // A Session the gate's snapshot doesn't hold fails closed.
    let origin = fixture.root(SessionModes::OFF);
    let unheld = run(
        shared,
        &origin,
        Op::CheckPlanModeTool,
        json!({"tool": "Read"}),
    )
    .await
    .unwrap();
    assert_eq!(unheld["allowed"], false);
}

/// Refuses a terminal state in one account when another account reuses its id for an open state.
#[tokio::test]
async fn tracker_state_classification_stays_with_its_account() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::OFF);
    let first = Double::account("acme", "eng", &["ENG-1"]);
    let states = first
        .metadata
        .states
        .into_iter()
        .map(|state| {
            if state.id == "eng-todo" {
                super::trackers::WorkflowState {
                    kind: Some("completed".to_owned()),
                    ..state
                }
            } else {
                state
            }
        })
        .collect();
    let first = Account {
        metadata: super::trackers::Metadata {
            states,
            ..first.metadata
        },
        ..first
    };
    let double = connect(
        &fixture.shared,
        vec![first, Double::account("bolt", "eng", &["ENG-2"])],
    );
    let metadata = run(&fixture.shared, &origin, Op::LinearGetMetadata, json!({})).await;
    assert_eq!(status(&metadata), "ok");
    let reply = run(
        &fixture.shared,
        &origin,
        Op::LinearUpdateIssue,
        json!({"accountId":"acme", "issueId":"ENG-1", "stateId":"eng-todo"}),
    )
    .await;
    assert_eq!(status(&reply), "refused");
    let suggestions = reply.unwrap()["states"].as_array().unwrap().clone();
    assert!(
        suggestions
            .iter()
            .all(|state| state["id"] != "eng-todo" && state["id"] != "eng-mystery")
    );
    assert_eq!(suggestions.len(), 3);
    assert!(double.writes.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_state_deleted_in_the_tracker_is_not_suggested_again() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let origin = fixture.root(SessionModes::OFF);
    let account = Double::account("acme", "eng", &["ENG-1"]);
    connect(shared, vec![account.clone()]);
    let metadata = run(shared, &origin, Op::LinearGetMetadata, json!({})).await;
    assert_eq!(status(&metadata), "ok");
    let mut pruned = account;
    pruned
        .metadata
        .states
        .retain(|state| state.id != "eng-backlog");
    connect(shared, vec![pruned]);

    let refused = run(
        shared,
        &origin,
        Op::LinearUpdateIssue,
        json!({"issueId": "ENG-1", "stateId": "eng-done"}),
    )
    .await;

    let suggested = refused.unwrap()["states"].as_array().unwrap().clone();
    assert!(suggested.iter().all(|state| state["id"] != "eng-backlog"));
    assert_eq!(suggested.len(), 3);
}

/// Distinguishes an empty connected seam from an empty backlog through the public control operation.
#[tokio::test]
async fn tracker_double_with_no_accounts_is_not_connected() {
    let fixture = Fixture::new().await;
    connect(&fixture.shared, Vec::new());
    let origin = fixture.root(SessionModes::OFF);
    let reply = run(&fixture.shared, &origin, Op::LinearListIssues, json!({})).await;
    assert_eq!(status(&reply), "not-connected");
}

/// Reports a missing issue through the connected seam without attempting a write.
#[tokio::test]
async fn tracker_double_with_a_missing_issue_is_not_found() {
    let fixture = Fixture::new().await;
    let double = connect(&fixture.shared, vec![Double::account("acme", "eng", &[])]);
    let origin = fixture.root(SessionModes::OFF);
    let reply = run(
        &fixture.shared,
        &origin,
        Op::LinearCreateComment,
        json!({"issueId":"ENG-404", "commentBody":"Missing"}),
    )
    .await;
    assert_eq!(status(&reply), "not-found");
    assert!(double.writes.lock().unwrap().is_empty());
}

/// Reports a provider failure through the seam without disguising it as a missing issue.
#[tokio::test]
async fn tracker_double_with_a_provider_error_is_failed() {
    let fixture = Fixture::new().await;
    let double = Arc::new(Double {
        accounts: vec![Double::account("acme", "eng", &["ENG-1"])],
        issue_failure: true,
        ..Double::default()
    });
    fixture
        .shared
        .control
        .policy
        .workspace
        .linear
        .connect(double.clone());
    let origin = fixture.root(SessionModes::OFF);
    let reply = run(
        &fixture.shared,
        &origin,
        Op::LinearCreateComment,
        json!({"issueId":"ENG-1", "commentBody":"Unavailable"}),
    )
    .await;
    assert_eq!(status(&reply), "failed");
    assert!(double.writes.lock().unwrap().is_empty());
}

#[tokio::test]
async fn kaneo_shares_list_first_and_terminal_guards_with_organization_isolation() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let origin = fixture.root(SessionModes::OFF);
    let double = Arc::new(Double {
        kaneo: true,
        accounts: vec![Double::account("org", "project", &["1"])],
        ..Double::default()
    });
    shared
        .control
        .policy
        .workspace
        .kaneo
        .connect(double.clone());
    let create = json!({"organization":"org", "teamId":"project", "title":"new"});
    assert_eq!(
        status(&run(shared, &origin, Op::KaneoCreateIssue, create.clone()).await),
        "refused"
    );
    assert_eq!(
        status(
            &run(
                shared,
                &origin,
                Op::KaneoListIssues,
                json!({"organization":"wrong"})
            )
            .await
        ),
        "not-found"
    );
    assert_eq!(
        status(
            &run(
                shared,
                &origin,
                Op::KaneoListIssues,
                json!({"organization":"org"})
            )
            .await
        ),
        "ok"
    );
    assert_eq!(
        status(&run(shared, &origin, Op::KaneoCreateIssue, create).await),
        "ok"
    );
    for state in ["project-done", "project-canceled", "project-mystery"] {
        let update =
            json!({"organization":"org", "issueId":"1", "stateId":state, "title":"must not apply"});
        assert_eq!(
            status(&run(shared, &origin, Op::KaneoUpdateIssue, update).await),
            "refused"
        );
    }
    assert_eq!(double.writes.lock().unwrap().len(), 1);
    assert_eq!(
        status(
            &run(
                shared,
                &origin,
                Op::KaneoGetIssue,
                json!({"organization":"org", "issueId":"1"})
            )
            .await
        ),
        "ok"
    );
    assert_eq!(
        status(
            &run(
                shared,
                &origin,
                Op::KaneoCreateComment,
                json!({"organization":"org", "issueId":"1", "commentBody":"work done"})
            )
            .await
        ),
        "ok"
    );
}

#[tokio::test]
async fn kaneo_distinguishes_unconnected_missing_and_failed_reads() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let origin = fixture.root(SessionModes::OFF);
    let request = json!({"organization":"org", "issueId":"1"});
    assert_eq!(
        status(&run(shared, &origin, Op::KaneoGetIssue, request.clone()).await),
        "not-connected"
    );
    let double = Arc::new(Double {
        kaneo: true,
        issue_failure: true,
        accounts: vec![Double::account("org", "project", &["1"])],
        ..Double::default()
    });
    shared.control.policy.workspace.kaneo.connect(double);
    assert_eq!(
        status(&run(shared, &origin, Op::KaneoGetIssue, request).await),
        "failed"
    );
    assert_eq!(
        status(
            &run(
                shared,
                &origin,
                Op::KaneoGetIssue,
                json!({"organization":"other", "issueId":"1"})
            )
            .await
        ),
        "not-found"
    );
}

/// Verifies a real Kaneo refusal names the caller's Kaneo metadata tool in both spellings.
#[tokio::test]
async fn kaneo_refusals_use_spelled_kaneo_tools() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    shared
        .control
        .policy
        .workspace
        .kaneo
        .connect(Arc::new(Double {
            kaneo: true,
            accounts: vec![Double::account("org", "project", &["1"])],
            ..Double::default()
        }));
    for spelling in [Spelling::Mcp, Spelling::Bare] {
        let origin = Origin {
            spelling,
            ..fixture.root(SessionModes::OFF)
        };
        let reply = run(
            shared,
            &origin,
            Op::KaneoUpdateIssue,
            json!({"organization":"org","issueId":"1","stateId":"missing"}),
        )
        .await
        .unwrap();
        assert_eq!(reply["status"], "refused");
        let message = reply["message"].as_str().unwrap();
        assert!(
            message.contains(&spelling.tool("kaneo_get_metadata")),
            "{message}"
        );
        assert!(
            !message.contains(&spelling.tool("linear_get_metadata")),
            "{message}"
        );
        let create = run(
            shared,
            &origin,
            Op::KaneoCreateIssue,
            json!({"organization":"org","teamId":"project","title":"Needs a list"}),
        )
        .await
        .unwrap();
        assert_eq!(create["status"], "refused");
        let message = create["message"].as_str().unwrap();
        assert!(
            message.contains(&spelling.tool("kaneo_list_issues")),
            "{message}"
        );
        assert!(
            !message.contains(&spelling.tool("linear_list_issues")),
            "{message}"
        );
    }
}
