//! GitHub and GitLab issues in the Issues view, drawn in a test window against
//! a fake daemon.

use ensemblr_client::Client;
use ensemblr_client::integrations::{ForgeIssueDetail, ForgeIssueList, ForgeIssueOutcome};
use ensemblr_core::integrations::{IssueState, Person};
use ensemblr_ui::focus::TabStops as _;
use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, div,
};
use serde_json::{Value, json};

use super::IssuesView;
use crate::model::View;
use crate::model::issues::forge_open::ForgeRef;
use crate::model::issues::forge_tests::{detail, env, github, list, row};
use crate::model::issues::origin::IssueContainerPick;
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, done, wait_until_window};
use crate::state::layout::Layout;

/// Returns the edits `fake` was sent.
fn edits(fake: &FakeDaemon) -> Vec<Value> {
    fake.requests("integrations")
        .into_iter()
        .filter(|request| request["integrations"] == "update_forge_issue")
        .collect()
}

/// Returns how often `fake` was asked which Projects take an issue.
fn takers(fake: &FakeDaemon) -> usize {
    fake.requests("integrations")
        .iter()
        .filter(|request| request["integrations"] == "issue_takers")
        .count()
}

/// The pages of the two `#42` issues.
const API: &str = "https://github.com/acme/api/issues/42";

/// Returns what a daemon answers to a list read.
fn listed(list: &ForgeIssueList) -> Value {
    json!({"ok": {"type": "integrations", "integrations": "forge_listing",
        "listing": {"answer": "list", "revision": 1, "list": list}}})
}

/// Returns what a daemon answers to a search that found `list`.
fn found(list: &ForgeIssueList) -> Value {
    json!({"ok": {"type": "integrations", "integrations": "forge_issues", "list": list}})
}

/// Returns `acme/api#42` in full, assigned to Mia, with Jo free to take it.
fn api_issue() -> ForgeIssueDetail {
    let mut held = detail(github("acme/api", 42, 2), "node-api", "Retry uploads");
    held.assignees = vec![person("mia")];
    held.assignable = vec![person("mia"), person("jo")];
    held
}

/// Returns the person `id`.
fn person(id: &str) -> Person {
    Person {
        id: id.to_owned(),
        name: id.to_owned(),
    }
}

/// Holds the view as the Main window does, so that Tab moves the keyboard.
struct Host(Entity<IssuesView>);

impl Render for Host {
    /// Draws the view under the window's Tab stops.
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div().size_full().tab_stops().child(self.0.clone())
    }
}

/// An app on a fake daemon that lists both `#42` issues and reads `held`, with
/// the Issues view open in its own window.
struct Screen<'a> {
    app: Entity<AppState>,
    view: Entity<IssuesView>,
    cx: &'a mut VisualTestContext,
    fake: FakeDaemon,
    _runtime: tokio::runtime::Runtime,
}

/// Returns a [`Screen`] reading `held`, once both rows are listed.
fn screen<'a>(held: &ForgeIssueDetail, cx: &'a mut TestAppContext) -> Screen<'a> {
    FakeDaemon::allow(cx);
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        ensemblr_ui::focus::bind_keys(cx);
        cx.set_reduce_motion(true);
    });
    let rows = list(vec![
        row(github("acme/api", 42, 2), "node-api"),
        row(github("acme/web", 42, 1), "node-web"),
    ]);
    let read =
        json!({"ok": {"type": "integrations", "integrations": "forge_issue", "detail": held}});
    let updated = json!({"ok": {"type": "integrations", "integrations": "forge_issue_updated",
        "outcome": ForgeIssueOutcome::Saved, "detail": held}});
    let fake = FakeDaemon::start(move |request| match request["integrations"].as_str() {
        Some("forge_issues") => listed(&rows),
        Some("search_forge_issues") => found(&rows),
        Some("forge_issue") => read.clone(),
        Some("update_forge_issue") => updated.clone(),
        _ => done(),
    });
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let client = runtime
        .block_on(Client::connect(fake.socket(), "forge view tests"))
        .expect("the fake answers");
    let state = AppState::two_environments()
        .with_io(&io)
        .with_environment_client(env(1), client);
    let app = cx.new(|_| state);
    let layout = cx.new(|_| Layout::in_memory());
    let held_app = app.clone();
    let mut held_view = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| IssuesView::new(held_app.clone(), layout, cx));
        held_view = Some(view.clone());
        let host = cx.new(|_| Host(view));
        gpui::base::Root::new(host, window, cx)
    });
    let view = held_view.expect("the window made it");
    cx.update(|window, _| window.activate_window());
    app.update(cx, |app, cx| {
        app.show(View::Issues, cx);
        app.refresh_issues(cx);
    });
    wait_until_window(cx, |cx| {
        app.read_with(cx, |app, _| app.issues().forges.rows().len() == 2)
    });
    Screen {
        app,
        view,
        cx,
        fake,
        _runtime: runtime,
    }
}

impl Screen<'_> {
    /// Draws a frame, then says whether `selector` is on screen.
    fn shows(&mut self, selector: &'static str) -> bool {
        self.cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
        self.cx.debug_bounds(selector).is_some()
    }

    /// Clicks the element `selector` names.
    fn click(&mut self, selector: &'static str) {
        assert!(self.shows(selector), "{selector} is not on screen");
        let at = self
            .cx
            .debug_bounds(selector)
            .expect("it is on screen")
            .center();
        self.cx.simulate_click(at, gpui::Modifiers::default());
        self.cx.run_until_parked();
    }

    /// Opens the issue at `page` and waits for its detail.
    fn open(&mut self, page: &str) {
        self.app.update(self.cx, |app, cx| {
            let url = page.to_owned();
            app.open_forge_issue(ForgeRef { url, id: None }, cx);
        });
        let app = self.app.clone();
        wait_until_window(self.cx, |cx| {
            app.read_with(cx, |app, _| app.issues().forge_open.is_some())
        });
    }

    /// Types `keys` and lets what they started run. Enter is let go too: a
    /// row is clicked on the key's way up.
    fn keys(&mut self, keys: &'static str) {
        for key in keys.split_whitespace() {
            self.cx.simulate_keystrokes(key);
            if key == "enter" {
                let keystroke = gpui::Keystroke::parse(key).expect("a keystroke");
                self.cx.simulate_event(gpui::KeyUpEvent { keystroke });
            }
        }
        self.cx.run_until_parked();
        self.cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
    }

    /// Presses Tab into the list and on past its last row, onto the open
    /// issue's first button: only a row draws the app's ring. Panics when a
    /// round of the window never gets there.
    fn tab_past_the_list(&mut self) {
        let mut listed = false;
        for _ in 0..40 {
            self.keys("tab");
            let ringed = self.cx.debug_bounds(ensemblr_ui::focus::RING).is_some();
            if listed && !ringed {
                return;
            }
            listed = ringed;
        }
        panic!("Tab never left the list");
    }

    /// Presses Tab and then Enter until `done` holds, as
    /// [`Self::tab_and_press_until`] does.
    fn tab_and_enter_until(&mut self, what: &str, done: impl Fn(&mut Self) -> bool) {
        self.tab_and_press_until(what, "enter", done);
    }

    /// Presses Tab and then `keys` until `done` holds, closing whatever else
    /// that opens; panics when a round of the window never gets there.
    fn tab_and_press_until(
        &mut self,
        what: &str,
        keys: &'static str,
        done: impl Fn(&mut Self) -> bool,
    ) {
        for _ in 0..40 {
            self.keys("tab");
            self.keys(keys);
            self.settle();
            if done(self) {
                return;
            }
            self.keys("escape");
            if done(self) {
                return;
            }
        }
        panic!("the keyboard never {what}");
    }

    /// Waits for an issue on its way to be read.
    fn settle(&mut self) {
        let app = self.app.clone();
        wait_until_window(self.cx, |cx| {
            app.read_with(cx, |app, _| !app.issues().loading())
        });
    }
}

#[gpui::test]
fn the_keyboard_filters_opens_edits_and_makes_a_workspace(cx: &mut TestAppContext) {
    let mut screen = screen(&api_issue(), cx);
    screen.tab_and_press_until("picked a repository", "enter down down enter", |screen| {
        screen.app.read_with(screen.cx, |app, _| {
            matches!(
                app.issues().container(),
                Some(IssueContainerPick::Repository(_))
            )
        })
    });
    screen.tab_and_enter_until("opened the issue", |screen| {
        screen
            .app
            .read_with(screen.cx, |app, _| app.issues().forge_open.is_some())
    });
    screen.tab_past_the_list();
    screen.keys("tab tab enter");
    let editing = |screen: &mut Screen<'_>| {
        screen
            .app
            .read_with(screen.cx, |app, _| app.issues().editing)
    };
    assert!(
        editing(&mut screen),
        "Edit follows the two actions before it"
    );
    screen.tab_and_enter_until("left the editor", |screen| !editing(screen));
    assert_eq!(takers(&screen.fake), 0, "nothing asked for a Workspace yet");
    screen.tab_past_the_list();
    screen.keys("enter");
    wait_until_window(screen.cx, |cx| {
        cx.update(gpui_component::WindowExt::has_active_dialog)
    });
    screen.keys("enter");
    wait_until_window(screen.cx, |_| {
        !screen.fake.requests("create_workspace").is_empty()
    });
    let asked = &screen.fake.requests("create_workspace")[0];
    assert_eq!(asked["source"]["id"], "node-api", "the row's own issue");
}

#[gpui::test]
fn two_issues_numbered_alike_are_two_rows(cx: &mut TestAppContext) {
    let mut screen = screen(&api_issue(), cx);
    assert!(screen.shows("issue-row-https://github.com/acme/api/issues/42"));
    assert!(screen.shows("issue-row-https://github.com/acme/web/issues/42"));
}

#[gpui::test]
fn ticking_a_person_changes_nobody_else_and_a_tick_comes_off(cx: &mut TestAppContext) {
    let mut screen = screen(&api_issue(), cx);
    screen.open(API);
    screen
        .app
        .update(screen.cx, |app, cx| app.edit_linear(true, cx));
    screen.click("issues-edit-assignee");
    screen.keys("down down enter");
    let app = screen.app.clone();
    wait_until_window(screen.cx, |cx| {
        app.read_with(cx, |app, _| {
            app.issues()
                .forge_open
                .as_ref()
                .is_some_and(|open| open.writing.is_none())
        })
    });
    screen.click("issues-edit-assignee");
    screen.keys("down enter");
    wait_until_window(screen.cx, |_| edits(&screen.fake).len() == 2);
    let ticks: Vec<_> = edits(&screen.fake)
        .iter()
        .map(|edit| edit["patch"].clone())
        .collect();
    assert_eq!(
        ticks,
        [
            json!({"assignee": {"id": "jo", "assigned": true}}),
            json!({"assignee": {"id": "mia", "assigned": false}}),
        ]
    );
}

#[gpui::test]
fn a_read_only_issue_offers_no_edit(cx: &mut TestAppContext) {
    let mut held = api_issue();
    held.may = ensemblr_client::integrations::ForgeIssueRights::default();
    let mut screen = screen(&held, cx);
    screen.open(API);
    assert!(screen.shows("issues-read-only"));
    assert!(!screen.shows("linear-edit"));
    assert!(
        screen.shows("issues-new-workspace"),
        "it can still be worked on"
    );
}

/// Tells `screen`'s app of Workspace 5 of Project `project` on `machine`, whose
/// pickup batch holds the open issue under the name its repository had before.
fn batch_holds(screen: &mut Screen<'_>, machine: ensemblr_core::EnvironmentId, project: u128) {
    let mut batch = crate::model::workspaces::testing::workspace(5, project, "warm-otter");
    batch.pickup = Some(ensemblr_client::WorkspacePickup {
        automation: "implement".parse().expect("a name"),
        issues: vec![github("acme/before", 42, 2).key],
        pages: vec![ensemblr_client::IssuePage {
            url: "https://github.com/acme/before/issues/42".to_owned(),
            id: Some("node-api".to_owned()),
        }],
        released: false,
    });
    screen.app.update(screen.cx, |app, cx| {
        let event = ensemblr_client::WorkspacesEvent::WorkspaceChanged(batch);
        app.hear_from(machine, event, cx);
    });
}

#[gpui::test]
fn an_issue_a_batch_holds_opens_that_workspace_after_a_rename(cx: &mut TestAppContext) {
    let mut held = api_issue();
    held.row.issue.state = IssueState::Completed;
    held.detail.issue.state = IssueState::Completed;
    let mut screen = screen(&held, cx);
    screen.open(API);
    batch_holds(&mut screen, env(1), 1);

    screen.click("issues-new-workspace");

    let selected = screen.app.read_with(screen.cx, |app, _| app.selected());
    assert_eq!(
        selected,
        Some(crate::model::workspaces::testing::workspace_id(5))
    );
    assert_eq!(takers(&screen.fake), 0);
}

#[gpui::test]
fn an_issue_held_on_a_machine_that_is_away_only_names_its_workspace(cx: &mut TestAppContext) {
    let mut screen = screen(&api_issue(), cx);
    screen.open(API);
    batch_holds(&mut screen, env(2), 101);
    screen
        .app
        .update(screen.cx, |app, cx| app.lose_environment(env(2), cx));

    assert!(screen.shows("issues-held"));
    assert!(!screen.shows("issues-new-workspace"));
}

#[gpui::test]
fn a_closed_issue_without_a_workspace_offers_none(cx: &mut TestAppContext) {
    let mut held = api_issue();
    held.row.issue.state = IssueState::Completed;
    held.detail.issue.state = IssueState::Completed;
    let mut screen = screen(&held, cx);
    screen.open(API);
    assert!(screen.shows("issues-tag"));
    assert!(!screen.shows("issues-new-workspace"));
}

impl Screen<'_> {
    /// Opens the editor on the open issue and types `title` over its title.
    fn retitle(&mut self, title: &'static str) {
        self.app
            .update(self.cx, |app, cx| app.edit_linear(true, cx));
        assert!(self.shows("issues-editor-save"));
        let view = self.view.clone();
        self.cx.update(|window, cx| {
            let field = view.read(cx).fields.as_ref().expect("made").title.clone();
            field.update(cx, |input, cx| input.set_value(title, window, cx));
        });
    }

    /// The text of the editor's title field.
    fn typed(&mut self) -> String {
        assert!(self.shows("issues-editor-save"));
        let view = self.view.clone();
        self.cx.update(|_, cx| {
            let fields = view.read(cx).fields.as_ref().expect("made");
            fields.title.read(cx).value().to_string()
        })
    }

    /// Takes `answer` as a later read of the open issue.
    fn reread(&mut self, answer: &ForgeIssueDetail) {
        self.app.update(self.cx, |app, cx| {
            let mut model = app.issues().clone();
            model.reread_forge_detail(env(1), answer);
            app.set_issues_fixture(model, cx);
        });
    }
}

#[gpui::test]
fn a_replaced_issue_says_so_and_keeps_the_words_typed(cx: &mut TestAppContext) {
    let mut screen = screen(&api_issue(), cx);
    screen.open(API);
    screen.retitle("Mine");
    let mut replacement = api_issue();
    replacement.row.id = Some("node-other".to_owned());

    screen.reread(&replacement);

    assert!(screen.shows("issues-replaced"));
    assert_eq!(screen.typed(), "Mine");
    screen.click("issues-editor-save");
    assert_eq!(edits(&screen.fake), [] as [Value; 0]);
}

#[gpui::test]
fn a_rename_keeps_the_words_typed(cx: &mut TestAppContext) {
    let mut screen = screen(&api_issue(), cx);
    screen.open(API);
    screen.retitle("Mine");
    let mut renamed = detail(github("acme/api2", 42, 2), "node-api", "Retry uploads");
    renamed.may = api_issue().may;

    screen.reread(&renamed);

    assert!(!screen.shows("issues-replaced"));
    assert_eq!(screen.typed(), "Mine");
}
