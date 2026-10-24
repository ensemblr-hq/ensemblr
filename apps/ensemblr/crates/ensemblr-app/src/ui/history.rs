//! Archived Workspaces, with Restore and Delete (phase 7 Q5, Builder A): a
//! virtualized list, newest first, each row the Workspace's name, its
//! Project and branch, and what it had changed. The rows are worked out
//! when the summaries' revision changes, never in `render`.

use std::rc::Rc;

use ensemblr_core::{Lifecycle, WorkspaceId};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, Entity, FontFeatures, FontWeight, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Window, div, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};

use crate::command::menus::{Entry, entries};
use crate::command::{Availability, CommandId, Ctx, MenuPlace, availability, handlers};
use crate::model::Connection;
use crate::model::workspaces::Store;
use crate::state::app::AppState;
use crate::state::layout::SavedLayout;
use crate::strings::{commands, shell};

/// A row's height: two lines (the design language, §2.8).
const ROW: f32 = 44.;

/// The widest the list runs: a list of names and a few figures reads
/// badly stretched across a wide window.
const MAX_WIDTH: f32 = 880.;

/// The changes' column, so the figures share one right edge.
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

/// The archived Workspaces in `store`, newest first: ids are UUID v7, so
/// by creation.
pub(crate) fn rows(store: &Store) -> Vec<Row> {
    let mut rows: Vec<Row> = store
        .workspaces()
        .filter(|workspace| workspace.lifecycle == Lifecycle::Archived)
        .map(|workspace| Row {
            id: workspace.id,
            name: workspace.name.to_string().into(),
            project: store
                .project(workspace.project)
                .map(|project| project.name.to_string().into()),
            branch: workspace.branch.to_string().into(),
            changes: workspace
                .changes
                .filter(|totals| totals.files > 0)
                .map(|totals| shell::changes(totals.files, totals.added, totals.removed).into()),
        })
        .collect();
    rows.reverse();
    rows
}

/// What History's rows were made for: the summaries' revision and the
/// connection, which the rows' actions follow.
fn made_for(app: &AppState) -> (u64, Connection) {
    (app.store().revision(), app.connection())
}

/// History's view.
pub(crate) struct HistoryView {
    app: Entity<AppState>,
    rows: Rc<[Row]>,
    /// The summaries' revision and the connection the rows were made for:
    /// the actions follow the connection.
    made_for: Option<(u64, Connection)>,
    _subscription: Subscription,
}

impl HistoryView {
    /// History of `app`'s Workspaces, following it.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let subscription = cx.observe(&app, |this, _, cx| this.refresh(cx));
        let state = app.read(cx);
        let (made_for, rows) = (made_for(state), rows(state.store()).into());
        Self {
            app,
            rows,
            made_for: Some(made_for),
            _subscription: subscription,
        }
    }

    /// Works the rows out again if the summaries or the connection changed.
    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let made_for = made_for(app);
        if self.made_for == Some(made_for) {
            return;
        }
        let connection_changed = self.made_for.map(|(_, was)| was) != Some(made_for.1);
        self.made_for = Some(made_for);
        let rows = rows(app.store());
        if *self.rows != *rows || connection_changed {
            self.rows = Rc::from(rows);
            cx.notify();
        }
    }
}

impl Render for HistoryView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let rows = Rc::clone(&self.rows);
        // Restore and Delete don't depend on the layout, only on the
        // connection and the row's Workspace.
        let ctx = Ctx::of(self.app.read(cx), &SavedLayout::default(), true);
        let app = self.app.clone();
        let count = rows.len();
        let muted = cx.theme().muted_foreground;
        v_flex().size_full().items_center().px_6().child(
            v_flex()
                .size_full()
                .max_w(px(MAX_WIDTH))
                .child(
                    v_flex()
                        .flex_none()
                        .pt_6()
                        .pb_3()
                        .gap_0p5()
                        .child(
                            div()
                                .text_size(px(20.))
                                .line_height(px(29.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(shell::view(crate::model::View::History)),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(muted)
                                .child(shell::archived(count)),
                        ),
                )
                .when(count == 0, |column| {
                    column.child(
                        div()
                            .mt_2()
                            .max_w(px(520.))
                            .text_size(px(14.))
                            .text_color(muted)
                            .child(shell::NOTHING_ARCHIVED),
                    )
                })
                .when(count > 0, |column| {
                    column.child(
                        uniform_list("history", count, move |range, _, cx| {
                            rows.get(range)
                                .unwrap_or_default()
                                .iter()
                                .map(|row| history_row(row, &ctx, &app, cx))
                                .collect()
                        })
                        .flex_1()
                        .pb_4(),
                    )
                }),
        )
    }
}

/// One archived Workspace: its name over its Project and branch, what it
/// had changed, and its actions from the command table.
fn history_row(row: &Row, ctx: &Ctx, app: &Entity<AppState>, cx: &App) -> impl IntoElement + use<> {
    let muted = cx.theme().muted_foreground;
    h_flex()
        .w_full()
        .h(px(ROW))
        .gap_4()
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .child(row.name.clone()),
                )
                .child(
                    h_flex()
                        .min_w_0()
                        .gap_1p5()
                        .text_size(px(12.))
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
                ),
        )
        .child(
            div()
                .w(px(CHANGES_WIDTH))
                .flex_none()
                .text_right()
                .text_size(px(12.))
                .text_color(muted)
                .font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])))
                .child(row.changes.clone().unwrap_or_else(|| "—".into())),
        )
        .child(
            h_flex().flex_none().gap_1().children(
                entries(MenuPlace::Archived)
                    .into_iter()
                    .filter_map(|entry| match entry {
                        Entry::Command(id) => Some(action(id, row.id, ctx, app)),
                        _ => None,
                    }),
            ),
        )
}

/// One of a row's actions, run on its own Workspace; one that can't run now
/// shows disabled, with the reason (ADR 0116). Delete stays a neutral ghost
/// here: six red labels down the list would make red a texture, so its
/// dialog is the one place it fills red.
fn action(id: CommandId, workspace: WorkspaceId, ctx: &Ctx, app: &Entity<AppState>) -> Button {
    let label = commands::label(id);
    let button = Button::new(SharedString::from(format!("{id:?}-{workspace}")))
        .small()
        .ghost()
        .label(label);
    match availability(id, &ctx.for_workspace(workspace)) {
        Availability::Live => {
            let app = app.clone();
            button.on_click(move |_, window, cx| handlers::run(id, &app, workspace, window, cx))
        }
        Availability::Disabled(why) => button
            .disabled(true)
            .tooltip(shell::disabled(label, commands::reason(why))),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::WorkspaceSummary;
    use ensemblr_core::{Lifecycle, WorkspaceId};

    use super::rows;
    use crate::model::workspaces::Store;
    use crate::ui::landing::tests::summary;

    fn id(n: u8) -> WorkspaceId {
        format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{n:02x}")
            .parse()
            .unwrap()
    }

    #[test]
    fn archived_workspaces_are_listed_newest_first_and_live_ones_not() {
        let mut store = Store::default();
        for (n, lifecycle) in [
            (1, Lifecycle::Archived),
            (2, Lifecycle::Live),
            (3, Lifecycle::Archived),
        ] {
            store.workspaces.insert(
                id(n),
                WorkspaceSummary {
                    id: id(n),
                    lifecycle,
                    ..summary()
                },
            );
        }
        let listed: Vec<WorkspaceId> = rows(&store).iter().map(|row| row.id).collect();
        assert_eq!(listed, [id(3), id(1)]);
        assert_eq!(rows(&Store::default()), Vec::new());
    }
}
