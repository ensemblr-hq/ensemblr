//! The chat tab strip (phase 8, Builder C; DL §4.1 Chat tab). It groups
//! each root with its sub-agents and keeps the open tab visible when
//! others go into "N more". Session drags move sibling subtrees. The
//! strip shows one landing line at the chosen gap, sends the move, and
//! leaves drafts in opening order. Preview tabs follow the drafts and
//! use their own per-tab drop targets.
//!
//! What it draws is worked out when the tabs or the summaries change, and
//! it notifies only when that changed, so a summary that moves nothing
//! here draws nothing.

mod close;
mod closed;
mod drag;
pub(crate) use close::close_front;
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) use close::question as close_question;
mod tab;

use ensemblr_client::{SessionSummary, WorktreeSummary};
use ensemblr_core::SessionId;
use ensemblr_core::activity::Mark;
use ensemblr_core::modes::SessionModes;
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::measure::advance_width;
use ensemblr_ui::nested::Inner;
use ensemblr_ui::tab_strip;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, AppContext as _, Bounds, Context, DismissEvent, Entity, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement, Pixels, Point, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, canvas,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::menu::PopupMenu;
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex};

use crate::model::activity_marks::Marks;
use crate::model::chat::TabKey;
use crate::model::chat::previews;
use crate::model::chat::sub_agent::{self, Kind};
use crate::model::chat::tabs::{self, Fit, fit, more_room, tab_width, tab_width_for};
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
    /// The child worktree its Session runs in, worded for the tip ("Worktree
    /// Auth on you/main--auth"): the fork glyph follows its label. `None`
    /// for a root Session and a draft.
    pub(crate) worktree: Option<SharedString>,
    /// What its Session's live work says: background tasks and an active goal
    /// (phase 22).
    pub(crate) activity: Option<Marks>,
}

impl TabFacts {
    /// How wide it draws: its label's width, or its icon's alone for a
    /// sub-agent's tab that isn't `expanded` (the open tab, or the one being
    /// renamed).
    pub(crate) fn drawn_width(&self, expanded: bool) -> f32 {
        tabs::shown_width(self.kind, expanded, self.width) + self.icon_marks_room(expanded)
    }

    /// The room an icon-only tab keeps for its activity marks, so a
    /// sub-agent's tab still says it has work running: the marks' width, and
    /// nothing for a tab that shows its label (which carries them).
    fn icon_marks_room(&self, expanded: bool) -> f32 {
        if expanded || matches!(self.kind, Kind::Chat) {
            0.
        } else {
            self.activity.map_or(0., Marks::width)
        }
    }

    /// How much of the strip it takes: [`Self::drawn_width`], and the room
    /// of the divider before it.
    fn slot_width(&self, expanded: bool) -> f32 {
        tabs::slot_width(self.kind, expanded, self.width, self.divider)
            + self.icon_marks_room(expanded)
    }
}

/// What one preview tab shows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PreviewFacts {
    /// Its file's name, and the Child worktree's when it reads in one.
    pub(crate) label: SharedString,
    /// The file's whole path.
    pub(crate) path: SharedString,
    /// What its tooltip names: the path, and the Child worktree's name when
    /// it reads in one.
    pub(crate) tip: SharedString,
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
    /// The strip's last bounds and the chat tabs measured there.
    bounds: Bounds<Pixels>,
    /// Where each chat tab in the strip drew last, for menus and dragging.
    placed: Vec<(TabKey, Bounds<Pixels>)>,
    /// The Workspace and Session of a drag over this strip.
    dragging: Option<(ensemblr_core::WorkspaceId, SessionId)>,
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
    /// Until its first measurement, it fits every tab.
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
            width: f32::MAX,
            menu: None,
            bounds: Bounds::default(),
            placed: Vec::new(),
            dragging: None,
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

    /// Rebuilds each tab from the current summaries and notifies `cx` on
    /// changes. A branch shows that it is working until its summary arrives.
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
            .map(|((key, divider), group)| {
                let summary = match key {
                    TabKey::Session(session) => store.sessions.get(session),
                    TabKey::Draft(_) => None,
                };
                let branching = matches!(key, TabKey::Draft(draft)
                    if app.chat().is_branching(tabs.workspace(), *draft));
                let label = if branching {
                    words::BRANCHING.to_string()
                } else {
                    words::label(summary).to_owned()
                };
                let unread = summary.is_some_and(SessionSummary::shows_unread);
                let worktree = summary.and_then(|summary| worktree_line(store, summary));
                let activity = summary.and_then(|summary| Marks::of(&summary.activity));
                let glyph_room = if worktree.is_some() {
                    ensemblr_ui::icon_size::META + ensemblr_ui::space::TIGHT
                } else {
                    0.
                } + activity.map_or(0., Marks::width);
                TabFacts {
                    key: *key,
                    width: measured_width(&label, unread, cx) + glyph_room,
                    worktree,
                    activity,
                    label: label.into(),
                    mark: if branching {
                        Mark::Working
                    } else {
                        summary.map_or(Mark::Idle, |summary| tabs::summary_mark(summary, unread))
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
                }
            })
            .collect();
        let preview = tabs.previews().shown();
        let active = tabs.active().filter(|_| preview.is_none());
        let children = store
            .workspace(tabs.workspace())
            .map_or(&[][..], |workspace| &workspace.children);
        let previews = preview_facts(tabs.previews().tabs(), children, cx);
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
            more_room(Marks::sum(
                self.facts.iter().filter_map(|facts| facts.activity),
            )),
        )
    }

    /// Edits `session`'s name in place, in `window` of `cx`: the field holds
    /// the name it has, empty for a Session never named, so its stand-in label
    /// is never saved as its name.
    pub(crate) fn start_rename(
        &mut self,
        session: SessionId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let name = self
            .app
            .read(cx)
            .store()
            .sessions
            .get(&session)
            .and_then(|summary| summary.name.clone())
            .unwrap_or_default();
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, || words::RENAME_PLACEHOLDER)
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

    /// The "N more" button, its menu dropping under it. `hidden` is what the
    /// chats it hides carry: their marks sit inside the button, after its
    /// label and before its chevron.
    fn more_button(
        &self,
        count: usize,
        hidden: Option<Marks>,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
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
                {
                    let button = Inner::label(
                        "chat-tabs-more-button",
                        words::more(count),
                        Some(Icon::new(IconName::ChevronDown)),
                        tab_strip::CONTROL,
                    )
                    .accessibility_label(words::more_name(count, hidden))
                    .selector("chat-tabs-more-button");
                    match crate::ui::activity_marks::hidden("chat-tabs-more-activity", hidden, cx) {
                        Some(marks) => button.after_label(marks),
                        None => button,
                    }
                },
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

/// Keeps the strip's bounds and the tab positions `at` from prepaint.
/// Changed geometry during an active drag redraws the landing line even
/// if the pointer stays still.
fn keep_placed(
    strip: &gpui::WeakEntity<TabStrip>,
    bounds: Bounds<Pixels>,
    at: Vec<(TabKey, Bounds<Pixels>)>,
    cx: &mut gpui::App,
) {
    if let Some(strip) = strip.upgrade()
        && (strip.read(cx).placed != at || strip.read(cx).bounds != bounds)
    {
        strip.update(cx, |this, cx| {
            this.bounds = bounds;
            this.placed = at;
            if this.dragging.is_some() && cx.has_active_drag() {
                cx.notify();
            }
        });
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
    /// Draws the strip with a measuring canvas first, then tabs and controls.
    /// Its first tab is flush with the panel and the controls keep right padding.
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
        let bar = self.drag_bar(window, cx);
        let strip = h_flex()
            .on_children_prepainted(move |bounds, _, cx| {
                let mut bounds = bounds.into_iter();
                if let Some(strip) = bounds.next() {
                    let at = shown_keys.iter().copied().zip(bounds);
                    keep_placed(&placed, strip, at.collect(), cx);
                }
            })
            .id("chat-tab-strip")
            .key_context(crate::command::chat::CHAT_TABS_CONTEXT)
            .role(gpui::Role::TabList)
            .aria_label(words::STRIP)
            .size_full()
            .relative()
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
                strip.child(tab_strip::control_slot().child(self.more_button(
                    more.len(),
                    Marks::sum(self.overflow().iter().filter_map(|tab| tab.activity)),
                    cx,
                )))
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
            .child(gpui::div().flex_1().min_w_0())
            .when(!self.closed.is_empty(), |strip| {
                strip.child(self.closed_button(cx))
            })
            .when_some(self.menu.as_ref(), |strip, menu| strip.child(menu.render()))
            .when_some(bar, ParentElement::child);
        drag::wire(strip, cx)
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

/// What each preview tab of `tabs` shows. A file read in a Child worktree,
/// one of the Workspace's `children`, is named for it, so the same path open
/// twice is told apart. `cx` measures each label.
fn preview_facts(
    tabs: &[previews::PreviewTab],
    children: &[WorktreeSummary],
    cx: &gpui::App,
) -> Vec<PreviewFacts> {
    tabs.iter()
        .map(|tab| {
            let (name, path) = previews::label(&tab.preview);
            let child = tab
                .preview
                .worktree()
                .and_then(|id| children.iter().find(|child| child.id == id));
            let told_apart = |text: &str| {
                child.map_or_else(
                    || text.to_owned(),
                    |child| format!("{text} \u{b7} {}", child.name.as_str()),
                )
            };
            let label = told_apart(&name);
            PreviewFacts {
                width: measured_width(&label, false, cx),
                label: label.into(),
                tip: told_apart(&path).into(),
                path: path.into(),
                kept: tab.kept,
            }
        })
        .collect()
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

/// How wide a tab labelled `label` is, its label measured in the tab's own
/// type, as `cx`'s theme gives it: body size at the medium weight, with an
/// `unread` dot's room after it. The estimate stands in only where the font
/// can't be found.
///
/// Shaping kerns and rounds past the sum of advances, so a word's room is
/// added and the title never ends in an ellipsis it doesn't need.
fn measured_width(label: &str, unread: bool, cx: &gpui::App) -> f32 {
    let font = gpui::Font {
        weight: gpui::FontWeight::MEDIUM,
        ..gpui::font(cx.theme().font_family.clone())
    };
    let size = gpui::px(ensemblr_ui::type_ramp::BODY.size);
    let advances = advance_width(label, &font, size, cx);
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
