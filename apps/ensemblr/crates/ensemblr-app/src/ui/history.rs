//! Archived Workspaces, with Restore and Delete (phase 7 Q5, Builder A): a
//! virtualized list, newest first, each row the Workspace's name, its
//! Project and branch, and what it had changed. The rows are worked out
//! when the summaries' revision changes, never in `render`.

use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use std::collections::BTreeMap;
use std::rc::Rc;

use ensemblr_core::{Lifecycle, ProjectId, WorkspaceId};
use ensemblr_ui::parts::Dense as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, Entity, FontFeatures, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, UniformListScrollHandle,
    Window, div, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, h_flex, v_flex};

use crate::command::menus::{Entry, entries};
use crate::command::{Availability, CommandId, Ctx, MenuPlace, availability, handlers};
use crate::model::Connection;
use crate::model::work_state::{Busy, Standing};
use crate::model::workspaces::Store;
use crate::state::app::AppState;
use crate::state::layout::SavedLayout;
use crate::strings::{commands, shell};

/// A row's height: two lines (the design language, §2.8).
const ROW: f32 = ensemblr_ui::space::rows::TWO_LINE;

/// The hairline over every row but the first.
const RULE: f32 = 1.;

/// The changes' column, last in the row, so the figures end on the
/// dividers' right edge; the actions show before it under the pointer.
const CHANGES_WIDTH: f32 = 160.;

/// One archived Workspace, as its row shows it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row {
    id: WorkspaceId,
    name: SharedString,
    project: Option<SharedString>,
    branch: SharedString,
    changes: Option<SharedString>,
}

/// The archived Workspaces in `store`, of `project` alone when it is
/// given, newest first: ids are UUID v7, so by creation.
pub(crate) fn rows(store: &Store, project: Option<ProjectId>) -> Vec<Row> {
    let mut rows: Vec<Row> = store
        .workspaces()
        .filter(|workspace| workspace.lifecycle == Lifecycle::Archived)
        .filter(|workspace| project.is_none_or(|project| workspace.project == project))
        .map(|workspace| Row {
            id: workspace.id,
            name: workspace.name.to_string().into(),
            project: store
                .project(workspace.project)
                .map(|project| project.name.to_string().into()),
            branch: workspace.branch.to_string().into(),
            // A Workspace archived with nothing changed says so, so its
            // slot isn't a hole.
            changes: workspace.changes.map(|totals| {
                if totals.files > 0 {
                    shell::changes(totals.files, totals.added, totals.removed).into()
                } else {
                    shell::NO_CHANGES.into()
                }
            }),
        })
        .collect();
    rows.reverse();
    rows
}

/// What History's rows were made for: the summaries' revision, the
/// connection, which the rows' actions follow, and the Project it is
/// narrowed to.
type MadeFor = (u64, Connection, Option<ProjectId>);

/// What `app`'s rows would be made for now.
fn made_for(app: &AppState) -> MadeFor {
    // A Project deleted meanwhile narrows nothing.
    let project = app
        .history_project()
        .filter(|project| app.store().project(*project).is_some());
    (app.store().revision(), app.connection(), project)
}

/// History's view.
pub(crate) struct HistoryView {
    app: Entity<AppState>,
    rows: Rc<[Row]>,
    /// What the rows were made for: the actions follow the connection.
    made_for: Option<MadeFor>,
    /// The Workspaces being restored or deleted when it last drew.
    busy: BTreeMap<WorkspaceId, Busy>,
    scroll: UniformListScrollHandle,
    _subscription: Subscription,
}

impl HistoryView {
    /// History of `app`'s Workspaces, following it.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let subscription = cx.observe(&app, |this, _, cx| this.refresh(cx));
        let state = app.read(cx);
        let made_for = made_for(state);
        let rows = rows(state.store(), made_for.2).into();
        let busy = state.busy_workspaces();
        Self {
            app,
            rows,
            made_for: Some(made_for),
            busy,
            scroll: UniformListScrollHandle::new(),
            _subscription: subscription,
        }
    }

    /// Works the rows out again if the summaries or the connection changed,
    /// and draws again when a Workspace starts or stops being busy.
    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        let busy = self.app.read(cx).busy_workspaces();
        if busy != self.busy {
            self.busy = busy;
            cx.notify();
        }
        let app = self.app.read(cx);
        let made_for = made_for(app);
        if self.made_for == Some(made_for) {
            return;
        }
        let context_changed = self.made_for.is_none_or(|(_, connection, project)| {
            (connection, project) != (made_for.1, made_for.2)
        });
        self.made_for = Some(made_for);
        let rows = rows(app.store(), made_for.2);
        if *self.rows != *rows || context_changed {
            self.rows = Rc::from(rows);
            cx.notify();
        }
    }
}

impl Render for HistoryView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        use ensemblr_ui::settings_parts::PAGE_WIDTH;
        use ensemblr_ui::space;
        let rows = Rc::clone(&self.rows);
        // Restore and Delete don't depend on the layout, only on the
        // connection and the row's Workspace.
        let ctx = Ctx::of(self.app.read(cx), &SavedLayout::default(), true, cx);
        let app = self.app.clone();
        let count = rows.len();
        let muted = cx.theme().muted_foreground;
        // Laid out as a Settings page is, so the two share a left edge: the
        // same column, its title and rows' words inset to a card's edge.
        // The list's bar sits at the page's edge, clear of the column.
        h_flex()
            .relative()
            .size_full()
            .justify_center()
            .child(
                v_flex()
                .size_full()
                .max_w(px(PAGE_WIDTH + 2. * space::PAGE))
                .px(px(space::PAGE))
                .child(
                    v_flex()
                        .debug_selector(|| "history-title".to_owned())
                        .flex_none()
                        .pt(px(space::HERO))
                        .pb(px(space::PAGE))
                        .px(px(space::CARD))
                        .gap_1()
                        .child(
                            div()
                                .text_title()
                                .child(shell::view(crate::model::View::History)),
                        )
                        .child(subtitle(&self.app, count, cx)),
                )
                // Nothing archived: the mark, what that means, and where an
                // archived workspace comes back, centred in the free page.
                .when(count == 0, |column| {
                    column.child(
                        v_flex()
                            .debug_selector(|| "history-empty".to_owned())
                            .flex_1()
                            .min_h_0()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .pb(px(space::HERO * 2.))
                            .child(
                                // The sidebar's History mark, so the page and
                                // its row read as one place.
                                Icon::default()
                                    .data(crate::ui::sidebar::nav::HISTORY_ICON)
                                    .size(px(ensemblr_ui::icon_size::HERO))
                                    .text_color(muted),
                            )
                            .child(div().pt_1().text_heading().child(shell::NOTHING_ARCHIVED))
                            .child(
                                div()
                                    .max_w(px(420.))
                                    .text_center()
                                    .text_body()
                                    .text_color(muted)
                                    .child(shell::NOTHING_ARCHIVED_LINE),
                            ),
                    )
                })
                .when(count > 0, |column| {
                    column.child(
                        uniform_list("history", count, move |range, _, cx| {
                            let start = range.start;
                            rows.get(range)
                                .unwrap_or_default()
                                .iter()
                                .enumerate()
                                .map(|(offset, row)| {
                                    history_row(start + offset, row, &ctx, &app, cx)
                                })
                                .collect()
                        })
                        .track_scroll(&self.scroll)
                        .flex_1()
                        .pb_4(),
                    )
                }),
            )
            .when(count > 0, |page| {
                page.child(ensemblr_ui::scrollbars::pane_edge(&self.scroll))
            })
    }
}

/// The title's second line: how many are archived and, narrowed to one
/// Project from its header's menu, which, with the way back to every
/// Project's.
fn subtitle(app: &Entity<AppState>, count: usize, cx: &App) -> impl IntoElement + use<> {
    let state = app.read(cx);
    let project = state
        .history_project()
        .and_then(|id| state.store().project(id));
    let line = h_flex()
        .gap_2()
        .text_small()
        .text_color(cx.theme().muted_foreground);
    match project {
        // With none, the empty note below says so: "0 archived" over it
        // would say it twice.
        None => line.when(count > 0, |line| line.child(shell::archived(count))),
        Some(project) => {
            let app = app.clone();
            line.child(shell::archived_in(count, project.name.as_str()))
                .child(
                    Button::new("history-every-project")
                        .ghost()
                        .dense()
                        .label(shell::EVERY_PROJECT)
                        .on_click(move |_, _, cx| {
                            app.update(cx, |app, cx| app.show_history(None, cx));
                        }),
                )
        }
    }
}

/// One archived Workspace: its name over its Project and branch, what it
/// had changed, and its actions from the command table, under a hairline
/// inset to the words, the whole row filled under the pointer. The first
/// row's hairline is there but clear, so every row is the same height.
fn history_row(
    index: usize,
    row: &Row,
    ctx: &Ctx,
    app: &Entity<AppState>,
    cx: &App,
) -> impl IntoElement + use<> {
    let card = ensemblr_ui::space::CARD;
    let rule = div()
        .flex_none()
        .h(px(RULE))
        .mx(px(card))
        .when(index > 0, |rule| rule.bg(cx.theme().border));
    v_flex()
        .w_full()
        .child(rule)
        .child(row_body(row, ctx, app, cx))
}

/// [`history_row`]'s content, below its hairline.
fn row_body(row: &Row, ctx: &Ctx, app: &Entity<AppState>, cx: &App) -> impl IntoElement + use<> {
    let muted = ensemblr_ui::ink::meta(cx);
    let group = SharedString::from(format!("history-row-{}", row.id));
    // Being restored or deleted: a spinner and what runs, in place of where
    // it came from; its actions wait (`command::busy`).
    let busy = ctx.busy.get(&row.id).copied();
    let work = busy.map(|busy| {
        h_flex()
            .min_w_0()
            .gap_2()
            .child(crate::ui::status_mark::busy_glyph(cx))
            .children(crate::ui::status_mark::work_line(Standing::Busy(busy), cx))
    });
    h_flex()
        .group(group.clone())
        .w_full()
        .h(px(ROW))
        .px(px(ensemblr_ui::space::CARD))
        .gap_4()
        .rounded_md()
        .hover(|row| row.bg(Fill::Quiet.color(cx)))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .child(row.name.clone()),
                )
                .children(work)
                .when(busy.is_none(), |column| {
                    column.child(
                        h_flex()
                            .min_w_0()
                            .gap_2()
                            .text_small()
                            .text_color(muted)
                            .when_some(row.project.clone(), |line, project| {
                                line.child(div().flex_none().child(project))
                                    .child(div().flex_none().child("·"))
                            })
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(cx.theme().mono_font_family.clone())
                                    .child(row.branch.clone()),
                            ),
                    )
                }),
        )
        .child(
            h_flex().flex_none().gap_1().children(
                entries(MenuPlace::Archived)
                    .into_iter()
                    .filter_map(|entry| match entry {
                        // Shown under the pointer or the keyboard, so the list
                        // reads as names, not as a column of buttons.
                        Entry::Command(id) => Some(crate::ui::reveal::Reveal::new(
                            SharedString::from(format!("history-{id:?}-{}", row.id)),
                            group.clone(),
                            action(id, row.id, ctx, app, cx),
                        )),
                        _ => None,
                    }),
            ),
        )
        .child(
            div()
                .w(px(CHANGES_WIDTH))
                .flex_none()
                .text_right()
                .text_small()
                .text_color(muted)
                .font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])))
                // Nothing when the count isn't known: a lone dash reads as
                // a value.
                .children(row.changes.clone()),
        )
}

/// One of a row's actions, run on its own Workspace, a ghost that fills
/// under the pointer; Delete in the text ink until the pointer is on it,
/// then on the danger tint. One that can't run now shows disabled, with the reason (ADR
/// 0116).
fn action(
    id: CommandId,
    workspace: WorkspaceId,
    ctx: &Ctx,
    app: &Entity<AppState>,
    cx: &App,
) -> Button {
    let label = commands::label(id);
    let button = Button::new(SharedString::from(format!("{id:?}-{workspace}")))
        .dense()
        .ghost()
        .label(label);
    let button = if id == CommandId::DeleteWorkspace {
        crate::ui::destructive::quiet_ghost(button, cx)
    } else {
        button
    };
    match availability(id, &ctx.for_workspace(workspace)) {
        Availability::Live => {
            let app = app.clone();
            button.on_click(move |_, window, cx| handlers::run(id, &app, workspace, window, cx))
        }
        Availability::Disabled(why) => button
            .disabled(true)
            .tip(shell::disabled(label, commands::reason(why))),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::WorkspaceSummary;
    use ensemblr_core::{Lifecycle, WorkspaceId};

    use super::rows;
    use crate::model::workspaces::Store;
    use crate::model::workspaces::testing::{project_id, workspace, workspace_id};

    #[test]
    fn archived_workspaces_are_listed_newest_first_and_live_ones_not() {
        let mut store = Store::default();
        for (n, lifecycle) in [
            (1, Lifecycle::Archived),
            (2, Lifecycle::Live),
            (3, Lifecycle::Archived),
        ] {
            store.workspaces.insert(
                workspace_id(n),
                WorkspaceSummary {
                    lifecycle,
                    ..workspace(n, 1, "fix-the-login-redirect")
                },
            );
        }
        let listed: Vec<WorkspaceId> = rows(&store, None).iter().map(|row| row.id).collect();
        assert_eq!(listed, [workspace_id(3), workspace_id(1)]);
        assert_eq!(rows(&Store::default(), None), Vec::new());
    }

    #[test]
    fn a_project_s_archive_lists_its_workspaces_alone() {
        let mut store = Store::default();
        for (n, project) in [(1, 1), (2, 2), (3, 1)] {
            store.workspaces.insert(
                workspace_id(n),
                WorkspaceSummary {
                    lifecycle: Lifecycle::Archived,
                    ..workspace(n, project, "fix-the-login-redirect")
                },
            );
        }
        let of = |project| -> Vec<WorkspaceId> {
            rows(&store, Some(project_id(project)))
                .iter()
                .map(|row| row.id)
                .collect()
        };
        assert_eq!(of(1), [workspace_id(3), workspace_id(1)]);
        assert_eq!(of(2), [workspace_id(2)]);
        assert_eq!(of(3), Vec::<WorkspaceId>::new());
    }
}
