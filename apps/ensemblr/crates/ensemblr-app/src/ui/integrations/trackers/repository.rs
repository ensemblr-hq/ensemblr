//! Which repository takes an issue that several can: the repositories
//! that take it, Cancel and Create, and nothing else.

use ensemblr_core::ProjectId;
use ensemblr_core::integrations::TrackerKey;
use ensemblr_ui::focus::{ArrowKeys as _, Reach as _};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    div, px,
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

    fn create(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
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
        let Some(issue) = issue else {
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

/// Asks which of the repositories that take `issue` its Workspace goes in.
pub(super) fn show(
    app: &Entity<AppState>,
    issue: TrackerKey,
    window: &mut Window,
    cx: &mut App,
) -> Entity<RepositoryChoice> {
    let view = cx.new(|_| RepositoryChoice {
        app: app.clone(),
        issue,
        chosen: None,
    });
    let shown = view.clone();
    // It has Cancel beside Create: no ×.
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
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.chosen = Some(id);
                    cx.notify();
                }))
                .reachable()
        });
        v_flex()
            .w_full()
            .gap_3()
            .child(
                v_flex()
                    .max_h(px(LIST_MAX_HEIGHT))
                    .overflow_y_scrollbar()
                    // Tab reaches the repositories, ↑ ↓ step them, ↵ or
                    // Space picks one.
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
                            .primary_action(chosen.is_some(), cx)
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
    use ensemblr_client::WorkspacesEvent;
    use ensemblr_client::integrations::TrackersEvent;
    use gpui::{AppContext as _, TestAppContext};

    use crate::model::workspaces::testing::{project, project_id};
    use crate::state::app::{AppState, Feed};

    #[gpui::test]
    fn an_issue_several_repositories_take_asks_only_which_of_them(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            ensemblr_ui::theme::init(cx);
            cx.set_reduce_motion(true);
        });
        let (_, window) = cx.add_window_view(|window, cx| {
            let body = cx.new(|_| gpui::Empty);
            gpui::base::Root::new(body, window, cx)
        });
        window.update(|window, cx| {
            let mut issue = crate::ui::create_from::testing::long_backlog().remove(0);
            issue.takers = vec![project_id(1), project_id(3)];
            let key = issue.key.clone();
            let app = cx.new(|_| AppState::offline());
            app.update(cx, |app, cx| {
                app.receive(
                    Feed::Event(WorkspacesEvent::Resubscribed {
                        projects: vec![
                            project(1, "concierge"),
                            project(2, "helix"),
                            project(3, "weho"),
                        ],
                        workspaces: Vec::new(),
                        sessions: Vec::new(),
                        harnesses: Vec::new(),
                    }),
                    cx,
                );
                crate::state::trackers::receive(
                    &mut app.trackers.backlog,
                    TrackersEvent::Resubscribed {
                        issues: vec![issue],
                        freshness: Vec::new(),
                    },
                );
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
    }
}
