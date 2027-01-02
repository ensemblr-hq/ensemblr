//! Making a Workspace from a Tracker issue, on this Machine and another.

use ensemblr_client::WorkspacesEvent;
use ensemblr_core::EnvironmentId;
use ensemblr_core::integrations::{KaneoOrganizationId, TrackerKey};
use gpui::AppContext as _;

use super::fold_created;
use crate::state::fake_daemon::retry::first_after_a_drop;

fn env(n: u128) -> EnvironmentId {
    EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
}

use crate::model::environment::ProjectAt;
use crate::model::workspaces::Everything;
use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
use crate::state::app::{AppState, Ask, Feed};

/// Checks that Backlog receives its snapshot after its first subscription drops.
#[test]
fn the_backlog_is_followed_when_its_first_subscription_is_dropped() {
    let first = first_after_a_drop(
        serde_json::json!({"ok": {
            "type": "integrations", "integrations": "trackers",
            "issues": [], "freshness": [],
        }}),
        |client, sender| super::follow_trackers(client, sender),
    );
    assert!(matches!(first, Some(super::Fed::Event(_))));
}

#[gpui::test]
fn a_created_workspace_of_another_environment_is_selected_under_that_environment(
    cx: &mut gpui::TestAppContext,
) {
    let (mine, theirs) = (env(1), env(2));
    let mut state = AppState::offline();
    state.fold(Feed::Event(WorkspacesEvent::Resubscribed {
        projects: vec![project(1, "mine")],
        workspaces: Vec::new(),
        sessions: Vec::new(),
        harnesses: Vec::new(),
    }));
    let state = state.with_own_environment(mine).with_ready_environment(
        theirs,
        "Studio",
        Everything {
            projects: vec![project(101, "remote")],
            ..Everything::default()
        },
    );
    let app = cx.new(|_| state);
    app.update(cx, |app, cx| {
        // The answer lands before the remote Environment's feed.
        fold_created(app, theirs, workspace(201, 101, "made"), cx);
        app.select(workspace_id(201), cx);
        assert_eq!(app.key(workspace_id(201)).env, theirs);
        assert!(
            app.store_for(mine)
                .is_some_and(|s| s.workspace(workspace_id(201)).is_none())
        );
    });
}

/// What [`create_on_studio`] leaves behind.
struct Asked {
    fake: crate::state::fake_daemon::FakeDaemon,
    app: gpui::Entity<AppState>,
    /// The Environments the app was told were last used.
    remembered: std::rc::Rc<std::cell::RefCell<Vec<ProjectAt>>>,
    answer: Result<ensemblr_core::WorkspaceId, String>,
}

/// Asks, on Studio's clone, for a Workspace of the Kaneo issue this
/// Machine read through account 2, while Studio holds the Kaneo accounts
/// `held`, lists nothing and makes Workspace 201 when asked. Returns what
/// the daemon was asked, the app, what it remembered and the answer.
fn create_on_studio(held: serde_json::Value, cx: &mut gpui::TestAppContext) -> Asked {
    create_on_studio_while(held, |_, _| {}, cx)
}

/// [`create_on_studio`], with `meanwhile` done to the app while Studio, which
/// holds an account, still resolves the issue's link.
fn create_on_studio_while(
    held: serde_json::Value,
    meanwhile: impl FnOnce(&gpui::Entity<AppState>, &mut gpui::TestAppContext),
    cx: &mut gpui::TestAppContext,
) -> Asked {
    use crate::state::fake_daemon::{FakeDaemon, done};
    use crate::ui::create_from::testing::kaneo_issue;
    use serde_json::json;

    FakeDaemon::allow(cx);
    let resolves = held != json!([]);
    let (release, resolving) = std::sync::mpsc::channel::<()>();
    let resolving = std::sync::Mutex::new(resolving);
    let fake = FakeDaemon::start(move |request| match request["integrations"].as_str() {
        Some("overview") => json!({"ok": {"type": "integrations", "integrations": "info",
            "info": {"keyring": {"keyring": "memory"}, "linear_client_id": true,
                "linear": [], "kaneo": held, "infisical": []}}}),
        Some("resolve_kaneo_link") => {
            let _released = resolving.lock().expect("one request at a time").recv();
            json!({"ok":{"type":"integrations","integrations":"kaneo_issue_resolved","issue":"issue-4"}})
        }
        _ if request["type"] == "create_workspace" => {
            json!({"ok": {"type": "workspace", "summary": workspace(201, 101, "made"),
                "notices": []}})
        }
        _ => done(),
    });
    let runtime = crate::runtime::start().expect("the runtime starts");
    let io = crate::runtime::Io::new(runtime.handle().clone());
    let client = runtime
        .block_on(ensemblr_client::Client::connect(
            fake.socket(),
            "account tests",
        ))
        .expect("the fake answers");
    let app = cx.new(|_| {
        AppState::two_environments()
            .with_io(&io)
            .with_environment_client(env(2), client)
    });
    let mine = kaneo_issue(
        4,
        ("kan-beta", "Beta"),
        ("p-board", "Board"),
        (project_id(1), 2),
    );
    let remembered = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let heard = std::rc::Rc::clone(&remembered);
    cx.update(|cx| {
        cx.subscribe(&app, move |_, ask: &Ask, _| {
            if let Ask::LastEnvironment(at) = ask {
                heard.borrow_mut().push(*at);
            }
        })
        .detach();
    });
    let made = cx.update(|cx| {
        let at = ProjectAt::new(env(2), project_id(101));
        super::create_issue(&app, &mine, (at, None, None), (false, None), None, cx)
    });
    let answer = std::rc::Rc::new(std::cell::RefCell::new(None));
    let kept = std::rc::Rc::clone(&answer);
    cx.spawn(async move |_| {
        *kept.borrow_mut() = Some(made.await.map_err(|why| why.words()));
    })
    .detach();
    if resolves {
        crate::state::fake_daemon::wait_until(cx, |_| {
            let sent = fake.requests("integrations");
            sent.iter()
                .any(|request| request["integrations"] == "resolve_kaneo_link")
        });
        meanwhile(&app, cx);
    }
    drop(release);
    crate::state::fake_daemon::wait_until(cx, |_| answer.borrow().is_some());
    let answer = answer.borrow_mut().take().expect("the answer arrived");
    cx.run_until_parked();
    Asked {
        fake,
        app,
        remembered,
        answer,
    }
}

#[gpui::test]
fn a_workspace_on_another_machine_names_that_machines_account(cx: &mut gpui::TestAppContext) {
    let held = serde_json::json!([{"id": "00000000-0000-0000-0000-000000000008",
        "user": {"id": "u", "name": "U"}, "state": {"state": "connected"},
        "organizations": [{"id": "kan-beta"}]}]);
    let asked = create_on_studio(held, cx)
        .fake
        .requests("integrations")
        .into_iter()
        .find(|request| request["integrations"] == "resolve_kaneo_link")
        .expect("Studio resolves the link");
    assert_eq!(asked["account"], "00000000-0000-0000-0000-000000000008");
}

#[gpui::test]
fn an_issue_a_batch_takes_while_its_link_resolves_makes_no_workspace(
    cx: &mut gpui::TestAppContext,
) {
    let held = serde_json::json!([{"id": "00000000-0000-0000-0000-000000000008",
        "user": {"id": "u", "name": "U"}, "state": {"state": "connected"},
        "organizations": [{"id": "kan-beta"}]}]);
    let mut batch = workspace(5, 1, "warm-otter");
    batch.pickup = Some(ensemblr_client::WorkspacePickup {
        automation: "implement".parse().expect("a name"),
        issues: vec![TrackerKey::Kaneo {
            organization: KaneoOrganizationId::new("kan-beta"),
            key: "KAN-4".to_owned(),
        }],
        pages: Vec::new(),
        released: false,
    });
    let takes = |app: &gpui::Entity<AppState>, cx: &mut gpui::TestAppContext| {
        app.update(cx, |app, cx| {
            let event = WorkspacesEvent::WorkspaceChanged(batch);
            app.receive(Feed::Event(event), cx);
        });
    };

    let asked = create_on_studio_while(held, takes, cx);

    assert_eq!(
        asked.answer,
        Err(crate::strings::board::issue_held("warm-otter"))
    );
    assert_eq!(
        asked.fake.requests("create_workspace"),
        Vec::<serde_json::Value>::new()
    );
}

#[gpui::test]
fn a_held_issue_of_a_renamed_repository_makes_no_workspace(cx: &mut gpui::TestAppContext) {
    let page = |repo: &str| format!("https://github.com/acme/{repo}/issues/7");
    let mut batch = workspace(5, 1, "warm-otter");
    batch.pickup = Some(ensemblr_client::WorkspacePickup {
        automation: "implement".parse().expect("a name"),
        issues: vec![TrackerKey::Github {
            repo: "acme/before".to_owned(),
            number: 7,
        }],
        pages: vec![ensemblr_client::IssuePage {
            url: page("before"),
            id: Some("I_7".to_owned()),
        }],
        released: false,
    });
    let app = cx.new(|_| AppState::two_environments());
    app.update(cx, |app, cx| {
        let event = WorkspacesEvent::WorkspaceChanged(batch);
        app.receive(Feed::Event(event), cx);
    });
    let mut now = crate::ui::create_from::testing::github_issue(7, project_id(1));
    now.key = TrackerKey::Github {
        repo: "acme/now".to_owned(),
        number: 7,
    };
    now.url = page("now");
    let made = cx.update(|cx| {
        let at = ProjectAt::new(env(1), project_id(1));
        let takes = (true, Some("I_7".to_owned()));
        super::create_issue(&app, &now, (at, None, None), takes, None, cx)
    });

    let why = cx.foreground_executor().block_test(made);

    assert!(matches!(why, Err(super::NotMade::Held(name)) if name == "warm-otter"));
}

#[gpui::test]
fn an_issue_the_destination_isnt_signed_in_for_is_refused_with_no_request(
    cx: &mut gpui::TestAppContext,
) {
    let asked = create_on_studio(serde_json::json!([]), cx);
    assert_eq!(
        asked.answer,
        Err(crate::strings::integrations::trackers::issue_not_signed_in(
            "Studio"
        ))
    );
    assert_eq!(
        asked.fake.requests("create_workspace"),
        Vec::<serde_json::Value>::new()
    );
}

#[gpui::test]
fn an_issue_workspace_records_its_source_and_its_environment(cx: &mut gpui::TestAppContext) {
    let held = serde_json::json!([{"id": "00000000-0000-0000-0000-000000000008",
        "user": {"id": "u", "name": "U"}, "state": {"state": "connected"},
        "organizations": [{"id": "kan-beta"}]}]);
    let asked = create_on_studio(held, cx);
    assert_eq!(asked.answer, Ok(workspace_id(201)));
    asked.app.read_with(cx, |app, _| {
        assert!(app.remembers_source(workspace_id(201)));
    });
    assert_eq!(
        *asked.remembered.borrow(),
        [ProjectAt::new(env(2), project_id(101))]
    );
}
