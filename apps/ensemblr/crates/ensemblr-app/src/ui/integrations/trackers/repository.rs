//! Which repository takes an issue that several can: the repositories
//! that take it, Cancel and Create, and nothing else.

use ensemblr_core::ProjectId;
use ensemblr_core::integrations::TrackerKey;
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

/// The choice's state.
pub(crate) struct RepositoryChoice {
    app: Entity<AppState>,
    issue: TrackerKey,
    chosen: Option<ProjectId>,
    _app_changed: Subscription,
}

impl RepositoryChoice {
    /// The Projects that take the issue, in the sidebar's order.
    fn takers(&self, cx: &App) -> Vec<(ProjectId, SharedString)> {
        let app = self.app.read(cx);
        let Some(issue) = app.trackers.backlog.issue(&self.issue) else {
            return Vec::new();
        };
        app.store()
            .projects()
            .filter(|project| issue.takers.contains(&project.id))
            .map(|project| (project.id, project.name.as_str().to_owned().into()))
            .collect()
    }

    /// Creates a Workspace in the chosen repository and closes the dialog in `window`.
    fn create(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(project) = self.chosen else {
            return;
        };
        let issue = self
            .app
            .read(cx)
            .trackers
            .backlog
            .issue(&self.issue)
            .cloned();
        let Some(issue) = issue.filter(|issue| issue.takers.contains(&project)) else {
            return;
        };
        crate::state::trackers::create(
            &self.app,
            &issue,
            project,
            Some(window.window_handle()),
            cx,
        );
        window.close_dialog(cx);
    }
}

/// Shows and returns the repository dialog for `issue` in `app`, using
/// `window` and `cx`. Cancel sits beside Create.
pub(super) fn show(
    app: &Entity<AppState>,
    issue: TrackerKey,
    window: &mut Window,
    cx: &mut App,
) -> Entity<RepositoryChoice> {
    let chosen = super::default_repository(app.read(cx), Some(&issue));
    let view = cx.new(|cx| RepositoryChoice {
        app: app.clone(),
        issue,
        chosen,
        _app_changed: cx.observe(app, |_, _, cx| cx.notify()),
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

    use crate::model::workspaces::testing::{project, project_id};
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
            issue.account = Some(account);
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
}
