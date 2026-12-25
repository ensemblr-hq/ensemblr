//! What the centre shows for the selected Workspace (phase 8, Builder C):
//! its tab strip, its open tab's timeline, and under it the composer, or
//! the approval or question card that takes the composer's place while
//! the agent waits (`model::chat::slot`). The strip, the timeline and the
//! composer are each their own view, embedded with `.cached(..)`, so a
//! keystroke renders the composer and not the timeline, and a streamed
//! delta the timeline and not the composer (the plan's §3.5). It keeps the
//! recently shown Workspaces' `TabsModel`s, as `AppState` keeps their
//! `WorkspaceModel`s, their open timelines suspended.
//!
//! A cached view is laid out from its style, never measured, so the
//! composer is cached over the whole centre and draws itself at its
//! bottom; it reports how tall it is, and the timeline keeps that much
//! room under its last row. The card that replaces it is laid out in the
//! column as it is: nothing streams while the agent waits for the user.
//!
//! A sub-agent's tab has no composer: its read-only strip
//! (`ui::chat::sub_agent`) is laid out in the column in its place, as the
//! card is, and swaps for the composer once the user promotes it.
//!
//! A preview tab in front (phase 10) shows its code surface over the whole
//! area instead, made when the tab comes to the front and dropped when it
//! goes, so a preview tab behind holds no rows.

mod recovery;
pub(crate) use recovery::send as send_recover;
mod run;

use std::collections::VecDeque;

use ensemblr_core::HarnessId;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::question::QuestionCard;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Context, Entity, EntityId, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Subscription, WeakEntity, Window, div, px,
};
use gpui_component::{ActiveTheme as _, v_flex};

use crate::command::chat::Recover;
use crate::model::View;
use crate::model::chat::{Slot, TabKey, slot};
use crate::model::layout::TIMELINE_MAX;
use crate::state::app::AppState;
use crate::state::chat::composer::ComposerState;
use crate::state::chat::tabs::{TabsEvent, TabsModel};
use crate::state::chat::timeline::SessionTimeline;
use crate::state::layout::Layout;
use crate::state::review::{KeepPreview, Preview, ReviewState, ToChat};
use crate::ui::chat::approval::ApprovalCard;
use crate::ui::chat::composer::{ABOVE, BOTTOM, ComposerHeight, ComposerView, SIDE};
use crate::ui::chat::tabs::{STRIP_HEIGHT, TabStrip};
use crate::ui::chat::timeline::TimelineView;
use crate::ui::chat::timeline::empty::empty_state;
use crate::ui::chat::timeline::row;
use crate::ui::main_window::region;
use crate::ui::review::code_surface::CodeSurface;

/// How many Workspaces keep their tabs while another is shown.
const RECENT: usize = 4;

/// The chat tabs of the selected Workspace.
pub(crate) struct ChatTabsView {
    app: Entity<AppState>,
    /// The recently shown Workspaces' tabs, the shown one first.
    recent: VecDeque<Entity<TabsModel>>,
    /// What the shown Workspace's tabs draw with.
    shown: Option<Shown>,
    /// The window it draws in, once it has drawn, for its toasts.
    window: Option<AnyWindowHandle>,
    /// The composer takes the keyboard once it is made.
    focus_next: bool,
    /// Where review's Add to chat and agent actions go (phase 10).
    review: Option<Entity<ReviewState>>,
    _subscriptions: Vec<Subscription>,
}

/// The open tab's timeline, its view and the two cards that can take its
/// composer's place.
struct ShownTimeline {
    timeline: Entity<SessionTimeline>,
    view: Entity<TimelineView>,
    approval: Entity<ApprovalCard>,
    questions: Entity<QuestionCard>,
}

/// The views of the shown Workspace's tabs.
struct Shown {
    tabs: Entity<TabsModel>,
    strip: Entity<TabStrip>,
    /// The open tab's timeline and what shows it.
    timeline: Option<ShownTimeline>,
    /// The open tab's composer state and its view.
    composer: Option<(EntityId, Entity<ComposerView>)>,
    /// What the slot under the timeline shows.
    slot: Slot,
    /// The Harness the open tab's composer's trigger shows, for the
    /// heading drawn while a card takes the composer's place.
    picked: Option<HarnessId>,
    /// How tall the composer drew, kept free under the timeline, and
    /// whether a popup of its is open over the timeline.
    composer_height: ComposerHeight,
    /// The preview tab in front's code surface, and what it shows.
    surface: Option<(Preview, Entity<CodeSurface>)>,
    _subscriptions: Vec<Subscription>,
    _views: Vec<Subscription>,
}

impl ChatTabsView {
    /// The chat tabs of `app`'s selected Workspace, drawn again when
    /// `layout` changes.
    pub(crate) fn new(
        app: Entity<AppState>,
        layout: &Entity<Layout>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        // Branch from here and the Permission mode menu act through it.
        row::reach(&app, cx);
        // Cached in the window: it draws again only when it notifies.
        let confirmations = crate::state::control::Confirmations::of(cx);
        let subscriptions = vec![
            cx.observe(&confirmations, |_, _, cx| cx.notify()),
            cx.observe(&app, |this, _, cx| {
                this.follow_selection(cx);
                cx.notify();
            }),
            cx.observe(layout, |_, _, cx| cx.notify()),
        ];
        let mut this = Self {
            app,
            recent: VecDeque::new(),
            shown: None,
            window: None,
            focus_next: false,
            review: None,
            _subscriptions: subscriptions,
        };
        this.follow_selection(cx);
        this
    }

    /// The shown Workspace's tabs, once it has shown one.
    pub(crate) fn current(&self) -> Option<&Entity<TabsModel>> {
        self.shown.as_ref().map(|shown| &shown.tabs)
    }

    /// The shown tab's composer, once drawn: the bench types into it.
    #[cfg(any(test, feature = "bench", feature = "ui-snapshots"))]
    pub(crate) fn composer(&self) -> Option<&Entity<ComposerView>> {
        self.shown
            .as_ref()
            .and_then(|shown| shown.composer.as_ref())
            .map(|(_, view)| view)
    }

    /// Makes the open tab's views now, as its first draw would.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn build_views(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.make_views(window, cx);
        self.make_surface(cx);
    }

    /// Shows `surface` in a preview tab of `preview` in front: the
    /// snapshots' way to show a code surface without a daemon.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show_surface(
        &mut self,
        preview: Preview,
        surface: Entity<CodeSurface>,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(shown) = self.shown.as_mut() {
            let opened = preview.clone();
            shown
                .tabs
                .update(cx, |tabs, cx| tabs.open_preview(opened, cx));
            shown.surface = Some((preview, surface));
            cx.notify();
        }
    }

    /// The code surface of the preview tab in front, once drawn.
    #[cfg(any(test, feature = "bench"))]
    pub(crate) fn surface(&self) -> Option<&Entity<CodeSurface>> {
        self.shown
            .as_ref()?
            .surface
            .as_ref()
            .map(|(_, surface)| surface)
    }

    /// The tab strip, once a Workspace is shown.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn strip(&self) -> Option<&Entity<TabStrip>> {
        self.shown.as_ref().map(|shown| &shown.strip)
    }

    /// The Questions' card of the shown tab, while it has a Session.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn questions(&self) -> Option<&Entity<QuestionCard>> {
        self.shown
            .as_ref()
            .and_then(|shown| shown.timeline.as_ref())
            .map(|shown| &shown.questions)
    }

    /// The shown tab's timeline view, while it has a Session.
    pub(crate) fn timeline_view(&self) -> Option<&Entity<TimelineView>> {
        self.shown
            .as_ref()
            .and_then(|shown| shown.timeline.as_ref())
            .map(|shown| &shown.view)
    }

    /// Follows phase 10's review side: what Add to chat sends goes into the
    /// open tab's composer, and agent actions go to the chat in front, else
    /// the last one visited. The Main window calls it once it has one.
    pub(crate) fn follow_review(
        &mut self,
        review: Entity<ReviewState>,
        cx: &mut Context<'_, Self>,
    ) {
        // They live as the window's review side does, this view with it.
        cx.subscribe(&review, |this, _, sent: &ToChat, cx| {
            if let Some(composer) = this.composer_state(cx) {
                let sent = sent.clone();
                composer.update(cx, |composer, cx| composer.attach_review(sent, cx));
            }
        })
        .detach();
        cx.subscribe(&review, |this, _, preview: &Preview, cx| {
            let tabs = this
                .current()
                .filter(|tabs| tabs.read(cx).workspace() == preview.workspace())
                .cloned();
            if let Some(tabs) = tabs {
                let preview = preview.clone();
                tabs.update(cx, |tabs, cx| tabs.open_preview(preview, cx));
            }
        })
        .detach();
        cx.subscribe(&review, |this, _, _: &KeepPreview, cx| {
            if let Some(tabs) = this.current().cloned() {
                tabs.update(cx, TabsModel::keep_preview);
            }
        })
        .detach();
        self.review = Some(review);
        self.aim_review(cx);
    }

    /// The open tab's composer state.
    fn composer_state(&self, cx: &App) -> Option<Entity<ComposerState>> {
        self.current()?.read(cx).composer().cloned()
    }

    /// Shows the selected Workspace's tabs: the last shown one's suspend,
    /// its own resume. While another view covers the centre (the Board,
    /// History, Settings) the shown tabs suspend too: nobody sees them.
    fn follow_selection(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let Some(selected) = app.selected().filter(|_| app.view() == View::Workspace) else {
            if let Some(shown) = self.current().cloned() {
                shown.update(cx, TabsModel::suspend);
            }
            return;
        };
        if app.store().workspace(selected).is_none() {
            return;
        }
        // A Workspace an Environment switch made again keeps the tabs it
        // had on screen, re-keyed: building new ones would redraw the strip
        // and the composer from nothing and lose the keyboard.
        let remade = self
            .current()
            .filter(|tabs| app.successor(tabs.read(cx).workspace()) == Some(selected));
        if let Some(tabs) = remade.cloned() {
            tabs.update(cx, |tabs, cx| tabs.rekey(selected, cx));
        }
        if let Some(shown) = self
            .current()
            .filter(|tabs| tabs.read(cx).workspace() == selected)
            .cloned()
        {
            shown.update(cx, TabsModel::resume);
            return;
        }
        if let Some(shown) = self.current().cloned() {
            shown.update(cx, TabsModel::suspend);
        }
        let at = self
            .recent
            .iter()
            .position(|tabs| tabs.read(cx).workspace() == selected);
        let tabs = if let Some(tabs) = at.and_then(|at| self.recent.remove(at)) {
            tabs.update(cx, TabsModel::resume);
            tabs
        } else {
            let app = self.app.clone();
            cx.new(|cx| TabsModel::new(selected, app, cx))
        };
        self.recent.push_front(tabs.clone());
        self.recent.truncate(RECENT);
        self.show(tabs, cx);
    }

    /// Draws `tabs` from now on.
    fn show(&mut self, tabs: Entity<TabsModel>, cx: &mut Context<'_, Self>) {
        let strip = {
            let (tabs, app) = (tabs.clone(), self.app.clone());
            cx.new(|cx| TabStrip::new(tabs, app, cx))
        };
        let subscriptions = vec![
            cx.observe(&tabs, |this, _, cx| {
                this.aim_review(cx);
                cx.notify();
            }),
            cx.subscribe(&tabs, |this, _, told: &TabsEvent, cx| match told {
                TabsEvent::Told(text) => this.toast(text.clone(), false, cx),
                TabsEvent::Failed(text) => this.toast(text.clone(), true, cx),
            }),
        ];
        self.shown = Some(Shown {
            tabs,
            strip,
            timeline: None,
            composer: None,
            slot: Slot::Composer,
            picked: None,
            composer_height: ComposerHeight { height: 0. },
            surface: None,
            _subscriptions: subscriptions,
            _views: Vec::new(),
        });
        self.aim_review(cx);
        cx.notify();
    }

    /// Tells review which chat agent actions go to: the open Session's, or
    /// the last one's while a draft tab is open.
    fn aim_review(&self, cx: &mut Context<'_, Self>) {
        let (Some(review), Some(tabs)) = (self.review.clone(), self.current()) else {
            return;
        };
        if let Some(TabKey::Session(session)) = tabs.read(cx).active() {
            let workspace = tabs.read(cx).workspace();
            review.update(cx, |review, cx| {
                review.set_chat_target(workspace, session, cx);
            });
        }
        // The panel's rows mark the preview tab in front, none behind a chat.
        // Updated only when it changed, as `ReviewState::new` explains.
        let front = tabs.read(cx).previews().shown_preview().cloned();
        if review.read(cx).front() != front.as_ref() {
            review.update(cx, |review, cx| review.set_front(front, cx));
        }
    }

    /// Says `text` in a toast in its window, as a failure when `failed`.
    fn toast(&self, text: SharedString, failed: bool, cx: &mut Context<'_, Self>) {
        if let Some(window) = self.window {
            if failed {
                crate::state::toast::error(window, text, cx);
            } else {
                crate::state::toast::info(window, text, cx);
            }
        }
    }

    /// Makes the open tab's views when its tab changed: the timeline's,
    /// the card's, and the composer's, whose field needs the window.
    fn make_views(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(shown) = self.shown.as_ref() else {
            return;
        };
        let (timeline, composer) = {
            let tabs = shown.tabs.read(cx);
            (tabs.timeline().cloned(), tabs.composer().cloned())
        };
        let same_timeline = shown
            .timeline
            .as_ref()
            .map(|shown| shown.timeline.entity_id())
            == timeline.as_ref().map(Entity::entity_id);
        let same_composer =
            shown.composer.as_ref().map(|(id, _)| *id) == composer.as_ref().map(Entity::entity_id);
        if same_timeline && same_composer {
            return;
        }
        let mut views = Vec::new();
        let chat = cx.weak_entity();
        let timeline = timeline.map(|timeline| {
            views.push(cx.observe(&timeline, |this, timeline, cx| {
                this.follow_slot(&timeline, cx);
            }));
            shown_timeline(&self.app, chat.clone(), timeline, window, cx)
        });
        let picked = picked_of(composer.as_ref(), cx);
        let kept = same_composer.then(|| shown.composer.clone()).flatten();
        let composer = composer_view(kept, composer, &mut views, window, cx);
        let composer = composer.map(|(id, view)| {
            views.push(cx.subscribe(&view, |this, _, height: &ComposerHeight, cx| {
                if let Some(shown) = this.shown.as_mut()
                    && shown.composer_height != *height
                {
                    shown.composer_height = *height;
                    cx.notify();
                }
            }));
            (id, view)
        });
        // The keyboard follows the user from one tab's composer to the next,
        // or into a new tab; elsewhere it stays where it is.
        let had_focus = shown
            .composer
            .as_ref()
            .is_some_and(|(_, view)| view.read(cx).focus_handle(cx).contains_focused(window, cx));
        let focus = std::mem::take(&mut self.focus_next) || had_focus && !same_composer;
        let slot = timeline
            .as_ref()
            .and_then(|shown| shown.timeline.read(cx).detail().map(slot))
            .unwrap_or(Slot::Composer);
        let made: Vec<EntityId> = (!same_timeline)
            .then(|| {
                timeline.iter().flat_map(|shown| {
                    [
                        shown.view.entity_id(),
                        shown.approval.entity_id(),
                        shown.questions.entity_id(),
                    ]
                })
            })
            .into_iter()
            .flatten()
            .chain(
                (!same_composer)
                    .then(|| composer.as_ref().map(|(_, view)| view.entity_id()))
                    .flatten(),
            )
            .collect();
        if !made.is_empty() {
            // Views made in a render draw in that frame, where GPUI already
            // counts them as read, so their caches leave them out; once a
            // later frame reuses those caches, their own notify draws
            // nothing (docs/gpui.md §Cached views). Drawing them again once
            // the frame is done fixes it.
            cx.defer(move |cx| {
                for view in made {
                    cx.notify(view);
                }
            });
        }
        if let Some(Shown {
            tabs,
            strip,
            composer_height,
            surface,
            _subscriptions: kept,
            ..
        }) = self.shown.take()
        {
            self.shown = Some(Shown {
                tabs,
                strip,
                timeline,
                composer,
                slot,
                picked,
                composer_height,
                surface,
                _subscriptions: kept,
                _views: views,
            });
        }
        if focus {
            cx.defer_in(window, |this, window, cx| this.focus_composer(window, cx));
        }
    }

    /// Makes the code surface of the preview tab in front when that tab
    /// changed, and drops it when a chat tab came to the front.
    fn make_surface(&mut self, cx: &mut Context<'_, Self>) {
        let review = self.review.clone();
        let Some(shown) = self.shown.as_mut() else {
            return;
        };
        let wanted = shown.tabs.read(cx).previews().shown_preview().cloned();
        let same = match (&wanted, &shown.surface) {
            (Some(wanted), Some((showing, _))) => wanted == showing,
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        shown.surface = wanted.zip(review).map(|(preview, review)| {
            let surface = cx.new(|cx| CodeSurface::new(review, preview.clone(), cx));
            (preview, surface)
        });
    }

    /// The open timeline changed: the slot follows what it waits on.
    fn follow_slot(&mut self, timeline: &Entity<SessionTimeline>, cx: &mut Context<'_, Self>) {
        let now = timeline.read(cx).detail().map_or(Slot::Composer, slot);
        if let Some(shown) = self.shown.as_mut()
            && shown.slot != now
        {
            shown.slot = now;
            cx.notify();
        }
    }

    /// Puts the keyboard in the composer, or in the card that took its
    /// place.
    fn focus_composer(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(shown) = self.shown.as_ref() else {
            return;
        };
        match (&shown.slot, &shown.timeline, &shown.composer) {
            (Slot::Approval { .. }, Some(shown), _) => {
                window.focus(&shown.approval.focus_handle(cx), cx);
            }
            (Slot::Question, Some(shown), _) => {
                window.focus(&shown.questions.focus_handle(cx), cx);
            }
            (_, _, Some((_, composer))) => {
                composer.update(cx, |composer, cx| composer.focus(window, cx));
            }
            _ => {}
        }
    }

    /// The window became the one the user is in, or stopped being it.
    fn focus_changed(&self, active: bool, cx: &mut Context<'_, Self>) {
        for tabs in &self.recent {
            tabs.update(cx, |tabs, cx| tabs.set_focused(active, cx));
        }
    }

    /// Starts following its window: its toasts, and whether the user is in
    /// it, which clears what they read.
    fn watch(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.window.is_some() {
            return;
        }
        self.window = Some(window.window_handle());
        // It lives as long as this view does.
        cx.observe_window_activation(window, |this, window, cx| {
            this.focus_changed(window.is_window_active(), cx);
        })
        .detach();
        cx.defer_in(window, |this, window, cx| {
            this.focus_changed(window.is_window_active(), cx);
        });
    }

    /// The timeline's place: its view, cached, or a draft tab's empty
    /// state, with the composer's height free under it.
    fn timeline_area(&self, shown: &Shown, composer: bool, cx: &Context<'_, Self>) -> AnyElement {
        let waits = crate::ui::control::waits(shown.tabs.read(cx).workspace(), cx);
        // A sub-agent's strip is laid out under the timeline: no room kept.
        let room = if shown.slot == Slot::Composer && !waits && shown.composer.is_some() {
            shown.composer_height.height
        } else {
            0.
        };
        let inside = match (&shown.timeline, shown.tabs.read(cx).active()) {
            (Some(open), _) => region(open.view.clone()),
            (None, Some(TabKey::Draft(_))) if self.branching(shown, cx) => branching(cx),
            // The composer centres the heading over itself.
            (None, Some(TabKey::Draft(_))) if !composer => {
                let workspace = shown.tabs.read(cx).workspace();
                let picked = shown.picked;
                // In the timeline's column, over the composer.
                v_flex()
                    .size_full()
                    .items_center()
                    .px(px(SIDE))
                    .child(div().size_full().max_w(px(TIMELINE_MAX)).child(empty_state(
                        self.app.read(cx),
                        workspace,
                        picked,
                        cx,
                    )))
                    .into_any_element()
            }
            (None, _) => gpui::Empty.into_any_element(),
        };
        let block = shown.timeline.as_ref().filter(|_| composer).map(|open| {
            crate::ui::chat::start_problem::block(open.timeline.clone(), cx.weak_entity())
        });
        v_flex()
            .relative()
            .size_full()
            .pb(px(room))
            .probe("chat-timeline")
            // Cached content must stay inside the room above the composer.
            .child(div().relative().flex_1().min_h_0().overflow_hidden().child(inside))
            .children(block)
            .into_any_element()
    }
}

/// The views of `timeline`: its rows, which belong to `chat`, and the cards
/// for what it waits on, answering through `app`'s client.
fn shown_timeline(
    app: &Entity<AppState>,
    chat: WeakEntity<ChatTabsView>,
    timeline: Entity<SessionTimeline>,
    window: &mut Window,
    cx: &mut Context<'_, ChatTabsView>,
) -> ShownTimeline {
    let view = cx.new(|cx| TimelineView::new(timeline.clone(), cx).in_chat(chat));
    let approval = {
        let (app, timeline) = (app.clone(), timeline.clone());
        cx.new(|cx| ApprovalCard::new(app, timeline, cx))
    };
    let questions = crate::ui::chat::questions::card(app, &timeline, window, cx);
    ShownTimeline {
        timeline,
        view,
        approval,
        questions,
    }
}

/// The composer's view: `kept`, the shown one, when its state stays (a
/// draft tab's timeline comes while its composer stays, its first prompt
/// on its way, and the view keeps the keyboard and what is typed), else a
/// new one for `state`; `views` follows the Harness `state` picks.
fn composer_view(
    kept: Option<(EntityId, Entity<ComposerView>)>,
    state: Option<Entity<ComposerState>>,
    views: &mut Vec<Subscription>,
    window: &mut Window,
    cx: &mut Context<'_, ChatTabsView>,
) -> Option<(EntityId, Entity<ComposerView>)> {
    if let Some(state) = &state {
        views.push(watch_picked(state, cx));
    }
    kept.or_else(|| {
        state.map(|state| {
            let id = state.entity_id();
            (id, cx.new(|cx| ComposerView::new(state, window, cx)))
        })
    })
}

impl Render for ChatTabsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        self.watch(window, cx);
        self.make_views(window, cx);
        self.make_surface(cx);
        let root = v_flex()
            .id("chat-tabs")
            .size_full()
            .on_action(cx.listener(|this, recover: &Recover, _, cx| this.recover(recover, cx)));
        let Some(shown) = self.shown.as_ref() else {
            return root;
        };
        let strip = div()
            .h(px(STRIP_HEIGHT))
            .flex_none()
            .child(region(shown.strip.clone()));
        let waiting = shown.timeline.as_ref().and_then(|open| {
            let card = match shown.slot {
                Slot::Approval { .. } => open.approval.clone().into_any_element(),
                Slot::Question => open.questions.clone().into_any_element(),
                Slot::Composer => return None,
            };
            Some((&open.timeline, card))
        });
        let card = match waiting {
            Some((timeline, card)) => Some(crate::ui::chat::activity::over(
                Some(timeline),
                card,
                true,
                cx,
            )),
            _ => crate::ui::control::card(&self.app, shown.tabs.read(cx).workspace(), cx),
        };
        if let Some((_, surface)) = &shown.surface {
            // A preview in front never hides what waits on the user.
            return root
                .child(strip)
                .child(div().flex_1().min_h_0().child(region(surface.clone())))
                .when_some(card, |column, card| column.child(card_slot(card)));
        }
        // A branch's tab takes no message until it is the branch's.
        let composer = shown
            .composer
            .as_ref()
            .map(|(_, view)| view.clone())
            .filter(|_| card.is_none() && !self.branching(shown, cx));
        // A sub-agent's tab has none: its strip takes the place.
        let read_only = card
            .is_none()
            .then(|| crate::ui::chat::sub_agent::strip_of(&self.app, &shown.tabs, cx))
            .flatten();
        root.child(strip)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(self.timeline_area(shown, composer.is_some(), cx))
                    .when_some(composer, |area, composer| {
                        area.child(div().absolute().inset_0().child(region(composer)))
                    }),
            )
            .when_some(card, |column, card| column.child(card_slot(card)))
            .when_some(read_only, |column, strip| column.child(card_slot(strip)))
    }
}

impl ChatTabsView {
    /// How far down the chat tabs' fixed top reaches, read with `cx`: the
    /// strip and, with a preview tab in front, its surface's header and
    /// notices. None while that preview's surface doesn't exist yet or
    /// hasn't drawn. A toast floats below it.
    pub(crate) fn top_height(&self, cx: &App) -> Option<f32> {
        let Some(shown) = &self.shown else {
            return Some(STRIP_HEIGHT);
        };
        let Some(front) = shown.tabs.read(cx).previews().shown_preview() else {
            return Some(STRIP_HEIGHT);
        };
        let (_, surface) = shown
            .surface
            .as_ref()
            .filter(|(preview, _)| preview == front)?;
        surface
            .read(cx)
            .top_height()
            .map(|height| STRIP_HEIGHT + height)
    }

    /// Whether the open tab stands for a Session branch on its way.
    fn branching(&self, shown: &Shown, cx: &App) -> bool {
        let tabs = shown.tabs.read(cx);
        matches!(tabs.active(), Some(TabKey::Draft(draft))
            if self.app.read(cx).chat().is_branching(tabs.workspace(), draft))
    }
}

/// A Session branch's tab until its summary lands: the shared spinner and
/// "Branching…", in the timeline's place.
fn branching(cx: &App) -> AnyElement {
    v_flex()
        .debug_selector(|| "branching".to_owned())
        .size_full()
        .items_center()
        .justify_center()
        .gap_2()
        .text_color(cx.theme().muted_foreground)
        .child(ensemblr_ui::status_mark::spinner(
            ensemblr_ui::icon_size::ROW,
            cx.theme().muted_foreground,
        ))
        .child(
            div()
                .text_body()
                .child(crate::strings::chat::tabs::BRANCHING),
        )
        .into_any_element()
}

/// The attention card in the composer's place: its column, its room above
/// and below.
fn card_slot(card: AnyElement) -> impl IntoElement {
    v_flex().flex_none().w_full().items_center().child(
        div()
            .w_full()
            .max_w(px(TIMELINE_MAX + 2. * SIDE))
            .px(px(SIDE))
            .pt(px(ABOVE))
            .pb(px(BOTTOM))
            .child(card),
    )
}

/// The Harness `composer`'s trigger shows.
fn picked_of(composer: Option<&Entity<ComposerState>>, cx: &App) -> Option<HarnessId> {
    composer.and_then(|state| state.read(cx).picked_harness(cx))
}

/// Follows the Harness `state`'s trigger shows: a pick, or the catalogue
/// arriving, renames the heading drawn over a card.
fn watch_picked(state: &Entity<ComposerState>, cx: &mut Context<'_, ChatTabsView>) -> Subscription {
    cx.observe(state, |this, state, cx| {
        let picked = state.read(cx).picked_harness(cx);
        if let Some(shown) = this.shown.as_mut()
            && shown.picked != picked
        {
            shown.picked = picked;
            cx.notify();
        }
    })
}

#[cfg(test)]
impl ChatTabsView {
    /// The Harness the heading drawn over a card names.
    pub(crate) fn picked(&self) -> Option<HarnessId> {
        self.shown.as_ref().and_then(|shown| shown.picked)
    }
}

#[cfg(test)]
pub(crate) mod tests;
