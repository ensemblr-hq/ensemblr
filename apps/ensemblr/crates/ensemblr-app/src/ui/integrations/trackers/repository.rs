//! Which repository takes an issue that several can: the repositories
//! that take it, Cancel and Create, and nothing else.

use std::cell::Cell;

use ensemblr_core::ProjectId;
use ensemblr_core::integrations::{LinearAccountId, TrackerKey};
use ensemblr_ui::focus::{ArrowKeys as _, Reach as _};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::base::actions::Confirm;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{WindowExt as _, h_flex, v_flex};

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
    Selected(Box<ensemblr_core::integrations::TrackerIssue>),
    /// A Backlog issue, which the Projects in its `takers` take.
    Backlog(TrackerKey),
    /// A Linear issue the Issues view asked a Workspace for, which several
    /// of `projects` take: the daemon's refusal named them.
    Linear {
        /// The account that read it.
        account: LinearAccountId,
        /// Its identifier, `TSC-312`.
        identifier: String,
        /// The Projects the refusal named.
        projects: Vec<ProjectId>,
    },
}

/// The choice's state.
pub(crate) struct RepositoryChoice {
    app: Entity<AppState>,
    target: Target,
    chosen: Option<ProjectId>,
    submitted: Cell<bool>,
    _app_changed: Subscription,
}

impl RepositoryChoice {
    /// Ends the Issues view's opening mark of the issue when the dialog goes
    /// without a Create: Cancel, Escape or a click outside. `cx` updates the
    /// app.
    fn closed(&mut self, cx: &mut App) {
        let Target::Linear {
            account,
            identifier,
            ..
        } = &self.target
        else {
            return;
        };
        if self.submitted.get() {
            return;
        }
        let (account, identifier) = (*account, identifier.clone());
        self.app.update(cx, |app, cx| {
            app.finish_opening_linear_issue(account, &identifier, cx);
        });
    }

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
            Target::Selected(issue) => {
                Some(issue.takers.as_slice()).filter(|takers| !takers.is_empty())
            }
        };
        super::repositories(app, takes)
    }

    /// Creates a Workspace in the chosen repository and closes the dialog in `window`.
    fn create(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(project) = self.chosen else {
            return;
        };
        let handle = window.window_handle();
        match &self.target {
            Target::Selected(issue) => {
                crate::state::trackers::create(&self.app, issue, project, Some(handle), cx);
            }
            Target::Backlog(key) => {
                let issue = self.app.read(cx).trackers.backlog.issue(key).cloned();
                let Some(issue) = issue.filter(|issue| issue.takers.contains(&project)) else {
                    return;
                };
                crate::state::trackers::create(&self.app, &issue, project, Some(handle), cx);
            }
            Target::Linear {
                account,
                identifier,
                projects,
            } => {
                if !projects.contains(&project) {
                    return;
                }
                self.submitted.set(true);
                let (account, identifier) = (*account, identifier.clone());
                self.app.update(cx, |app, cx| {
                    app.work_on_linear_issue_in(account, identifier, project, handle, cx);
                });
            }
        }
        window.close_dialog(cx);
    }
}

/// Shows and returns the repository dialog for `target` in `app`, using
/// `window` and `cx`. The first of the Projects that take it is chosen, and
/// Cancel sits beside Create.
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
            submitted: Cell::new(false),
            _app_changed: cx.observe(app, |_, _, cx| cx.notify()),
        };
        cx.on_release(RepositoryChoice::closed).detach();
        choice.chosen = match &choice.target {
            Target::Backlog(key) => super::default_repository(app.read(cx), Some(key)),
            Target::Linear { .. } | Target::Selected(_) => {
                choice.takers(cx).first().map(|(id, _)| *id)
            }
        };
        choice
    });
    let shown = view.clone();
    ensemblr_ui::dialog::open(
        ensemblr_ui::dialog::Kind::Confirm,
        ensemblr_ui::dialog::Size::Small,
        window,
        cx,
        move |dialog, _, _| (words::CHOOSE_REPOSITORY.into(), dialog.child(shown.clone())),
    );
    view
}

impl Render for RepositoryChoice {
    /// Renders the eligible repositories and confirmation in the dialog's `cx`.
    /// The supplied window is used by the row and footer actions.
    /// A focused row handles the dialog's Confirm action to create from that row.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let chosen = self.chosen;
        let takers = self.takers(cx);
        let can_create = takers.iter().any(|(id, _)| Some(*id) == chosen);
        let rows = takers.into_iter().map(|(id, name)| {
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
                        this.create(window, cx);
                    }
                }))
                .on_action(cx.listener(move |this, _: &Confirm, window, cx| {
                    this.chosen = Some(id);
                    this.create(window, cx);
                }))
                .reachable()
                .taking_focus()
        });
        v_flex()
            .w_full()
            .gap_3()
            .child(
                v_flex()
                    .max_h(px(LIST_MAX_HEIGHT))
                    .overflow_y_scrollbar()
                    .arrow_keys()
                    .children(rows),
            )
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("repository-cancel")
                            .ghost()
                            .dense()
                            .label(words::PICKER_CANCEL)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("repository-create")
                            .primary_action(can_create, cx)
                            .dense()
                            .label(words::PICKER_CREATE)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.create(window, cx);
                            })),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::integrations::TrackersEvent;
    use ensemblr_core::integrations::LinearAccountId;
    use ensemblr_core::paths::Places;
    use gpui::{AppContext as _, KeyUpEvent, Keystroke, TestAppContext};
    use serde_json::json;

    use crate::model::workspaces::testing::{project, project_id, workspace_id};
    use crate::state::app::AppState;
    use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};

    /// Checks that the dialog lists only eligible repositories and Enter confirms a focused row.
    #[gpui::test]
    fn an_issue_several_repositories_take_asks_only_which_of_them(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(|request| match request["type"].as_str() {
            Some("subscribe_workspaces") => subscribed(
                &json!([
                    project(1, "concierge"),
                    project(2, "helix"),
                    project(3, "weho")
                ]),
                &json!([]),
            ),
            Some("create_workspace") => json!({"err": {"code": "unsupported"}}),
            _ if request["integrations"] == "overview" => {
                crate::state::fake_daemon::overview(&[(42, "org-acme")], &[])
            }
            _ => done(),
        });
        FakeDaemon::allow(cx);
        cx.update(|cx| {
            gpui_component::init(cx);
            ensemblr_ui::theme::init(cx);
            cx.set_reduce_motion(true);
        });
        let places = Places {
            root: fake.socket().with_file_name("root"),
            config_dir: fake.socket().with_file_name("config"),
            data_dir: fake.socket().with_file_name("data"),
            socket: fake.socket().to_path_buf(),
        };
        let runtime = crate::runtime::start().expect("the runtime starts");
        let io = crate::runtime::Io::new(runtime.handle().clone());
        let app = cx.new(|cx| AppState::connect(&io, places, cx));
        wait_until(cx, |cx| {
            app.read_with(cx, |app, _| app.store().project(project_id(3)).is_some())
        });
        let account = LinearAccountId::from_uuid(uuid::Uuid::from_u128(42));
        let (_, window) = cx.add_window_view(|window, cx| {
            let body = cx.new(|_| gpui::Empty);
            gpui::base::Root::new(body, window, cx)
        });
        window.update(|window, cx| {
            let mut issue = crate::ui::create_from::testing::long_backlog().remove(0);
            issue.takers = vec![project_id(1), project_id(3)];
            issue.account = Some(account.into());
            let key = issue.key.clone();
            app.update(cx, |app, cx| {
                crate::state::trackers::receive(
                    &mut app.trackers.backlog,
                    TrackersEvent::Resubscribed {
                        issues: vec![issue],
                        freshness: Vec::new(),
                    },
                );
                cx.notify();
            });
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

    /// A fake daemon with three Projects that refuses a Linear issue's first
    /// ask as taken by Projects 1 and 3, and opens a Workspace for any ask
    /// that carries a checkout.
    fn linear_daemon() -> FakeDaemon {
        FakeDaemon::start(|request| {
            match (request["type"].as_str(), request["integrations"].as_str()) {
                (Some("subscribe_workspaces"), _) => subscribed(
                    &json!([
                        project(1, "concierge"),
                        project(2, "helix"),
                        project(3, "weho")
                    ]),
                    &json!([]),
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
        let account = LinearAccountId::from_uuid(uuid::Uuid::from_u128(42));
        let choice = window.update(|window, cx| {
            super::show(
                &app,
                super::Target::Linear {
                    account,
                    identifier: "ENG-1".to_owned(),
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
                app.work_on_linear_issue(account.into(), "ENG-1".to_owned(), handle, cx);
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
        assert_eq!(asked[1]["work_dir"], "/home/you/code/weho");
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
                app.work_on_linear_issue(account.into(), "ENG-1".to_owned(), handle, cx);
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
