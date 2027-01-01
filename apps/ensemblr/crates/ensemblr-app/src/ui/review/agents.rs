//! The Agents tab (ADR 0160): the Workspace's Sessions, open and recently
//! closed, as the delegation trees they form (`model::agents`). A row is
//! three lines in a pill: its kind's icon, which the Session's mark
//! replaces while it works, waits or failed, and its name; its Harness's
//! mark, the model and level it runs at and, at the end, how full its
//! context window is; and the last thing it said. Each level of a tree
//! indents one step, with a guide line down the level's edge, so a Manager's
//! Leaves read as its own. The row of the open chat tab takes the selected
//! fill; a closed row is dimmed, says so where the last line would be, and
//! reopens when clicked. Closed rows are hidden until the tab's toggle
//! (`tools`) shows them, a Workspace at a time, while the app runs, as
//! Changes keeps its grouping.
//!
//! An Orchestrator's tree takes one hue (`model::agents`'s `hue`): its rows'
//! icons and guide lines are drawn in it, the same hue its tabs take in the
//! chat tab strip. The indent says the same, so the hue is never alone.
//!
//! A Session that works in a Child worktree carries its mark at the end of
//! its last line, the fork glyph and the child's name, its tooltip what the child
//! is doing; a right click opens its menu (`worktree_mark`, ADR 0208). The
//! rows of Sessions in the root carry nothing, and no row heads a worktree.
//!
//! A click opens the Session's chat tab, reopening a closed one first
//! (`TabsModel::reopen`). The tab is a view of its own that follows the app's
//! Sessions and the Workspace shown, and notifies only when its rows
//! changed, which is also what the panel's tab count follows.

pub(crate) mod dialogs;
mod worktree_mark;

use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_ui::focus::Reach as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tab_strip::Under;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use ensemblr_ui::{icon_size, space};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, ElementId, Entity, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, ParentElement as _, Pixels, Point, Render, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::parts;
use crate::model::agents::worktrees;
use crate::model::agents::{self, AgentRow};
use crate::model::chat::TabKey;
use crate::model::chat::composer::find_model;
use crate::state::app::AppState;
use crate::state::config::ConfigModel;
use crate::state::prefs::Prefs;
use crate::state::review::ReviewState;
use crate::strings::review::agents as words;
use crate::strings::review::panel as panel_words;
use crate::ui::chat::composer::model_label;
use crate::ui::chat::sub_agent::{kind_icon, tree_ink};
use crate::ui::chat::view::ChatTabsView;
use crate::ui::model_picks::mark;
use crate::ui::sidebar::menu::OpenMenu;
use crate::ui::status_mark::{TAB_ICON, tab_icon};

/// How far each level of a tree indents, before [`GUIDE_GAP`]; its guide
/// line runs down the level's last pixel, under its parent's icon.
const INDENT: f32 = 16.;

/// The room after each guide line, so a row's fill never touches its
/// guide. Every level takes it, so a guide stays under its parent's icon.
const GUIDE_GAP: f32 = space::TIGHT;

/// A row's room from the panel's left and right edges.
const INSET: f32 = space::TIGHT;

/// A row's room inside its fill, at the sides.
const PAD: f32 = space::INLINE;

/// The room before the text of a row's second and third lines: under its
/// name, past its icon.
const TEXT_INDENT: f32 = TAB_ICON + space::INLINE;

/// What a closed row's content keeps of its ink.
const CLOSED_OPACITY: f32 = 0.55;

/// What a tree's guide lines keep of its hue: quieter than its icons.
const GUIDE_OPACITY: f32 = 0.5;

/// The tools while Agents shows: how many agents are closed and, while any
/// are, the toggle that shows or hides them, its icon and its word what a
/// click does. None before a Workspace shows, and none while it has no agent
/// at all.
pub(crate) fn tools(tab: &Entity<AgentsTab>, cx: &App) -> Option<AnyElement> {
    let agents = tab.read(cx);
    if agents.is_unused() {
        return None;
    }
    let closed = agents.closed;
    let review = agents.review.clone();
    let state = review.read(cx);
    let workspace = state.shown().workspace?;
    let showing = state.view().show_closed_agents;
    let (icon, tip, word) = if showing {
        (
            IconName::EyeOff,
            panel_words::HIDE_CLOSED_AGENTS,
            panel_words::HIDE,
        )
    } else {
        (
            IconName::Eye,
            panel_words::SHOW_CLOSED_AGENTS,
            panel_words::SHOW,
        )
    };
    let toggle = (closed > 0).then(|| {
        Button::new("agents-closed")
            .probe("agents-closed")
            .ghost()
            .dense()
            .flex_none()
            .icon(icon)
            .label(word)
            .accessibility_label(tip)
            .tip(tip)
            .on_click(move |_, _, cx| {
                review.update(cx, |review, cx| {
                    review.update_view(workspace, |view| view.show_closed_agents = !showing, cx);
                });
            })
            .into_any_element()
    });
    let note = parts::island_note(panel_words::closed_agents(closed), cx);
    Some(parts::island_row(note, toggle.into_iter().collect()).into_any_element())
}

/// The Agents tab.
pub(crate) struct AgentsTab {
    review: Entity<ReviewState>,
    app: Entity<AppState>,
    /// Where a click opens a Session's tab: the chat tabs of the Workspace
    /// shown.
    chat: Entity<ChatTabsView>,
    /// The Workspace the rows are of.
    workspace: Option<WorkspaceId>,
    /// The Sessions, each marked with the worktree it runs in (phase 21).
    rows: Vec<AgentRow>,
    /// A row's open menu.
    menu: Option<OpenMenu>,
    /// There are no rows only because the closed ones are hidden.
    all_hidden: bool,
    /// How many are closed, shown or not.
    closed: usize,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl AgentsTab {
    /// The tab for `review`'s Workspace, opening Sessions in `chat`.
    pub(crate) fn new(
        review: Entity<ReviewState>,
        chat: Entity<ChatTabsView>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let app = review.read(cx).app().clone();
        let mut subscriptions = vec![
            // The Workspace shown, and the Sessions and the open tab.
            cx.observe(&review, |this, _, cx| this.follow(cx)),
            cx.observe(&app, |this, _, cx| this.follow(cx)),
        ];
        // The catalogue names the models the rows run on, once it loads.
        if let Some(config) = Prefs::get(cx).map(|prefs| prefs.config.clone()) {
            subscriptions.push(cx.observe(&config, |_, _, cx| cx.notify()));
        }
        let mut tab = Self {
            review,
            app,
            chat,
            workspace: None,
            rows: Vec::new(),
            menu: None,
            all_hidden: false,
            closed: 0,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        tab.relayout(cx);
        tab.want_catalogue(cx);
        tab
    }

    /// How many of its Sessions are open: the panel's tab count.
    pub(crate) fn open_count(&self) -> usize {
        agents::open_count(&self.rows)
    }

    /// How many of its Sessions are closed, shown or not: the island's count.
    pub(crate) const fn closed_count(&self) -> usize {
        self.closed
    }

    /// Whether the Workspace shown has no agent at all, open or closed, when
    /// the tab has no tools to offer.
    fn is_unused(&self) -> bool {
        self.open_count() == 0 && self.closed == 0
    }

    /// Takes in what changed, and redraws only if it changed the rows.
    fn follow(&mut self, cx: &mut Context<'_, Self>) {
        if self.relayout(cx) {
            self.want_catalogue(cx);
            cx.notify();
        }
    }

    /// Asks for the models' catalogue, which names the rows' models, while
    /// there are rows and it hasn't come; the config's observer draws
    /// again when it arrives. `load_catalogue` asks once at a time.
    fn want_catalogue(&self, cx: &mut Context<'_, Self>) {
        if self.rows.is_empty() {
            return;
        }
        let Some(config) = Prefs::get(cx).map(|prefs| prefs.config.clone()) else {
            return;
        };
        if config.read(cx).catalogue().is_none() {
            config.update(cx, ConfigModel::load_catalogue);
        }
    }

    /// Works the rows out again for the Workspace shown; whether they are
    /// other than they were.
    fn relayout(&mut self, cx: &App) -> bool {
        let state = self.review.read(cx);
        let workspace = state.shown().workspace;
        let show_closed = state.view().show_closed_agents;
        let app = state.app().read(cx);
        let refusals = state.merge_refusals();
        let rows_of = |show_closed| {
            workspace
                .map(|workspace| {
                    worktrees::rows(app.store(), app.chat(), workspace, show_closed, refusals)
                })
                .unwrap_or_default()
        };
        let rows = rows_of(show_closed);
        let closed = workspace.map_or(0, |workspace| {
            agents::closed_count(app.store(), app.chat(), workspace)
        });
        let all_hidden = rows.is_empty() && !show_closed && closed > 0;
        if self.workspace == workspace
            && self.rows == rows
            && self.all_hidden == all_hidden
            && self.closed == closed
        {
            return false;
        }
        self.closed = closed;
        self.workspace = workspace;
        self.rows = rows;
        self.all_hidden = all_hidden;
        true
    }

    /// What each row's model line says, from the catalogue: nothing until
    /// it has loaded, so a raw model id never shows in place of its name.
    fn model_lines(&self, cx: &App) -> Vec<String> {
        let catalogue = Prefs::get(cx).and_then(|prefs| prefs.config.read(cx).catalogue());
        self.rows
            .iter()
            .map(|row| {
                catalogue.map_or_else(String::new, |catalogue| {
                    let model = row.model.as_deref();
                    model_label(find_model(catalogue, model), model, row.thinking)
                })
            })
            .collect()
    }

    /// One row: its guides, then its pill.
    fn row(
        &self,
        row: &AgentRow,
        model: String,
        workspace: WorkspaceId,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let guide = row.hue.map_or(cx.theme().border, |hue| {
            tree_ink(hue, cx).opacity(GUIDE_OPACITY)
        });
        let guides = (0..row.depth).map(|_| {
            div()
                .w(px(INDENT))
                .flex_none()
                .border_r_1()
                .border_color(guide)
        });
        // Rows sit TIGHT apart, half of it above and half below each fill,
        // so the guides run unbroken from row to row.
        h_flex()
            .items_stretch()
            .w_full()
            .px(px(INSET))
            .gap(px(GUIDE_GAP))
            .children(guides)
            .child(self.pill(row, model, workspace, cx))
            .into_any_element()
    }

    /// A row's second line: its Harness's mark, its model and level, the
    /// live work's marks and how full its context is. The marks share this
    /// line with Context so the last activity line keeps its room.
    fn meta_line(row: &AgentRow, model: String, cx: &App) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        h_flex()
            .w_full()
            .pl(px(TEXT_INDENT))
            .gap_1()
            .text_small()
            .text_color(muted)
            .child(mark(row.harness).icon().size(px(icon_size::META)))
            .child(div().flex_1().min_w_0().truncate().child(model))
            .children(crate::ui::activity_marks::mark(
                format!("agent-activity-{}", row.session.uuid()),
                row.activity,
                cx,
            ))
            .children(row.context.map(|percent| {
                div()
                    .flex_none()
                    .ml_2()
                    .font_features(parts::tnum())
                    .child(words::context(percent))
            }))
    }

    /// A row's last line, the worktree's mark at its end. The last line
    /// gives way to it, and the mark alone still gets a line.
    fn said_line(
        row: &AgentRow,
        last: Option<SharedString>,
        muted: gpui::Hsla,
        cx: &App,
    ) -> Option<gpui::Div> {
        (last.is_some() || row.child.is_some()).then(|| {
            h_flex()
                .w_full()
                .pl(px(TEXT_INDENT))
                .gap_2()
                .text_small()
                .text_color(muted)
                .child(div().flex_1().min_w_0().truncate().children(last))
                .children(
                    row.child
                        .as_ref()
                        .map(|child| worktree_mark::mark(child, cx)),
                )
        })
    }

    /// A row's pill: the three lines on the fill that says whether it is
    /// the open tab, and the click that opens it.
    fn pill(
        &self,
        row: &AgentRow,
        model: String,
        workspace: WorkspaceId,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let (foreground, muted) = (theme.foreground, theme.muted_foreground);
        let (hover, selected) = (Fill::Hover.color(cx), Fill::Selected.color(cx));
        let icon_ink = match row.hue {
            Some(hue) => tree_ink(hue, cx),
            None if row.open_tab => foreground,
            None => muted,
        };
        let group = SharedString::from(format!("agent-row-{}", row.session.uuid()));
        let under = Under::tab(row.open_tab, theme.background, None, cx);
        let under = Under {
            pressed: under.hover,
            ..under
        };
        let name = h_flex()
            .w_full()
            .gap_2()
            .child(tab_icon(
                kind_icon(row.kind),
                row.mark,
                icon_ink,
                (under, Some(group.clone())),
                cx,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_body()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(foreground)
                    .child(SharedString::from(row.name.clone())),
            );
        let runs_on = Self::meta_line(row, model, cx);
        let last: Option<SharedString> = if row.closed {
            Some(words::CLOSED.into())
        } else {
            Some(row.last_line.clone())
                .filter(|line| !line.is_empty())
                .map(Into::into)
        };
        let said = Self::said_line(row, last, muted, cx);
        let (chat, session, closed) = (self.chat.clone(), row.session, row.closed);
        let menu = row
            .child
            .as_ref()
            .is_some_and(|child| !child.acts().is_empty());
        v_flex()
            .id(ElementId::from(group.clone()))
            .group(group)
            .relative()
            .flex_1()
            .min_w_0()
            .my(px(space::TIGHT / 2.))
            .px(px(PAD))
            .py(px(space::TIGHT))
            .rounded_md()
            .cursor_pointer()
            .when(row.open_tab, |pill| pill.bg(selected))
            .when(!row.open_tab, |pill| {
                pill.hover(move |style| style.bg(hover))
            })
            .child(
                v_flex()
                    .w_full()
                    .min_w_0()
                    .when(row.closed, |lines| lines.opacity(CLOSED_OPACITY))
                    .child(name)
                    .child(runs_on)
                    .children(said),
            )
            .when(row.closed, |pill| pill.tip(words::REOPEN))
            .when(menu, |pill| {
                pill.on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        this.open_row_menu(session, event.position, window, cx);
                    }),
                )
            })
            .on_click(move |_, _, cx| {
                let Some(tabs) = chat.read(cx).current().cloned() else {
                    return;
                };
                if tabs.read(cx).workspace() != workspace {
                    return;
                }
                tabs.update(cx, |tabs, cx| {
                    if closed {
                        tabs.reopen(session, cx);
                    } else {
                        tabs.activate(TabKey::Session(session), cx);
                    }
                });
            })
            .reachable()
    }
}

impl AgentsTab {
    /// Opens `session`'s row menu at `at`: its child worktree's Merge, Open
    /// terminal here, Reveal and Discard; nothing for a row without a live
    /// child.
    fn open_row_menu(
        &mut self,
        session: SessionId,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(workspace) = self.workspace else {
            return;
        };
        let Some(child) = self
            .rows
            .iter()
            .find(|row| row.session == session)
            .and_then(|row| row.child.clone())
            .filter(|child| !child.acts().is_empty())
        else {
            return;
        };
        let reach = worktree_mark::Reach {
            workspace,
            review: self.review.clone(),
            app: self.app.clone(),
        };
        self.menu = Some(OpenMenu::open(
            at,
            window,
            cx,
            move |popup, window, cx| worktree_mark::menu(popup, &child, &reach, window, cx),
            |this: &mut Self, cx| {
                this.menu = None;
                cx.notify();
            },
        ));
        cx.notify();
    }
}

impl Render for AgentsTab {
    /// The tab: its rows, or why it has none, worked out again only if a
    /// change came since (so a view drawn before its observer ran still shows
    /// the latest). The rows start below the tools and scroll under them;
    /// without any agent there are no tools and no room for them.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        self.relayout(cx);
        let room = (!self.is_unused()).then_some(parts::TOOLS_ROOM);
        let Some(workspace) = self.workspace.filter(|_| !self.rows.is_empty()) else {
            let empty = if self.all_hidden {
                words::ALL_CLOSED_HIDDEN
            } else {
                words::EMPTY
            };
            return div()
                .when(room.is_some(), |empty| empty.pt(parts::PADDED_TOOLS_ROOM))
                .child(parts::quiet(empty, cx).pt_3().probe("agents-empty"))
                .into_any_element();
        };
        let mut models = self.model_lines(cx).into_iter();
        let rows: Vec<AnyElement> = self
            .rows
            .iter()
            .map(|row| self.row(row, models.next().unwrap_or_default(), workspace, cx))
            .collect();
        div()
            .relative()
            .size_full()
            .child(
                v_flex()
                    .id("agents-tab")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .py_1()
                    .when_some(room, |list, room| list.pt(room - px(space::TIGHT / 2.)))
                    .children(rows),
            )
            .children(parts::island_shade(self.scroll.offset().y, room, cx))
            .child(parts::pane_bar(&self.scroll, room))
            .children(self.menu.as_ref().map(OpenMenu::render))
            .into_any_element()
    }
}
