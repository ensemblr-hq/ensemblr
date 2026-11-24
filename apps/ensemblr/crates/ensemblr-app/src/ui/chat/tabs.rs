//! The chat tab strip (phase 8, Builder C; DL §4.1 Chat tab): 36 px; each
//! tab 96 to 220 wide with its icon and label, the close × on hover
//! and on the open tab; what doesn't fit in an "N more" menu that keeps
//! the open tab in the strip; drag to reorder (`MoveSession`), rename in
//! place, and the new tab button. Then the preview tabs (phase 10): a
//! file's name, italic until kept, a double click keeping it, dragged to
//! reorder among themselves. Its own private views go in `tabs/`.
//!
//! A root's tab is followed by its sub-agents' (`model::chat::tabs`), and a
//! hairline divider sets a group that has sub-agents off from its
//! neighbours. A sub-agent's tab is only its kind's icon (a Manager's bot, a
//! Leaf's leaf) until it is the open tab, which also shows its name and,
//! unless it works, the × on hover; it neither drags nor takes a drop. A
//! group's icons are drawn in its tree's hue, the one its rows take in the
//! Agents tab.
//!
//! What it draws is worked out when the tabs or the summaries change, and
//! it notifies only when that changed, so a summary that moves nothing
//! here draws nothing.

mod close;
mod closed;
pub(crate) use close::close_front;
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) use close::question as close_question;
mod tab;

use ensemblr_client::SessionSummary;
use ensemblr_core::SessionId;
use ensemblr_core::activity::Mark;
use ensemblr_core::modes::SessionModes;
use ensemblr_ui::nested::Inner;
use ensemblr_ui::tab_strip;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, AppContext as _, Bounds, Context, DismissEvent, Entity, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Point, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, canvas,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::menu::PopupMenu;
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex};

use crate::model::chat::TabKey;
use crate::model::chat::previews;
use crate::model::chat::sub_agent::{self, Kind};
use crate::model::chat::tabs::{self, Fit, fit, tab_width, tab_width_for};
use crate::state::app::AppState;
use crate::state::chat::tabs::TabsModel;
use crate::strings::chat::tabs as words;
use crate::ui::focus_set::FocusSet;
use crate::ui::sidebar::menu::OpenMenu;

/// The strip's height.
pub(crate) const STRIP_HEIGHT: f32 = tab_strip::STRIP_HEIGHT;

/// What one tab shows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TabFacts {
    /// Its tab.
    pub(crate) key: TabKey,
    /// Its label.
    pub(crate) label: SharedString,
    /// Its mark.
    pub(crate) mark: Mark,
    /// Its Session has entries the user hasn't read.
    pub(crate) unread: bool,
    /// Harness · model · level · context, for a Session's.
    pub(crate) tooltip: Option<SharedString>,
    /// How wide it is with its label (`drawn_width`).
    pub(crate) width: f32,
    /// Plan Mode and AFK (phase 11): a Session's from its summary, a draft
    /// tab's from its draft.
    pub(crate) modes: SessionModes,
    /// What it is in its delegation tree: a sub-agent's tab shows only its
    /// icon until it is the open one.
    pub(crate) kind: Kind,
    /// Its delegation tree's hue, as the Agents tab gives it
    /// (`model::agents::tree_hues`): its icon is drawn in it. `None` for a
    /// chat with no sub-agent and a draft.
    pub(crate) hue: Option<u8>,
    /// It can close: a sub-agent's can't while it works
    /// (`tabs::closable`).
    pub(crate) closable: bool,
    /// A group divider goes before it in the whole order
    /// (`tabs::dividers`): the room `fit` keeps for it.
    pub(crate) divider: bool,
    /// Its group (`tabs::groups`): whether a divider goes before it among
    /// the tabs shown.
    pub(crate) group: tabs::Group,
    /// Where a chat tab dropped on it goes (`tabs::drop_targets`); none on
    /// a draft tab or a sub-agent's inside its group.
    pub(crate) drop: Option<tabs::DropTarget>,
    /// The child worktree its Session runs in, worded for the tip ("Worktree
    /// Auth on you/main--auth"): the fork glyph follows its label. `None`
    /// for a root Session and a draft.
    pub(crate) worktree: Option<SharedString>,
}

impl TabFacts {
    /// How wide it draws: its label's width, or its icon's alone for a
    /// sub-agent's tab that isn't `expanded` (the open tab, or the one being
    /// renamed).
    pub(crate) const fn drawn_width(&self, expanded: bool) -> f32 {
        tabs::shown_width(self.kind, expanded, self.width)
    }

    /// How much of the strip it takes: [`Self::drawn_width`], and the room
    /// of the divider before it.
    const fn slot_width(&self, expanded: bool) -> f32 {
        tabs::slot_width(self.kind, expanded, self.width, self.divider)
    }
}

/// What one preview tab shows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PreviewFacts {
    /// Its file's name.
    pub(crate) label: SharedString,
    /// The file's whole path.
    pub(crate) path: SharedString,
    /// Kept: the next file doesn't take its place.
    pub(crate) kept: bool,
    /// How wide it is.
    pub(crate) width: f32,
}

/// One Workspace's tab strip.
pub(crate) struct TabStrip {
    tabs: Entity<TabsModel>,
    app: Entity<AppState>,
    facts: Vec<TabFacts>,
    /// The chat tab in front, unless a preview tab is.
    active: Option<TabKey>,
    previews: Vec<PreviewFacts>,
    /// The preview tab in front.
    preview: Option<usize>,
    /// The strip's width, as it last drew.
    width: f32,
    /// A tab's menu, while open.
    menu: Option<OpenMenu>,
    /// Where each chat tab in the strip drew last, for its menu's place.
    placed: Vec<(TabKey, Bounds<Pixels>)>,
    /// The "N more" menu, while open.
    more: Option<Entity<PopupMenu>>,
    /// The Workspace's closed tabs, newest first (`closed`).
    closed: Vec<crate::model::chat::closed::ClosedTab>,
    /// The Closed tabs list, while open.
    closed_menu: Option<Entity<PopupMenu>>,
    renaming: Option<Renaming>,
    /// Each chat tab's focus, so its close button shows while the keyboard
    /// is on it; the preview tabs', by place.
    focus: FocusSet<TabKey>,
    preview_focus: FocusSet<usize>,
    #[cfg(test)]
    renders: u32,
    _subscriptions: Vec<Subscription>,
}

/// A tab's name being edited in place.
struct Renaming {
    session: SessionId,
    input: Entity<InputState>,
    _events: Subscription,
}

/// Whether `key`'s tab shows its label: it is the `active` tab, or its name
/// is being edited. A sub-agent's tab is its icon alone otherwise.
fn expanded(key: TabKey, active: Option<TabKey>, renaming: Option<&Renaming>) -> bool {
    Some(key) == active || renaming.is_some_and(|renaming| key == TabKey::Session(renaming.session))
}

impl TabStrip {
    /// The strip of `tabs`, its marks and names from `app`'s summaries.
    pub(crate) fn new(
        tabs: Entity<TabsModel>,
        app: Entity<AppState>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let subscriptions = vec![
            cx.observe(&tabs, |this, _, cx| this.refresh(cx)),
            cx.observe(&app, |this, _, cx| this.refresh(cx)),
        ];
        let mut this = Self {
            tabs,
            app,
            facts: Vec::new(),
            active: None,
            previews: Vec::new(),
            preview: None,
            // Every tab, until the strip has drawn once and knows its width.
            width: f32::MAX,
            menu: None,
            placed: Vec::new(),
            more: None,
            closed: Vec::new(),
            closed_menu: None,
            renaming: None,
            focus: FocusSet::default(),
            preview_focus: FocusSet::default(),
            #[cfg(test)]
            renders: 0,
            _subscriptions: subscriptions,
        };
        this.refresh(cx);
        this
    }

    /// Forgets the focus of tabs gone.
    fn keep_focus(&mut self) {
        let keys: Vec<TabKey> = self.facts.iter().map(|facts| facts.key).collect();
        self.focus.keep(|key| keys.contains(key));
        let previews = self.previews.len();
        self.preview_focus.keep(|at| *at < previews);
    }

    /// What each tab shows, worked out again; a notify only if it changed.
    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        let tabs = self.tabs.read(cx);
        let app = self.app.read(cx);
        let store = app.store();
        let order = tabs.order();
        let joined = tabs::joins(order, |session| {
            store
                .sessions
                .get(&session)
                .and_then(|summary| summary.parent)
        });
        let hues = crate::model::agents::tree_hues(store, app.chat(), tabs.workspace());
        let facts: Vec<TabFacts> = order
            .iter()
            .zip(tabs::dividers(&joined))
            .zip(tabs::groups(&joined))
            .zip(tabs::drop_targets(order, &joined))
            .map(|(((key, divider), group), drop)| {
                let summary = match key {
                    TabKey::Session(session) => store.sessions.get(session),
                    TabKey::Draft(_) => None,
                };
                // A branch's tab says so, working, until its summary lands.
                let branching = matches!(key, TabKey::Draft(draft)
                    if app.chat().is_branching(tabs.workspace(), *draft));
                let label = if branching {
                    words::BRANCHING.to_owned()
                } else {
                    words::label(summary).to_owned()
                };
                // Only a chat the user talks to, once its turn ended (ADR 0158).
                let unread = summary.is_some_and(SessionSummary::shows_unread);
                let worktree = summary.and_then(|summary| worktree_line(store, summary));
                let glyph_room = if worktree.is_some() {
                    ensemblr_ui::icon_size::META + ensemblr_ui::space::TIGHT
                } else {
                    0.
                };
                TabFacts {
                    key: *key,
                    width: measured_width(&label, unread, cx) + glyph_room,
                    worktree,
                    label: label.into(),
                    mark: if branching {
                        Mark::Working
                    } else {
                        summary.map_or(Mark::Idle, |summary| tabs::mark(summary.state, unread))
                    },
                    unread,
                    tooltip: summary.map(|summary| words::tooltip(summary).into()),
                    modes: summary.map_or_else(
                        || {
                            app.chat()
                                .drafts
                                .get(key)
                                .map(|draft| draft.modes)
                                .unwrap_or_default()
                        },
                        |summary| summary.modes,
                    ),
                    kind: summary.map_or(Kind::Chat, sub_agent::kind),
                    hue: summary.and_then(|summary| hues.get(&summary.id).copied()),
                    closable: summary.is_none_or(tabs::closable),
                    divider,
                    group,
                    drop,
                }
            })
            .collect();
        let preview = tabs.previews().shown();
        let active = tabs.active().filter(|_| preview.is_none());
        let previews: Vec<PreviewFacts> = tabs
            .previews()
            .tabs()
            .iter()
            .map(|tab| {
                let (label, path) = previews::label(&tab.preview);
                PreviewFacts {
                    width: measured_width(&label, false, cx),
                    label: label.into(),
                    path: path.into(),
                    kept: tab.kept,
                }
            })
            .collect();
        let closed = tabs.closed_tabs(cx);
        if facts != self.facts
            || active != self.active
            || previews != self.previews
            || preview != self.preview
            || closed != self.closed
        {
            self.facts = facts;
            self.active = active;
            self.previews = previews;
            self.preview = preview;
            if closed.is_empty() {
                self.closed_menu = None;
            }
            self.closed = closed;
            cx.notify();
        }
    }

    /// The tabs that fit, and the rest.
    fn fit(&self) -> Fit {
        let active = self
            .facts
            .iter()
            .position(|facts| Some(facts.key) == self.active);
        let widths: Vec<f32> = self
            .facts
            .iter()
            .map(|facts| {
                let labelled = expanded(facts.key, self.active, self.renaming.as_ref());
                facts.slot_width(labelled)
            })
            .collect();
        // shortcut: preview tabs always show and never go in "N more"; give
        // them an overflow of their own if people keep many open.
        let previews: f32 = self.previews.iter().map(|facts| facts.width).sum();
        // The new tab button's room, and the strip's padding.
        let closed = if self.closed.is_empty() {
            0.
        } else {
            closed::ROOM
        };
        fit(
            &widths,
            self.width - NEW_TAB_ROOM - closed - previews,
            active,
        )
    }

    /// Edits `session`'s name in place.
    pub(crate) fn start_rename(
        &mut self,
        session: SessionId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let name = self
            .facts
            .iter()
            .find(|facts| facts.key == TabKey::Session(session))
            .map(|facts| facts.label.clone())
            .unwrap_or_default();
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(words::RENAME_PLACEHOLDER)
                .default_value(name)
        });
        let events =
            cx.subscribe_in(
                &input,
                window,
                |this, input, event: &InputEvent, _, cx| match event {
                    // Enter and clicking away both keep the name typed;
                    // Esc alone (`tab::rename_field`) keeps the old one.
                    InputEvent::PressEnter { .. } | InputEvent::Blur => {
                        let name = input.read(cx).value().to_string();
                        this.finish_rename(Some(name), cx);
                    }
                    InputEvent::Change | InputEvent::Focus => {}
                },
            );
        // The old name selected, so typing replaces it.
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        self.renaming = Some(Renaming {
            session,
            input,
            _events: events,
        });
        cx.notify();
    }

    /// Ends renaming: `Some` names the tab, `None` keeps its name.
    fn finish_rename(&mut self, name: Option<String>, cx: &mut Context<'_, Self>) {
        let Some(renaming) = self.renaming.take() else {
            return;
        };
        if let Some(name) = name {
            let session = renaming.session;
            self.tabs
                .update(cx, |tabs, cx| tabs.rename(session, &name, cx));
        }
        cx.notify();
    }

    /// Opens the "N more" menu under its button: the tabs that didn't fit.
    fn open_more(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let (more, tabs) = (self.overflow(), self.tabs.clone());
        let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
            tab::more_menu(menu, &more, &tabs, window, cx)
        });
        cx.subscribe_in(&menu, window, |this, _, _: &DismissEvent, _, cx| {
            this.more = None;
            cx.notify();
        })
        .detach();
        menu.focus_handle(cx).focus(window, cx);
        self.more = Some(menu);
        cx.notify();
    }

    /// The tabs that don't fit, in order.
    fn overflow(&self) -> Vec<TabFacts> {
        self.fit()
            .more
            .into_iter()
            .filter_map(|index| self.facts.get(index).cloned())
            .collect()
    }

    /// The strip drew `width` wide: what fits follows, and an open "N
    /// more" menu lists what no longer does.
    fn resized(&mut self, width: f32, window: &mut Window, cx: &mut Context<'_, Self>) {
        if (self.width - width).abs() <= 0.5 {
            return;
        }
        self.width = width;
        if let Some(menu) = self.more.clone() {
            let (more, tabs) = (self.overflow(), self.tabs.clone());
            menu.update(cx, |menu, cx| {
                menu.rebuild(window, cx, move |menu, window, cx| {
                    tab::more_menu(menu, &more, &tabs, window, cx)
                });
            });
        }
        cx.notify();
    }

    /// Opens a tab's own menu under it, left-aligned with it, so it never
    /// covers the tab it acts on: Rename and Close. `at`, the pointer, is
    /// the fallback before the strip has drawn.
    fn open_tab_menu(
        &mut self,
        key: TabKey,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let (tabs, strip) = (self.tabs.clone(), cx.entity().downgrade());
        self.menu = Some(OpenMenu::open(
            menu_place(&self.placed, key, at),
            window,
            cx,
            move |menu, window, cx| tab::tab_menu(menu, key, &tabs, &strip, window, cx),
            |this, cx| {
                this.menu = None;
                cx.notify();
            },
        ));
        cx.notify();
    }

    /// The "N more" button, its menu dropping under it.
    fn more_button(&self, count: usize, cx: &Context<'_, Self>) -> impl IntoElement {
        let open = self.more.clone();
        Popover::new("chat-tabs-more")
            .appearance(false)
            .overlay_closable(false)
            .anchor(Anchor::TopRight)
            // The 24 px trigger sits on the labels' line: the shared gap
            // under it drops the menu below the strip, clear of the
            // underline of the tab in front.
            .offset(gpui::px(ensemblr_ui::parts::POPOVER_OFFSET))
            .trigger(
                Inner::label(
                    "chat-tabs-more-button",
                    words::more(count),
                    Some(Icon::new(IconName::ChevronDown)),
                    tab_strip::CONTROL,
                )
                .selector("chat-tabs-more-button"),
            )
            .open(open.is_some())
            .on_open_change(cx.listener(|this, open: &bool, window, cx| {
                if *open {
                    this.open_more(window, cx);
                } else if this.more.take().is_some() {
                    cx.notify();
                }
            }))
            .when_some(open, |popover, menu| {
                popover.content(move |_, _, _| menu.clone())
            })
    }
}

/// Keeps where the strip's tabs were laid out, `at`. Written only when the
/// tabs moved: gpui-fast draws every view that read the strip again after
/// it is written.
fn keep_placed(
    strip: &gpui::WeakEntity<TabStrip>,
    at: Vec<(TabKey, Bounds<Pixels>)>,
    cx: &mut gpui::App,
) {
    if let Some(strip) = strip.upgrade()
        && strip.read(cx).placed != at
    {
        strip.update(cx, |this, _| this.placed = at);
    }
}

/// Where a tab's menu opens: at the tab's bottom-left corner, below the
/// strip, or at `pointer` for a tab not placed yet.
fn menu_place(
    placed: &[(TabKey, Bounds<Pixels>)],
    key: TabKey,
    pointer: Point<Pixels>,
) -> Point<Pixels> {
    placed
        .iter()
        .find(|(placed, _)| *placed == key)
        .map_or(pointer, |(_, bounds)| bounds.bottom_left())
}

impl TabStrip {
    /// The tabs at `shown`, by index into the facts, drawn in order: each
    /// open, in the corner or after a group divider as its place says.
    fn shown_tabs(
        &mut self,
        shown: Vec<usize>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Vec<AnyElement> {
        let strip = cx.entity().downgrade();
        // A divider draws between two shown tabs of other groups, whatever
        // "N more" holds between them.
        let line = gpui::px(1. / window.scale_factor());
        let shown_groups: Vec<Option<tabs::Group>> = shown
            .iter()
            .map(|index| self.facts.get(*index).map(|facts| facts.group))
            .collect();
        let divided = |at: usize| {
            at.checked_sub(1)
                .and_then(|before| shown_groups.get(before).copied().flatten())
                .zip(shown_groups.get(at).copied().flatten())
                .is_some_and(|(before, after)| tabs::divides(before, after))
        };
        shown
            .into_iter()
            .filter_map(|index| self.facts.get(index).map(|facts| (index, facts)))
            .enumerate()
            .map(|(at, (index, facts))| {
                let renaming = self
                    .renaming
                    .as_ref()
                    .filter(|renaming| facts.key == TabKey::Session(renaming.session))
                    .map(|renaming| renaming.input.clone());
                let handle = self.focus.of(facts.key, cx);
                let focus = tab::Focus::of(&handle, window, cx);
                let place = tab::Place {
                    active: Some(facts.key) == self.active,
                    expanded: expanded(facts.key, self.active, self.renaming.as_ref()),
                    // The first tab sits in the panel's rounded corner.
                    corner: at == 0,
                    divider: divided(at).then_some(line),
                };
                tab::tab(
                    index,
                    facts,
                    (place, focus),
                    renaming,
                    &self.tabs,
                    &strip,
                    cx,
                )
            })
            .collect()
    }
}

/// The room the new tab button and the strip's padding take: its gap
/// after the tabs, its box, and the strip's end padding.
const NEW_TAB_ROOM: f32 = tab_strip::CONTROL_GAP + tab_strip::CONTROL + ensemblr_ui::space::INLINE;

impl Render for TabStrip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.renders += 1;
        }
        let Fit { shown, more } = self.fit();
        let shown_keys: Vec<TabKey> = shown
            .iter()
            .filter_map(|index| self.facts.get(*index).map(|facts| facts.key))
            .collect();
        self.keep_focus();
        let tabs = self.shown_tabs(shown, window, cx);
        let (facts, kept, front) = (&self.previews, &mut self.preview_focus, self.preview);
        let previews: Vec<_> = facts
            .iter()
            .enumerate()
            .map(|(at, facts)| {
                let handle = kept.of(at, cx);
                let focus = tab::Focus::of(&handle, window, cx);
                tab::preview_tab(at, facts, (front == Some(at), focus), &self.tabs, cx)
            })
            .collect();
        let measured = cx.entity().downgrade();
        let placed = cx.entity().downgrade();
        h_flex()
            // The first child is the measuring canvas; the chat tabs follow.
            .on_children_prepainted(move |bounds, _, cx| {
                let at = shown_keys.iter().copied().zip(bounds.into_iter().skip(1));
                keep_placed(&placed, at.collect(), cx);
            })
            .id("chat-tab-strip")
            .key_context(crate::command::chat::CHAT_TABS_CONTEXT)
            .role(gpui::Role::TabList)
            .aria_label(words::STRIP)
            .size_full()
            .relative()
            // The first tab is flush with the panel's edge; the buttons
            // after the tabs keep clear of its right edge.
            .pr_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, window, cx| {
                        let width = f32::from(bounds.size.width);
                        let _gone = measured.update(cx, |this, cx| {
                            this.resized(width, window, cx);
                        });
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .children(tabs)
            .children(previews)
            .when(!more.is_empty(), |strip| {
                strip.child(tab_strip::control_slot().child(self.more_button(more.len(), cx)))
            })
            .child(
                tab_strip::control_slot().child(
                    Inner::icon("chat-tabs-new", IconName::Plus, tab_strip::CONTROL)
                        .selector("chat-tabs-new")
                        .tip(crate::ui::sidebar::nav::tip_with_keys(
                            words::NEW_TAB,
                            crate::command::CommandId::ChatTab(
                                crate::command::chat::ChatTabCommand::NewTab,
                            ),
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.tabs.update(cx, TabsModel::new_tab);
                        })),
                ),
            )
            .child(tab::end_drop(&self.tabs, cx))
            .when(!self.closed.is_empty(), |strip| strip.child(self.closed_button(cx)))
            .when_some(self.menu.as_ref(), |strip, menu| strip.child(menu.render()))
    }
}

#[cfg(any(test, feature = "ui-snapshots"))]
impl TabStrip {
    /// How many times it rendered.
    #[cfg(test)]
    pub(crate) const fn renders(&self) -> u32 {
        self.renders
    }

    /// The preview tabs it draws, and the one in front.
    #[cfg(test)]
    pub(crate) fn previews(&self) -> (&[PreviewFacts], Option<usize>) {
        (&self.previews, self.preview)
    }

    /// Opens the "N more" menu, as a click would, for the snapshots.
    pub(crate) fn show_more(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.open_more(window, cx);
    }
}

/// What shaping can add past the sum of a label's advances, so the title
/// never ends in an ellipsis it doesn't need: two pixels, not a word's room,
/// which would leave more after the label than before its icon.
const SHAPING_ROOM: f32 = 2.;

/// The tip line of the child worktree `summary`'s Session runs in.
fn worktree_line(
    store: &crate::model::workspaces::Store,
    summary: &SessionSummary,
) -> Option<SharedString> {
    let workspace = store.workspace(summary.workspace)?;
    let child = crate::model::worktree_marks::of_session(workspace, summary)?;
    Some(SharedString::from(
        crate::strings::worktree_marks::works_in(child.name.as_str(), child.branch.as_str()),
    ))
}

/// How wide a tab labelled `label` is, its label measured in the tab's
/// own type: body size at the medium weight, with an `unread` dot's room
/// after it. The estimate stands in only where the font can't be found.
fn measured_width(label: &str, unread: bool, cx: &gpui::App) -> f32 {
    let font = gpui::Font {
        weight: gpui::FontWeight::MEDIUM,
        ..gpui::font(cx.theme().font_family.clone())
    };
    let text = cx.text_system();
    let id = text.resolve_font(&font);
    let size = gpui::px(ensemblr_ui::type_ramp::BODY.size);
    let advances: Option<f32> = label
        .chars()
        .map(|ch| {
            text.advance(id, size, ch)
                .ok()
                .map(|advance| f32::from(advance.width))
        })
        .sum();
    // Shaping kerns and rounds past the sum of advances: a word's room, so
    // the title never ends in an ellipsis it doesn't need.
    let dot = if unread {
        tab_strip::UNREAD_DOT + ensemblr_ui::space::TIGHT
    } else {
        0.
    };
    advances.map_or_else(
        || tab_width(label),
        |width| tab_width_for(width + dot + SHAPING_ROOM),
    )
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, point, px, size};

    use super::{TabKey, menu_place};

    #[test]
    fn a_tab_menu_opens_under_its_tab_left_aligned_not_at_the_pointer() {
        let (first, second) = (TabKey::Draft(1), TabKey::Draft(2));
        let placed = [
            (
                first,
                Bounds::new(point(px(300.), px(24.)), size(px(120.), px(36.))),
            ),
            (
                second,
                Bounds::new(point(px(424.), px(24.)), size(px(96.), px(36.))),
            ),
        ];
        let pointer = point(px(470.), px(42.));
        assert_eq!(
            menu_place(&placed, second, pointer),
            point(px(424.), px(60.))
        );
    }

    #[test]
    fn a_tab_not_drawn_yet_opens_its_menu_at_the_pointer() {
        let pointer = point(px(470.), px(42.));
        assert_eq!(menu_place(&[], TabKey::Draft(1), pointer), pointer);
    }
}
