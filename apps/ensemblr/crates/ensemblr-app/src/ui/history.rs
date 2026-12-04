//! Archived Workspaces, with Restore and Delete (phase 7 Q5, Builder A): a
//! virtualized list, newest first, each row the Workspace's name, its
//! Project and branch, and what it had changed. The rows are worked out
//! when the summaries' revision changes, never in `render`. Each row has a
//! box to tick it, and the bar over them deletes the ticked ones at once. A
//! row locked against bulk deletion can't be ticked (ADR 0230).

mod bar;
mod selection;

use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use std::collections::BTreeMap;
use std::rc::Rc;

use ensemblr_core::{Lifecycle, ProjectId, WorkspaceId};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, Entity, FontFeatures, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, UniformListScrollHandle, WeakEntity, Window, div, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::checkbox::Checkbox;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, h_flex, v_flex};

use self::selection::{Selection, can_tick, tickable};

use crate::command::menus::{Entry, entries};
use crate::command::{Availability, CommandId, Ctx, MenuPlace, availability, handlers};
use crate::model::Connection;
use crate::model::work_state::{Busy, Standing};
use crate::model::workspaces::Store;
use crate::state::app::AppState;
use crate::state::layout::SavedLayout;
use crate::strings::{commands, shell};
use crate::ui::fixed_top::FixedTop;

/// A row's height: two lines (the design language, §2.8).
const ROW: f32 = ensemblr_ui::space::rows::TWO_LINE;

/// The hairline over every row but the first.
const RULE: f32 = 1.;

/// The space on each side of a hairline, so filled rows sit apart.
const ROW_GAP: f32 = ensemblr_ui::space::TIGHT / 2.;

/// Between a box and its words, in the rows and the bar over them alike,
/// so the names and "3 selected" share one left edge.
const TICK_GAP: f32 = ensemblr_ui::space::STACK;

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
    /// Locked against bulk deletion.
    locked: bool,
}

/// The archived Workspaces in `store`, of `project` alone when it is
/// given, newest first: ids are UUID v7, so by creation.
///
/// A Workspace archived with nothing changed says so, so its slot isn't a
/// hole.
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
            changes: workspace.changes.map(|totals| {
                if totals.files > 0 {
                    shell::changes(totals.files, totals.added, totals.removed).into()
                } else {
                    shell::NO_CHANGES.into()
                }
            }),
            locked: workspace.locked,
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
    /// The rows ticked for Delete N; only rows shown, unlocked and not busy.
    selection: Selection,
    scroll: UniformListScrollHandle,
    /// The title block and, over any rows, the bar.
    top: FixedTop,
    _subscriptions: [Subscription; 2],
}

impl HistoryView {
    /// History of `app`'s Workspaces, following it.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let subscriptions = [
            cx.observe(&app, |this, _, cx| this.refresh(cx)),
            cx.observe_self(|this, cx| this.tell_ticked(cx)),
        ];
        let state = app.read(cx);
        let made_for = made_for(state);
        let rows = rows(state.store(), made_for.2).into();
        let busy = state.busy_workspaces();
        Self {
            app,
            rows,
            made_for: Some(made_for),
            busy,
            selection: Selection::default(),
            scroll: UniformListScrollHandle::new(),
            top: FixedTop::default(),
            _subscriptions: subscriptions,
        }
    }

    /// How far down History's fixed top reaches: its title block and the
    /// bar, once drawn. A toast floats below it.
    pub(crate) fn top_height(&self) -> Option<f32> {
        self.top.height()
    }

    /// Tells the app which rows are ticked, for the commands that act on
    /// them from outside the view, as the palette's Lock does.
    fn tell_ticked(&self, cx: &mut Context<'_, Self>) {
        let ticked: Vec<WorkspaceId> = self.selection.ids().collect();
        self.app.update(cx, |app, cx| app.tick_history(ticked, cx));
    }

    /// Works the rows out again if the summaries or the connection changed,
    /// draws again when a Workspace starts or stops being busy, and lets go
    /// of the ticks on rows that went, turned busy or were locked.
    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        let busy = self.app.read(cx).busy_workspaces();
        if busy != self.busy {
            self.busy = busy;
            cx.notify();
        }
        self.remake_rows(cx);
        let pruned = self.selection.pruned(&self.tickable());
        if pruned != self.selection {
            self.selection = pruned;
            cx.notify();
        }
    }

    /// The rows again, if what they were made for changed. A History
    /// narrowed to another Project starts with nothing ticked.
    fn remake_rows(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let made_for = made_for(app);
        if self.made_for == Some(made_for) {
            return;
        }
        let context_changed = self.made_for.is_none_or(|(_, connection, project)| {
            (connection, project) != (made_for.1, made_for.2)
        });
        if self
            .made_for
            .is_some_and(|(_, _, project)| project != made_for.2)
        {
            self.selection = Selection::default();
        }
        self.made_for = Some(made_for);
        let rows = rows(app.store(), made_for.2);
        if *self.rows != *rows || context_changed {
            self.rows = Rc::from(rows);
            cx.notify();
        }
    }

    /// The rows that can be ticked ([`tickable`]).
    fn tickable(&self) -> Vec<WorkspaceId> {
        tickable(&self.rows, &self.busy)
    }

    /// Ticks `workspace`'s row, or unticks it; a row that can't be ticked
    /// stays as it is.
    fn toggle(&mut self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        if !self.tickable().contains(&workspace) {
            return;
        }
        self.selection = self.selection.toggled(workspace);
        cx.notify();
    }

    /// The select-all box, clicked: every row, or none when every row was.
    fn select_all_clicked(&mut self, cx: &mut Context<'_, Self>) {
        self.selection = self.selection.select_all_clicked(&self.tickable());
        cx.notify();
    }

    /// Unticks every row: after Delete N, and on Escape.
    pub(crate) fn clear_selection(&mut self, cx: &mut Context<'_, Self>) {
        if !self.selection.is_empty() {
            self.selection = Selection::default();
            cx.notify();
        }
    }

    /// Ticks the rows at `rows`, for the scenes.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn tick_rows(&mut self, rows: &[usize], cx: &mut Context<'_, Self>) {
        let ids: Vec<WorkspaceId> = rows
            .iter()
            .filter_map(|at| self.rows.get(*at))
            .map(|row| row.id)
            .collect();
        for id in ids {
            self.toggle(id, cx);
        }
    }
}

impl Render for HistoryView {
    /// Draws History with `cx` and returns its element tree.
    ///
    /// It is laid out as a Settings page is, so the two share a left edge: the
    /// same column, its title and rows' words inset to a card's edge, and the
    /// list's scrollbar at the page's edge, clear of the column. Restore and
    /// Delete don't depend on the layout, only on the connection and the row's
    /// Workspace. With nothing archived, the sidebar's History mark, what that
    /// means and where an archived Workspace comes back are centred in the free
    /// page.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        use ensemblr_ui::settings_parts::PAGE_WIDTH;
        use ensemblr_ui::space;
        let rows = Rc::clone(&self.rows);
        let ctx = Ctx::of(self.app.read(cx), &SavedLayout::default(), true, cx);
        let app = self.app.clone();
        let view = cx.entity().downgrade();
        let selection = Rc::new(self.selection.clone());
        let tickable = self.tickable();
        let count = rows.len();
        let bar = (count > 0).then(|| bar::bar(&selection, &tickable, &ctx, &app, &view, cx));
        let muted = cx.theme().muted_foreground;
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
                        self.top.measure(
                            v_flex()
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
                                .children(bar),
                            cx,
                        ),
                    )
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
                                rows.get(range)
                                    .unwrap_or_default()
                                    .iter()
                                    .map(|row| {
                                        let ticked = selection.contains(row.id);
                                        history_row(row, ticked, &ctx, &app, &view, cx)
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

/// One archived Workspace: its box, its name over its Project and branch,
/// what it had changed, and its actions from the command table, under a
/// hairline inset to the words, the whole row filled under the pointer and
/// while ticked. The first row's hairline sets the rows off from the bar.
fn history_row(
    row: &Row,
    ticked: bool,
    ctx: &Ctx,
    app: &Entity<AppState>,
    view: &WeakEntity<HistoryView>,
    cx: &App,
) -> impl IntoElement + use<> {
    let card = ensemblr_ui::space::CARD;
    let rule = div()
        .flex_none()
        .h(px(RULE))
        .mx(px(card))
        .bg(cx.theme().border);
    v_flex()
        .w_full()
        .pt(px(ROW_GAP))
        .gap(px(ROW_GAP))
        .child(rule)
        .child(row_body(row, ticked, ctx, app, view, cx))
}

/// [`history_row`]'s content, below its hairline. A click anywhere but on
/// its actions ticks it, as its box does; a row that is locked or being
/// restored or deleted can't be ticked, and takes only the quiet fill that
/// says where the pointer is.
///
/// The box stops its click, or the row under it would tick it back, and it
/// sits in a slot of its own, since a disabled box can't say why it is. The
/// changes are left out when the count isn't known: a lone dash reads as a
/// value.
fn row_body(
    row: &Row,
    ticked: bool,
    ctx: &Ctx,
    app: &Entity<AppState>,
    view: &WeakEntity<HistoryView>,
    cx: &App,
) -> impl IntoElement + use<> {
    let group = SharedString::from(format!("history-row-{}", row.id));
    let busy = ctx.busy.get(&row.id).copied();
    let can_tick = can_tick(row, &ctx.busy);
    let id = row.id;
    let toggle = {
        let view = view.clone();
        move |cx: &mut App| {
            if let Some(view) = view.upgrade() {
                view.update(cx, |view, cx| view.toggle(id, cx));
            }
        }
    };
    let tick = {
        let toggle = toggle.clone();
        Checkbox::new(SharedString::from(format!("history-tick-{id}")))
            .debug_selector(move || format!("history-tick-{id}"))
            .checked(ticked)
            .disabled(!can_tick)
            .accessibility_label(row.name.clone())
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                toggle(cx);
            })
    };
    let tick = h_flex()
        .id(SharedString::from(format!("history-tick-slot-{id}")))
        .probe(format!("history-tick-slot-{id}"))
        .flex_none()
        .when(row.locked, |slot| slot.tip(shell::LOCKED_NO_TICK))
        .child(tick);
    let (fill, hover) = match (ticked, can_tick) {
        (true, _) => (Some(Fill::Selected), Fill::SelectedHover),
        (false, false) => (None, Fill::Quiet),
        (false, true) => (None, Fill::Hover),
    };
    h_flex()
        .id(group.clone())
        .debug_selector(move || format!("history-row-{id}"))
        .group(group.clone())
        .w_full()
        .h(px(ROW))
        .px(px(ensemblr_ui::space::CARD))
        .gap_4()
        .rounded_md()
        .when_some(fill, |row, fill| row.bg(fill.color(cx)))
        .hover(|row| row.bg(hover.color(cx)))
        .when(can_tick, |row| row.on_click(move |_, _, cx| toggle(cx)))
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap(px(TICK_GAP))
                .child(tick)
                .child(identity(row, busy, app, cx)),
        )
        .child(actions(row, &group, ctx, app, cx))
        .child(
            div()
                .w(px(CHANGES_WIDTH))
                .flex_none()
                .text_right()
                .text_small()
                .text_color(ensemblr_ui::ink::meta(cx))
                .font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])))
                .children(row.changes.clone()),
        )
}

/// A row's name over its Project and branch; while it is restored or
/// deleted, a spinner and what runs in place of where it came from.
fn identity(
    row: &Row,
    busy: Option<Busy>,
    app: &Entity<AppState>,
    cx: &App,
) -> impl IntoElement + use<> {
    let muted = ensemblr_ui::ink::meta(cx);
    let work = busy.map(|busy| {
        h_flex()
            .min_w_0()
            .gap_2()
            .child(crate::ui::status_mark::busy_glyph(cx))
            .children(crate::ui::status_mark::work_line(Standing::Busy(busy), cx))
    });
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
                            .min_w(px(48.))
                            .truncate()
                            .font_family(cx.theme().mono_font_family.clone())
                            .child(row.branch.clone()),
                    )
                    .children(crate::ui::move_to::banner::history_line(app, row.id, cx)),
            )
        })
}

/// A row's actions from the command table, shown under the pointer or the
/// keyboard so the list reads as names, not as a column of buttons; a locked
/// row's lock stays, so the list says which rows are. Their box keeps a
/// click from ticking the row too (`docs/gpui.md`, Clicks and drags), its
/// waiting actions' included.
fn actions(
    row: &Row,
    group: &SharedString,
    ctx: &Ctx,
    app: &Entity<AppState>,
    cx: &App,
) -> impl IntoElement + use<> {
    let (workspace, locked) = (row.id, row.locked);
    h_flex()
        .id(SharedString::from(format!("history-actions-{workspace}")))
        .debug_selector(move || format!("history-actions-{workspace}"))
        .flex_none()
        .gap_1()
        .on_click(|_, _, cx| cx.stop_propagation())
        .children(
            entries(MenuPlace::Archived)
                .into_iter()
                .filter_map(|entry| match entry {
                    Entry::Command(id) => {
                        let lock = id == CommandId::LockWorkspace;
                        let button = if lock {
                            lock_toggle(workspace, locked, ctx, app)
                        } else {
                            action(id, workspace, ctx, app, cx)
                        };
                        Some(
                            crate::ui::reveal::Reveal::new(
                                SharedString::from(format!("history-{id:?}-{workspace}")),
                                group.clone(),
                                button,
                            )
                            .held(lock && locked),
                        )
                    }
                    _ => None,
                }),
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
    let label = commands::button_label(id);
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
        Availability::Live => runs(button, id, workspace, app),
        Availability::Disabled(why) => button
            .disabled(true)
            .tip(shell::disabled(label, commands::reason(why))),
    }
}

/// A row's lock against bulk deletion (ADR 0230): an icon alone, closed on a
/// locked row and open on one that isn't, its tooltip saying what a click
/// does. One that can't run now shows disabled, with the reason.
fn lock_toggle(workspace: WorkspaceId, locked: bool, ctx: &Ctx, app: &Entity<AppState>) -> Button {
    let id = CommandId::LockWorkspace;
    let (icon, says) = if locked {
        ("icons/lock.svg", shell::UNLOCK.get())
    } else {
        ("icons/lock-open.svg", shell::LOCK.get())
    };
    let availability = availability(id, &ctx.for_archived(workspace));
    let tip = match availability {
        Availability::Live => says.into(),
        Availability::Disabled(why) => shell::disabled(says, commands::reason(why)),
    };
    let button = Button::new(SharedString::from(format!("{id:?}-{workspace}")))
        .debug_selector(move || format!("history-lock-{workspace}"))
        .probe(format!("history-lock-{workspace}"))
        .dense()
        .ghost()
        .icon(Icon::default().path(icon))
        .accessibility_label(says)
        .tip(tip);
    match availability {
        Availability::Live => runs(button, id, workspace, app),
        Availability::Disabled(_) => button.disabled(true),
    }
}

/// `button`, running `id` on `workspace` when clicked.
fn runs(button: Button, id: CommandId, workspace: WorkspaceId, app: &Entity<AppState>) -> Button {
    let app = app.clone();
    button.on_click(move |_, window, cx| handlers::run(id, &app, workspace, window, cx))
}

#[cfg(test)]
mod tests;
