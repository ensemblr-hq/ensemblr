//! Which repository takes an issue that several can: the repositories
//! that take it, and nothing else.

use ensemblr_core::ProjectId;
use ensemblr_core::integrations::{IssueAccountId, TrackerIssue, TrackerKey};
use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::focus::{ArrowKeys as _, Reach as _};
use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Task, Window, div, px,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{h_flex, v_flex};

use crate::state::app::AppState;
use crate::strings::integrations::trackers as words;
use crate::ui::avatar::project_avatar;

const ROW: f32 = ensemblr_ui::space::rows::ROW;
const LIST_MAX_HEIGHT: f32 = ROW * 10.;
const AVATAR: f32 = 16.;

/// What the choice is for.
#[derive(Debug, Clone)]
pub(super) enum Target {
    /// An exact Issues view row, including when it is absent from the Backlog.
    Selected {
        /// It.
        issue: Box<TrackerIssue>,
        /// A forge issue's own id, which the Workspace is made for alone.
        id: Option<String>,
        /// The Projects that take it, as their daemons said.
        takers: Vec<ProjectId>,
    },
    /// A Backlog issue, which the Projects in its `takers` take.
    Backlog(TrackerKey),
    /// A Linear issue the Issues view asked a Workspace for, which several
    /// of `projects` take: the daemon's refusal named them.
    Linear {
        /// It.
        issue: Box<TrackerIssue>,
        /// The Projects the refusal named.
        projects: Vec<ProjectId>,
    },
}

/// The choice's state.
pub(crate) struct RepositoryChoice {
    app: Entity<AppState>,
    target: Target,
    chosen: Option<ProjectId>,
    _app_changed: Subscription,
}

impl RepositoryChoice {
    /// The repositories that take the issue, each once, read through `cx`.
    ///
    /// Returns, for each, the clone that takes it and its name, the first
    /// listed Environment's repositories first.
    fn takers(&self, cx: &App) -> Vec<(ProjectId, SharedString)> {
        let app = self.app.read(cx);
        let takes: Option<&[ProjectId]> = match &self.target {
            Target::Backlog(key) => match app.trackers.backlog.issue(key) {
                Some(issue) => Some(&issue.takers),
                None => return Vec::new(),
            },
            Target::Linear { projects, .. } => Some(projects),
            Target::Selected { takers, .. } => Some(takers),
        };
        super::repositories(app, takes)
    }

    /// Creates a Workspace in the chosen repository through `window`. Returns
    /// whether that repository takes the issue.
    fn create(&self, window: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        let Some(project) = self.chosen else {
            return false;
        };
        let handle = window.window_handle();
        match &self.target {
            Target::Selected { issue, id, .. } => {
                let made = (project, true, id.clone());
                crate::state::trackers::create(&self.app, issue, made, Some(handle), cx);
            }
            Target::Backlog(key) => {
                let issue = self.app.read(cx).trackers.backlog.issue(key).cloned();
                let Some(issue) = issue.filter(|issue| issue.takers.contains(&project)) else {
                    return false;
                };
                crate::state::trackers::create(
                    &self.app,
                    &issue,
                    (project, false, None),
                    Some(handle),
                    cx,
                );
            }
            Target::Linear { issue, projects } => {
                if !projects.contains(&project) {
                    return false;
                }
                self.app.update(cx, |app, cx| {
                    app.work_on_linear_issue_in(issue, project, handle, cx);
                });
            }
        }
        true
    }
}

impl Dialog for RepositoryChoice {
    fn title(&self, _: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::CHOOSE_REPOSITORY.into())
    }

    fn button(&self, _: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::PICKER_CREATE.into())
    }

    /// Whether the repository chosen still takes the issue.
    fn ready(&self, cx: &Context<'_, Self>) -> bool {
        self.takers(cx)
            .iter()
            .any(|(id, _)| Some(*id) == self.chosen)
    }

    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        Task::ready(Ok(self.create(window, cx)))
    }

    /// Ends the Issues view's opening mark of a Linear issue the user didn't
    /// create a Workspace for.
    fn dismissed(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) {
        let Target::Linear { issue, .. } = &self.target else {
            return;
        };
        let Some(account) = issue.account.and_then(IssueAccountId::linear) else {
            return;
        };
        self.app.update(cx, |app, cx| {
            app.finish_opening_linear_issue(account, &issue.identifier, cx);
        });
    }
}

/// Shows and returns the repository dialog for `target` in `app`, using
/// `window` and `cx`. The first of the Projects that take it is chosen.
pub(super) fn show(
    app: &Entity<AppState>,
    target: Target,
    window: &mut Window,
    cx: &mut App,
) -> Entity<RepositoryChoice> {
    let view = cx.new(|cx| {
        let mut choice = RepositoryChoice {
            app: app.clone(),
            target,
            chosen: None,
            _app_changed: cx.observe(app, |_, _, cx| cx.notify()),
        };
        choice.chosen = match &choice.target {
            Target::Backlog(key) => super::default_repository(app.read(cx), Some(key)),
            Target::Linear { .. } | Target::Selected { .. } => {
                choice.takers(cx).first().map(|(id, _)| *id)
            }
        };
        choice
    });
    dialog::open(Size::Small, &view, window, cx);
    view
}

impl Render for RepositoryChoice {
    /// Renders the eligible repositories in the dialog's `cx`. A focused row
    /// creates from that row on a keyboard click.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let chosen = self.chosen;
        let rows = self.takers(cx).into_iter().map(|(id, name)| {
            let selected = chosen == Some(id);
            h_flex()
                .id(SharedString::from(format!("choose-repository-{id}")))
                .debug_selector(move || format!("choose-repository-{id}"))
                .h(px(ROW))
                .gap_2()
                .px_2()
                .rounded_md()
                .cursor_pointer()
                .when(selected, |row| row.bg(Fill::Selected.color(cx)))
                .when(!selected, |row| {
                    row.hover(|style| style.bg(Fill::Hover.color(cx)))
                })
                .child(project_avatar(&self.app, id, px(AVATAR), cx))
                .child(div().min_w_0().flex_1().truncate().text_body().child(name))
                .on_click(cx.listener(move |this, event, window, cx| {
                    this.chosen = Some(id);
                    cx.notify();
                    if super::confirms(event) {
                        dialog::submit(window, cx);
                    }
                }))
                .reachable()
                .taking_focus()
        });
        v_flex()
            .w_full()
            .max_h(px(LIST_MAX_HEIGHT))
            .overflow_y_scrollbar()
            .arrow_keys()
            .children(rows)
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::integrations::{LinearAccountId, TrackerKey};
    use gpui::{KeyUpEvent, Keystroke, TestAppContext};
    use serde_json::json;

    use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
    use crate::state::app::AppState;
    use crate::state::fake_daemon::{FakeDaemon, done, subscribed};

    /// Checks that the dialog lists only eligible repositories and Enter confirms a focused row.
    #[gpui::test]
    fn an_issue_several_repositories_take_asks_only_which_of_them(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(|request| match request["type"].as_str() {
            Some("subscribe_workspaces") => subscribed(
                &json!([
                    project(1, "concierge"),
                    project(2, "nimbus"),
                    project(3, "orbit")
                ]),
                &json!([]),
            ),
            Some("create_workspace") => json!({"err": {"code": "unsupported"}}),
            _ if request["integrations"] == "overview" => {
                crate::state::fake_daemon::overview(&[(42, "org-acme")], &[])
            }
            _ => done(),
        });
        let (app, _runtime, window) = super::super::connected(&fake, cx);
        wait_until_projects(&app, window);
        let account = LinearAccountId::from_uuid(uuid::Uuid::from_u128(42));
        let mut issue = crate::ui::create_from::testing::long_backlog().remove(0);
        issue.takers = vec![project_id(1), project_id(3)];
        issue.account = Some(account.into());
        let key = issue.key.clone();
        crate::ui::create_from::testing::relist(&app, vec![issue], window);
        window.update(|window, cx| {
            super::super::choose(&app, Some(key), window, cx);
        });
        window.run_until_parked();
        window.update(|window, cx| window.draw(cx).clear(cx));
        window.update(|window, cx| window.draw(cx).clear(cx));

        let row = |n| format!("choose-repository-{}", project_id(n)).leak() as &'static str;
        assert!(window.debug_bounds(row(1)).is_some());
        assert!(window.debug_bounds(row(3)).is_some());
        assert!(window.debug_bounds(row(2)).is_none());

        let bounds = window
            .debug_bounds(row(3))
            .expect("eligible repository row");
        window.simulate_click(bounds.center(), gpui::Modifiers::none());
        window.update(|window, cx| window.draw(cx).clear(cx));
        window.simulate_keystrokes("enter");
        window.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse("enter").expect("Enter is a valid keystroke"),
        });
        crate::ui::chat::view::tests::settle(window, |_| {
            !fake.requests("create_workspace").is_empty()
        });
        let requests = fake.requests("create_workspace");
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0]["project"], json!(project_id(3)));
        assert_eq!(
            requests[0]["source"],
            json!({"kind": "linear_issue", "account": account, "issue": "issue-200"})
        );
        window.update(|window, cx| window.draw(cx).clear(cx));
        window.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            window.debug_bounds(row(3)).is_none(),
            "Enter confirmed the row"
        );
    }

    /// An assigned issue is taken only when the Issues view asked: the same
    /// GitHub issue from the Board's Backlog says nothing of it.
    #[gpui::test]
    fn only_the_issues_view_asks_to_take_an_assigned_issue(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(|request| match request["type"].as_str() {
            Some("subscribe_workspaces") => subscribed(
                &json!([
                    project(1, "concierge"),
                    project(2, "nimbus"),
                    project(3, "orbit")
                ]),
                &json!([]),
            ),
            Some("create_workspace") => json!({"err": {"code": "unsupported"}}),
            _ => done(),
        });
        let (app, _runtime, window) = super::super::connected(&fake, cx);
        wait_until_projects(&app, window);
        let mut issue = crate::ui::create_from::testing::long_backlog().remove(0);
        issue.key = TrackerKey::Github {
            repo: "octocat/demo".to_owned(),
            number: 42,
        };
        issue.account = None;
        issue.takers = vec![project_id(1)];
        let key = issue.key.clone();
        crate::ui::create_from::testing::relist(&app, vec![issue.clone()], window);
        let targets = [
            super::Target::Selected {
                id: None,
                issue: Box::new(issue),
                takers: vec![project_id(1)],
            },
            super::Target::Backlog(key),
        ];

        for (asked, target) in targets.into_iter().enumerate() {
            window.update(|window, cx| {
                let choice = super::show(&app, target, window, cx);
                choice.update(cx, |choice, cx| choice.create(window, cx));
                gpui_component::WindowExt::close_dialog(window, cx);
            });
            crate::ui::chat::view::tests::settle(window, |_| {
                fake.requests("create_workspace").len() > asked
            });
        }

        let requests = fake.requests("create_workspace");
        assert_eq!(requests[0]["source"]["assigned_ok"], json!(true));
        assert_eq!(requests[1]["source"]["assigned_ok"], json!(null));
    }

    /// A fake daemon with three Projects that refuses a Linear issue's first
    /// ask as taken by Projects 1 and 3, and opens a Workspace for any ask
    /// that carries a checkout.
    fn linear_daemon() -> FakeDaemon {
        linear_daemon_with(Vec::new())
    }

    /// [`linear_daemon`] with the live `workspaces`.
    fn linear_daemon_with(workspaces: Vec<serde_json::Value>) -> FakeDaemon {
        FakeDaemon::start(move |request| {
            match (request["type"].as_str(), request["integrations"].as_str()) {
                (Some("subscribe_workspaces"), _) => subscribed(
                    &json!([
                        project(1, "concierge"),
                        project(2, "nimbus"),
                        project(3, "orbit")
                    ]),
                    &json!(workspaces),
                ),
                (Some("integrations"), Some("open_linear_issue"))
                    if request["work_dir"].is_null() =>
                {
                    json!({"err": {
                        "code": "integrations",
                        "problem": "several_projects_for_issue",
                        "identifier": "ENG-1",
                        "projects": [project_id(1), project_id(3)],
                    }})
                }
                (Some("integrations"), Some("open_linear_issue")) => json!({"ok": {
                    "type": "integrations",
                    "integrations": "linear_issue_opened",
                    "workspace": workspace_id(1),
                    "created": false,
                    "shown": false,
                }}),
                _ => done(),
            }
        })
    }

    /// Checks that the chooser for a Linear issue lists only the Projects the
    /// refusal named and starts on the first of them.
    #[gpui::test]
    fn the_linear_chooser_lists_the_named_projects_and_chooses_the_first(cx: &mut TestAppContext) {
        let fake = linear_daemon();
        let (app, _runtime, window) = super::super::connected(&fake, cx);
        wait_until_projects(&app, window);
        let choice = window.update(|window, cx| {
            super::show(
                &app,
                super::Target::Linear {
                    issue: Box::new(eng_1()),
                    projects: vec![project_id(3), project_id(1)],
                },
                window,
                cx,
            )
        });
        window.update(|_, cx| {
            let choice = choice.read(cx);
            assert_eq!(choice.chosen, Some(project_id(1)));
            let names: Vec<_> = choice.takers(cx).into_iter().map(|(id, _)| id).collect();
            assert_eq!(names, [project_id(1), project_id(3)]);
        });
    }

    /// Checks that several Projects for a Linear issue open the chooser
    /// instead of a toast, and that choosing one asks again with its checkout.
    #[gpui::test]
    fn several_projects_for_a_linear_issue_ask_which_and_retry_with_its_checkout(
        cx: &mut TestAppContext,
    ) {
        let fake = linear_daemon();
        let (app, _runtime, window) = super::super::connected(&fake, cx);
        wait_until_projects(&app, window);
        let account = LinearAccountId::from_uuid(uuid::Uuid::from_u128(42));
        window.update(|window, cx| {
            let handle = window.window_handle();
            app.update(cx, |app, cx| {
                app.work_on_linear_issue(&eng_1(), handle, cx);
            });
        });
        window.update(|_, cx| assert!(app.read(cx).issues().is_opening(account.into(), "ENG-1")));

        let row = |n| format!("choose-repository-{}", project_id(n)).leak() as &'static str;
        crate::ui::chat::view::tests::settle(window, |cx| {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.debug_bounds(row(1)).is_some()
        });
        window.update(|_, cx| assert!(app.read(cx).issues().is_opening(account.into(), "ENG-1")));
        assert!(window.debug_bounds(row(3)).is_some());
        assert!(window.debug_bounds(row(2)).is_none());
        assert_eq!(asked_linear(&fake).len(), 1, "only the first ask");

        let bounds = window.debug_bounds(row(3)).expect("a named Project's row");
        window.simulate_click(bounds.center(), gpui::Modifiers::none());
        window.update(|window, cx| window.draw(cx).clear(cx));
        window.simulate_keystrokes("enter");
        window.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse("enter").expect("Enter is a valid keystroke"),
        });
        crate::ui::chat::view::tests::settle(window, |_| asked_linear(&fake).len() >= 2);
        let asked = asked_linear(&fake);
        assert_eq!(asked.len(), 2, "the chosen checkout is the second ask");
        assert!(asked[0]["work_dir"].is_null());
        assert_eq!(asked[1]["work_dir"], "/home/you/code/orbit");
        window.update(|window, cx| window.draw(cx).clear(cx));
        assert!(window.debug_bounds(row(3)).is_none(), "the chooser closed");
    }

    /// Checks that closing the Linear chooser without a Create ends the
    /// issue's opening mark, which the open chooser keeps.
    #[gpui::test]
    fn closing_the_linear_chooser_without_creating_ends_the_opening(cx: &mut TestAppContext) {
        let fake = linear_daemon();
        let (app, _runtime, window) = super::super::connected(&fake, cx);
        wait_until_projects(&app, window);
        let account = LinearAccountId::from_uuid(uuid::Uuid::from_u128(42));
        window.update(|window, cx| {
            let handle = window.window_handle();
            app.update(cx, |app, cx| {
                app.work_on_linear_issue(&eng_1(), handle, cx);
            });
        });
        let row = format!("choose-repository-{}", project_id(1)).leak() as &'static str;
        crate::ui::chat::view::tests::settle(window, |cx| {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.debug_bounds(row).is_some()
        });
        window.update(|_, cx| assert!(app.read(cx).issues().is_opening(account.into(), "ENG-1")));

        window.simulate_keystrokes("escape");
        crate::ui::chat::view::tests::settle(window, |cx| {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.update(|_, cx| !app.read(cx).issues().is_opening(account.into(), "ENG-1"))
        });
        assert_eq!(asked_linear(&fake).len(), 1, "no second ask");
    }

    /// Checks that the ask the app repeats by itself for the selected
    /// Workspace's Project doesn't go out once a batch took the issue while the
    /// first one was under way, and does otherwise.
    #[gpui::test]
    fn the_automatic_retry_asks_the_holder_first(cx: &mut TestAppContext) {
        for taken in [false, true] {
            let selected = serde_json::to_value(workspace(1, 1, "warm-otter")).expect("a summary");
            let fake = linear_daemon_with(vec![selected]);
            let (app, _runtime, window) = super::super::connected(&fake, cx);
            wait_until_projects(&app, window);
            let account = LinearAccountId::from_uuid(uuid::Uuid::from_u128(42));
            let mut batch = workspace(5, 3, "busy-heron");
            batch.pickup = Some(ensemblr_client::WorkspacePickup {
                automation: "implement".parse().expect("a name"),
                issues: vec![eng_1().key],
                pages: Vec::new(),
                released: false,
            });
            window.update(|window, cx| {
                let handle = window.window_handle();
                app.update(cx, |app, cx| {
                    app.select(workspace_id(1), cx);
                    app.work_on_linear_issue(&eng_1(), handle, cx);
                    if taken {
                        let event = ensemblr_client::WorkspacesEvent::WorkspaceChanged(batch);
                        app.receive(crate::state::app::Feed::Event(event), cx);
                    }
                });
            });
            crate::ui::chat::view::tests::settle(window, |cx| {
                cx.update(|_, cx| !app.read(cx).issues().is_opening(account.into(), "ENG-1"))
            });

            let asked = asked_linear(&fake);
            if taken {
                assert_eq!(asked.len(), 1, "no second Workspace");
                window.update(|_, cx| {
                    assert_eq!(app.read(cx).selected(), Some(workspace_id(5)));
                });
            } else {
                assert_eq!(asked.len(), 2);
                assert_eq!(asked[1]["work_dir"], "/home/you/code/concierge");
            }
        }
    }

    /// The Linear issue `ENG-1`, read through account 42.
    fn eng_1() -> ensemblr_core::integrations::TrackerIssue {
        ensemblr_core::integrations::TrackerIssue {
            identifier: "ENG-1".to_owned(),
            account: Some(LinearAccountId::from_uuid(uuid::Uuid::from_u128(42)).into()),
            ..crate::ui::create_from::testing::long_backlog().remove(0)
        }
    }

    /// The asks for a Linear issue's Workspace that `fake` has had.
    fn asked_linear(fake: &FakeDaemon) -> Vec<serde_json::Value> {
        fake.requests("integrations")
            .into_iter()
            .filter(|request| request["integrations"] == "open_linear_issue")
            .collect()
    }

    /// Runs `window` until the app holds Projects 1 to 3.
    fn wait_until_projects(app: &gpui::Entity<AppState>, window: &mut gpui::VisualTestContext) {
        crate::ui::chat::view::tests::settle(window, |cx| {
            cx.update(|_, cx| app.read(cx).store().project(project_id(3)).is_some())
        });
    }
}
