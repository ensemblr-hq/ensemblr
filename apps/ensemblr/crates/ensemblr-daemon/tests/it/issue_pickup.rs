//! Issue pickup from end to end (ADR 0275): a due run asks each tracker for
//! the ready issues and starts a Workspace and an AFK Session for each.

mod batch;
mod handover;
mod names;
mod picks;
mod repository;
mod rig;
mod scopes;

use ensemblr_client::{SessionState, SourceRequest};
use ensemblr_core::integrations::{IssueSource, TrackerKey};
use ensemblr_kaneo::fake::FakeKaneo;
use ensemblr_linear::fake::Failure as LinearFailure;
use ensemblr_protocol::{
    LeftOutReason, PickedUp, PickedUpState, PickupNotice, PickupReport, RunOutcome, SecretValue,
    SessionView,
};
use serde_json::{Value, json};

use rig::{Rig, block, linear_issue, report};

/// The prompt most blocks give.
const PROMPT: &str = "Work on this";

/// A GitHub issue of `octocat/demo` as `gh issue list` prints it, labelled
/// `label`.
fn github_issue(number: u64, label: &str) -> Value {
    json!({
        "number": number,
        "id": format!("I_{number}"),
        "title": format!("Issue {number}"),
        "url": format!("https://github.com/octocat/demo/issues/{number}"),
        "labels": [{"name": label}],
        "updatedAt": "2026-10-20T00:00:00Z",
        "author": {"login": "octocat"},
        "assignees": [{"login": "octocat"}],
    })
}

/// Makes the fake `gh` list `issues` and answer for each of them.
fn on_github(rig: &Rig, issues: &[Value]) {
    for issue in issues {
        rig.fixture.issue(
            issue["number"].as_u64().unwrap_or_default(),
            issue["title"].as_str().unwrap_or_default(),
        );
    }
    std::fs::write(
        rig.fixture.gh.join("issues-octocat-demo.json"),
        Value::from(issues.to_vec()).to_string(),
    )
    .unwrap_or_else(|error| panic!("couldn't write the issue list: {error}"));
}

/// The one issue `report` started, which it must say it started.
fn only(report: &PickupReport) -> &PickedUp {
    assert_eq!(report.started.len(), 1, "{report:#?}");
    assert_eq!(report.started[0].state, PickedUpState::Started);
    &report.started[0]
}

/// The text of the first message of `view`.
fn first_prompt(view: &SessionView) -> Option<&str> {
    view.entries.iter().find_map(|entry| match &entry.kind {
        ensemblr_core::timeline::EntryKind::UserPrompt { text, .. } => Some(text.as_str()),
        _ => None,
    })
}

/// Checks that `report` started one Workspace, recorded as made from
/// `tracker`'s issue, and one AFK root Session named `tab`, whose first message
/// is the prompt and a chip named `tab`, sent as a link to `url`.
async fn assert_one_pickup(
    rig: &Rig,
    report: &PickupReport,
    (tab, url): (&str, &str),
    tracker: &Value,
) {
    let picked = only(report);
    assert_eq!(picked.issue.identifier, tab);
    let workspaces = rig.workspaces(rig.project).await;
    assert_eq!(workspaces.len(), 1, "{workspaces:#?}");
    assert_eq!(workspaces[0].id, picked.workspace);
    assert_eq!(rig.made_from(picked.workspace).await, *tracker);
    let view = rig.finished(picked).await;
    let summary = &view.summary;
    assert_eq!(summary.workspace, picked.workspace);
    assert_eq!(summary.name.as_deref(), Some(tab));
    assert!(summary.modes.afk, "{summary:#?}");
    assert_eq!((summary.parent, summary.depth), (None, 0));
    assert!(
        summary.started_by_automation.is_some_and(|by| by.pickup),
        "{summary:#?}"
    );
    let shown = format!("{PROMPT} {tab}");
    assert_eq!(first_prompt(&view), Some(shown.as_str()));
    let sent = rig.sent(picked.session);
    let message = format!("{PROMPT} <attached_link url=\"{url}\"");
    assert!(sent.contains(&message), "{sent}");
    assert_eq!(sent.matches("<attached_link").count(), 1, "{sent}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_labelled_github_issue_is_picked_up() {
    let rig = Rig::new("pickup-done", &block("work", "ready", PROMPT)).await;
    on_github(&rig, &[github_issue(42, "ready")]);
    rig.enable(rig.project, "work").await;

    let report = rig.pick("work").await;

    assert_one_pickup(
        &rig,
        &report,
        ("#42", "https://github.com/octocat/demo/issues/42"),
        &json!({"kind": "github", "number": 42, "id": "I_42"}),
    )
    .await;
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_labelled_gitlab_work_item_is_picked_up_once() {
    let rig = Rig::gitlab("pickup-done", &block("work", "ready", PROMPT)).await;
    let url = "https://gitlab.com/group/repo/-/work_items/3";
    let issue = json!({
        "id": 9001, "iid": 3, "title": "Fix it", "web_url": url, "labels": ["ready"],
        "state": "opened", "description": "", "assignees": [],
        "updated_at": "2026-12-01T00:00:00Z", "author": {"username": "bob"},
    });
    rig.fixture.gitlab_get("user", r#"{"username":"bob"}"#);
    let project = r#"{"id":5,"issues_enabled":true,"path_with_namespace":"group/repo"}"#;
    rig.fixture.gitlab_get("projects/group%2Frepo", project);
    rig.fixture
        .gitlab_get("projects/5/labels", r#"[{"name":"ready"}]"#);
    rig.fixture
        .gitlab_get("projects/5/issues", &json!([issue]).to_string());
    rig.enable(rig.project, "work").await;

    let report = rig.pick("work").await;
    let tracker = json!({"kind": "gitlab", "iid": 3, "id": "9001"});
    assert_one_pickup(&rig, &report, ("#3", url), &tracker).await;

    let again = rig.pick("work").await;
    assert!(again.started.is_empty(), "{again:#?}");
    assert_taken(&again, only(&report));
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_gitlab_label_past_the_first_page_and_only_its_issues_are_found() {
    let rig = Rig::gitlab("pickup-done", &block("work", "ready", PROMPT)).await;
    let project = json!({"id": 5, "issues_enabled": true, "path_with_namespace": "group/repo"});
    rig.fixture
        .gitlab_get("projects/group%2Frepo", &project.to_string());
    let holding: Vec<Value> = (0..100)
        .map(|at| json!({ "name": format!("ready-{at}") }))
        .collect();
    rig.fixture
        .gitlab_get("projects/5/labels", &Value::from(holding).to_string());
    rig.fixture
        .gitlab_get("projects/5/labels.page2", r#"[{"name":"Ready"}]"#);
    let issue = |iid: u64, label: &str| {
        json!({
            "id": 9000 + iid, "iid": iid, "title": "Fix it", "labels": [label],
            "web_url": format!("https://gitlab.com/group/repo/-/issues/{iid}"),
            "updated_at": "2026-12-01T00:00:00Z",
        })
    };
    let issues = json!([issue(1, "Ready"), issue(2, "other")]);
    rig.fixture
        .gitlab_get("projects/5/issues", &issues.to_string());
    rig.enable(rig.project, "work").await;

    let report = rig.pick("work").await;

    assert_eq!(only(&report).issue.identifier, "#1", "{report:#?}");
    assert_eq!(report.left_out, []);
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_gitlab_forks_issues_and_labels_come_from_one_project() {
    for (upstream, id, marker) in [(false, 5, "fork"), (true, 7, "parent")] {
        let settings =
            block("work", marker, PROMPT) + &format!("[git]\nshow_upstream_issues = {upstream}\n");
        let rig = Rig::gitlab("pickup-done", &settings).await;
        let fork = json!({"id": 5, "issues_enabled": true, "path_with_namespace": "group/repo",
            "forked_from_project": {"id": 7}});
        let parent = json!({"id": 7, "issues_enabled": true, "path_with_namespace": "main/repo"});
        rig.fixture
            .gitlab_get("projects/group%2Frepo", &fork.to_string());
        rig.fixture.gitlab_get("projects/7", &parent.to_string());
        for (key, name) in [("5", "fork"), ("group%2Frepo", "fork"), ("7", "parent")] {
            let labels = json!([{ "name": name }]).to_string();
            rig.fixture
                .gitlab_get(&format!("projects/{key}/labels"), &labels);
        }
        let issue = json!({
            "id": 9001, "iid": 3, "title": "Fix it", "labels": [marker],
            "web_url": "https://gitlab.com/any/repo/-/issues/3",
            "updated_at": "2026-12-01T00:00:00Z",
        });
        rig.fixture.gitlab_get(
            &format!("projects/{id}/issues"),
            &json!([issue]).to_string(),
        );
        rig.enable(rig.project, "work").await;

        let report = rig.pick("work").await;

        assert_eq!(only(&report).issue.identifier, "#3", "{report:#?}");
        let labels = rig
            .client
            .automation_forge_labels(rig.project)
            .await
            .unwrap_or_else(|error| panic!("no labels: {error}"));
        assert_eq!(labels.names, [marker]);
        rig.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linear_issue_in_the_ready_status_is_picked_up() {
    let settings = block("work", "Ready", PROMPT) + "[linear]\nteams = [\"ENG\"]\n";
    let rig = Rig::new("pickup-done", &settings).await;
    rig.connect_linear(vec![linear_issue(1, "Ready", None)])
        .await;
    rig.enable(rig.project, "work").await;

    let report = rig.pick("work").await;

    let url = only(&report).issue.url.clone();
    let cut = url
        .split_once("/issue/ENG-1")
        .map(|(start, _)| format!("{start}/issue/ENG-1"))
        .unwrap_or_default();
    let tracker = json!({"kind": "linear", "organization": "org-a", "issue": "a-1",
        "identifier": "ENG-1", "team": "team-a"});
    assert_one_pickup(&rig, &report, ("ENG-1", &cut), &tracker).await;
    let sent = rig.sent(only(&report).session);
    assert!(!sent.contains(&format!("{cut}/")), "{sent}");
    rig.shutdown().await;
}

/// A fake Kaneo with one project, `KAN`, whose `Ready` column holds one task.
async fn kaneo() -> FakeKaneo {
    let fake = FakeKaneo::start()
        .await
        .unwrap_or_else(|error| panic!("couldn't start the fake Kaneo: {error}"));
    fake.sign_in_to(
        json!({"id":"user","name":"User","email":"user@example.test","image":null,
        "role":null,"managedProfileFields":[]}),
    );
    fake.seed(ensemblr_kaneo::model::Organization {
        id: "org".into(),
        name: "Organization".into(),
        slug: "org".into(),
        logo: None,
        description: None,
        created_at: "2026-01-01".into(),
        role: None,
    });
    fake.set(
        "/project",
        json!([{"id":"project","workspaceId":"org","slug":"KAN","name":"Project",
            "createdAt":"2026-01-01","position":0,"lastTaskNumber":1}]),
    );
    fake.set(
        "/column/project",
        json!([{"id":"ready","projectId":"project","name":"Ready","slug":"ready","position":0,
            "isFinal":false,"createdAt":"x","updatedAt":"x"}]),
    );
    let task = json!({"id":"issue","projectId":"project","number":1,"title":"Fix the bug",
        "status":"ready","priority":"high","description":"Description",
        "createdAt":"2026-01-01","recurrence":null,"subtaskCounts":null,"labels":[],
        "externalLinks":[]});
    fake.set("/task/issue", task.clone());
    fake.set(
        "/task/tasks/project?page=1&limit=100&relatedPage=1",
        json!({
            "data": {"id":"project","name":"Project","slug":"KAN","workspaceId":"org",
                "columns":[{"id":"ready","slug":"ready","name":"Ready","isFinal":false,
                    "tasks":[task]}],
                "archivedTasks":[],"plannedTasks":[]},
            "pagination": {"total":1,"page":1,"pageSize":100,"totalPages":1,
                "relatedPage":1,"relatedPageSize":100,"relatedTotalPages":1},
        }),
    );
    fake
}

#[tokio::test(flavor = "multi_thread")]
async fn a_kaneo_task_in_the_ready_column_is_picked_up() {
    let settings = block("work", "Ready", PROMPT) + "[kaneo]\nprojects = [\"project\"]\n";
    let rig = Rig::new("pickup-done", &settings).await;
    let fake = kaneo().await;
    rig.client
        .kaneo_connect(
            fake.endpoints.web.clone(),
            None,
            SecretValue::new("fixture-value".into()),
        )
        .await
        .unwrap_or_else(|error| panic!("couldn't connect Kaneo: {error}"));
    rig.enable(rig.project, "work").await;

    let report = rig.pick("work").await;

    assert!(report.notices.is_empty(), "{report:#?}");
    let url = only(&report).issue.url.clone();
    let tracker = json!({"kind": "kaneo", "organization": "org", "issue": "issue",
        "key": "KAN-1", "project": "project"});
    assert_one_pickup(&rig, &report, ("KAN-1", &url), &tracker).await;

    fake.set(
        "/project",
        json!([{"id":"project","workspaceId":"org","slug":"NEW","name":"Project",
            "createdAt":"2026-01-01","position":0,"lastTaskNumber":1}]),
    );
    let renamed = rig.pick("work").await;
    assert_eq!(renamed.started, [], "{renamed:#?}");
    assert_eq!(renamed.left_out[0].issue.identifier, "NEW-1");
    let workspace = only(&report).workspace;
    assert_eq!(
        renamed.left_out[0].reason,
        LeftOutReason::Taken { workspace }
    );
    rig.shutdown().await;
}

/// Checks that `report` left `picked`'s issue out as held by its Workspace.
fn assert_taken(report: &PickupReport, picked: &PickedUp) {
    let workspace = picked.workspace;
    assert!(
        report.left_out.iter().any(|left| {
            left.issue.url == picked.issue.url && left.reason == LeftOutReason::Taken { workspace }
        }),
        "{report:#?}"
    );
}

/// Picks one GitHub issue up with a Session playing `script`, waits for
/// `state` to hold of it, and checks that only archiving its Workspace lets
/// the next tick start the issue again.
async fn held_until_archived(script: &str, state: fn(&SessionView) -> bool) {
    let rig = Rig::new(script, &block("work", "ready", PROMPT)).await;
    on_github(&rig, &[github_issue(42, "ready")]);
    rig.enable(rig.project, "work").await;
    let first = rig.pick("work").await;
    let picked = only(&first).clone();
    rig.follow(picked.session, state).await;

    let second = rig.pick("work").await;
    assert!(second.started.is_empty(), "{second:#?}");
    assert_taken(&second, &picked);
    assert_eq!(rig.workspaces(rig.project).await.len(), 1);

    rig.client
        .archive_workspace(picked.workspace)
        .await
        .unwrap_or_else(|error| panic!("couldn't archive: {error}"));
    let third = rig.pick("work").await;
    assert_ne!(only(&third).workspace, picked.workspace);
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_issue_whose_session_runs_is_not_started_again() {
    held_until_archived("pickup-long", |view| {
        view.summary.state == SessionState::Running
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_issue_whose_session_finished_is_not_started_again() {
    held_until_archived("pickup-done", |view| {
        view.summary.state == SessionState::Idle && first_prompt(view).is_some()
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_issue_whose_session_failed_is_not_started_again() {
    held_until_archived("pickup-crash", |view| {
        matches!(view.summary.state, SessionState::Failed { .. })
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_renamed_block_starts_none_of_its_failed_issues_again() {
    let rig = Rig::new("pickup-crash", &block("work", "ready", PROMPT)).await;
    on_github(&rig, &[github_issue(42, "ready")]);
    rig.enable(rig.project, "work").await;
    let first = rig.pick("work").await;
    let picked = only(&first).clone();
    rig.follow(picked.session, |view| {
        matches!(view.summary.state, SessionState::Failed { .. })
    })
    .await;
    rig.fixture.write_settings(&block("job", "Ready", PROMPT));
    rig.fixture.push_main("rename the block");
    rig.enable(rig.project, "job").await;

    let renamed = rig.run_now("job").await;

    assert!(renamed.started.is_empty(), "{renamed:#?}");
    assert_taken(&renamed, &picked);
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_issue_with_a_workspace_made_by_hand_waits_for_its_archive() {
    let rig = Rig::new("pickup-done", &block("work", "ready", PROMPT)).await;
    on_github(&rig, &[github_issue(42, "ready")]);
    rig.enable(rig.project, "work").await;
    let made = rig
        .by_hand(SourceRequest::Issue {
            repo: None,
            number: 42,
            assigned_ok: false,
            id: None,
        })
        .await;

    let held = rig.pick("work").await;
    assert!(held.started.is_empty(), "{held:#?}");
    assert_eq!(held.left_out.len(), 1, "{held:#?}");
    assert_eq!(
        held.left_out[0].reason,
        LeftOutReason::Taken { workspace: made.id }
    );

    rig.client
        .archive_workspace(made.id)
        .await
        .unwrap_or_else(|error| panic!("couldn't archive: {error}"));
    only(&rig.pick("work").await);
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_build_block_takes_over_from_triage_once_triage_is_idle() {
    let settings = block("triage", "Todo", "Triage this")
        + &block("build", "Build", "Build this")
        + "[linear]\nteams = [\"ENG\"]\n";
    let rig = Rig::new("pickup-long", &settings).await;
    rig.connect_linear(vec![linear_issue(1, "Todo", None)])
        .await;
    rig.enable(rig.project, "triage").await;
    rig.enable(rig.project, "build").await;

    let triage = only(&rig.run_now("triage").await).clone();
    assert_eq!(rig.run_now("build").await.started, []);
    rig.running(&triage).await;
    rig.linear
        .seed(rig::organization(vec![linear_issue(1, "Build", None)]));

    let held = rig.run_now("build").await;
    assert!(held.started.is_empty(), "{held:#?}");
    assert_taken(&held, &triage);

    rig.interrupt(&triage).await;
    let taken_over = rig.run_now("build").await;
    assert_ne!(only(&taken_over).workspace, triage.workspace);
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_limit_counts_across_blocks_and_a_finished_session_frees_a_place() {
    let settings = ["first", "second"]
        .map(|name| block(name, name, PROMPT).replace("prompt =", "max_active = 1\nprompt ="))
        .concat();
    let rig = Rig::new("pickup-long", &settings).await;
    on_github(&rig, &[github_issue(1, "first"), github_issue(2, "second")]);
    rig.enable(rig.project, "first").await;
    rig.enable(rig.project, "second").await;
    let over = |run: &PickupReport| {
        run.left_out
            .iter()
            .any(|left| left.reason == LeftOutReason::OverLimit)
    };

    let running = only(&rig.run_now("first").await).clone();
    let second = rig.run_now("second").await;
    assert!(second.started.is_empty() && over(&second), "{second:#?}");
    rig.running(&running).await;

    let full = rig.run_now("second").await;
    assert!(full.started.is_empty() && over(&full), "{full:#?}");

    rig.interrupt(&running).await;
    let freed = rig.run_now("second").await;
    assert_eq!(only(&freed).issue.identifier, "#2", "{freed:#?}");
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_blocks_of_one_interval_take_turns() {
    let settings = block("first", "first", PROMPT) + &block("second", "second", PROMPT);
    let rig = Rig::new("pickup-done", &settings).await;
    rig.enable(rig.project, "first").await;
    rig.enable(rig.project, "second").await;

    rig.pick("first").await;
    rig.pick("second").await;
    rig.pick("first").await;

    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_account_shared_by_projects_starts_nothing_without_a_scope() {
    let rig = Rig::new("pickup-done", &block("work", "Ready", PROMPT)).await;
    rig.connect_linear(vec![linear_issue(1, "Ready", None)])
        .await;
    let second = rig.second_project().await;
    rig.labels(&["Ready"]);
    rig.enable(rig.project, "work").await;
    rig.enable(second, "work").await;

    let runs = rig.tick(&[(rig.project, "work"), (second, "work")]).await;

    for run in runs {
        let report = report(run);
        assert!(report.started.is_empty(), "{report:#?}");
        assert_eq!(
            report.notices,
            [PickupNotice::NoScope {
                tracker: IssueSource::Linear
            }]
        );
    }
    assert_eq!(rig.workspaces(rig.project).await, []);
    assert_eq!(rig.workspaces(second).await, []);
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linear_project_narrows_a_shared_team() {
    let settings =
        block("work", "Ready", PROMPT) + "[linear]\nteams = [\"ENG\"]\nprojects = [\"Alpha\"]\n";
    let rig = Rig::new("pickup-done", &settings).await;
    rig.connect_linear(vec![
        linear_issue(1, "Ready", Some("Alpha")),
        linear_issue(2, "Ready", Some("Beta")),
        linear_issue(3, "Ready", None),
    ])
    .await;
    rig.enable(rig.project, "work").await;

    let report = rig.pick("work").await;

    assert_eq!(only(&report).issue.identifier, "ENG-1");
    assert!(report.left_out.is_empty(), "{report:#?}");
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_assigned_issue_and_a_dismissed_issue_are_picked_up() {
    let rig = Rig::new("pickup-done", &block("work", "ready", PROMPT)).await;
    on_github(&rig, &[github_issue(1, "ready"), github_issue(2, "ready")]);
    rig.client
        .dismiss_tracker_issue(TrackerKey::Github {
            repo: "octocat/demo".to_owned(),
            number: 2,
        })
        .await
        .unwrap_or_else(|error| panic!("couldn't dismiss: {error}"));
    rig.enable(rig.project, "work").await;

    let report = rig.pick("work").await;

    let mut started: Vec<&str> = report
        .started
        .iter()
        .map(|picked| picked.issue.identifier.as_str())
        .collect();
    started.sort_unstable();
    assert_eq!(started, ["#1", "#2"], "{report:#?}");
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn one_tracker_failing_leaves_the_others_issues_and_fails_the_run() {
    let settings = block("work", "ready", PROMPT) + "[linear]\nteams = [\"ENG\"]\n";
    let rig = Rig::new("pickup-done", &settings).await;
    on_github(&rig, &[github_issue(42, "ready")]);
    rig.connect_linear(vec![linear_issue(1, "ready", None)])
        .await;
    rig.enable(rig.project, "work").await;
    rig.linear.fail("org-a", LinearFailure::Http500);

    let run = rig.tick(&[(rig.project, "work")]).await.remove(0);

    assert_eq!(run.outcome, RunOutcome::Failed, "{run:#?}");
    let report = report(run);
    assert_eq!(only(&report).issue.identifier, "#42");
    assert!(
        report.notices.iter().any(|notice| matches!(
            notice,
            PickupNotice::Unread {
                tracker: IssueSource::Linear,
                ..
            }
        )),
        "{report:#?}"
    );
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_slash_command_prompt_stays_first_before_the_general_prompt() {
    let settings = block("work", "ready", "/triage now")
        + "[prompts]\ngeneral = \"Follow the house rules.\"\n";
    let rig = Rig::new("pickup-done", &settings).await;
    on_github(&rig, &[github_issue(42, "ready")]);
    rig.enable(rig.project, "work").await;

    let report = rig.pick("work").await;
    let picked = only(&report);
    rig.finished(picked).await;

    let sent = rig.sent(picked.session);
    let command = "/triage now https://github.com/octocat/demo/issues/42";
    assert!(sent.starts_with(command), "{sent}");
    let general = sent.find("Follow the house rules.");
    let attached = sent.find("<attached_link");
    assert!(general.is_some() && general < attached, "{sent}");
    rig.shutdown().await;
}
