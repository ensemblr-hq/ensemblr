//! The Closed tabs button at the strip's far right, shown while the
//! Workspace has closed tabs: a history icon whose list names each, newest
//! first, with its kind's icon (a chat's bubble, a Manager's bot, a Leaf's
//! leaf), its name cut short, when it closed and a restore icon. A row reopens its Session in a tab, last, and brings it
//! to the front (`TabsModel::reopen`); Reopen Closed Tab (⌘⇧T) reopens the
//! newest.

use ensemblr_ui::menu::Menu;
use ensemblr_ui::nested::Inner;
use ensemblr_ui::type_ramp::TypeRamp as _;
use ensemblr_ui::{icon_size, tab_strip};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, App, Context, DismissEvent, Entity, Focusable as _, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, Styled as _, Window, div, px,
};
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Icon, h_flex};

use super::TabStrip;
use crate::command::CommandId;
use crate::command::chat::ChatTabCommand;
use crate::model::chat::closed::ClosedTab;
use crate::model::chat::sub_agent::{Kind, kind};
use crate::state::chat::tabs::TabsModel;
use crate::strings::chat::tabs as words;
use crate::ui::chat::sub_agent::kind_icon;
use crate::ui::sidebar::nav::tip_with_keys;

/// The room the button takes after the tabs: the strip controls' gap and
/// box.
pub(super) const ROOM: f32 = tab_strip::CONTROL_GAP + tab_strip::CONTROL;

/// The list's width, fixed so every row's time and icon share one right
/// edge and a long name is cut short inside it.
const MENU_WIDTH: f32 = 360.;

/// What the menu and its item keep either side of a row, so the row's own
/// width, which its name shrinks inside, is the list's less this.
const ROW_INSET: f32 = 32.;

/// The hover group a row's restore icon shows under.
const ROW_GROUP: &str = "chat-tabs-closed-row";

impl TabStrip {
    /// The Closed tabs button, sized as + and "N more" are but alone at the
    /// strip's end, so centred in the strip rather than on the labels' line;
    /// its list drops under it below the strip, right-aligned.
    /// `cx` reads the strip.
    pub(super) fn closed_button(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let open = self.closed_menu.clone();
        let popover = Popover::new("chat-tabs-closed")
            .appearance(false)
            .overlay_closable(false)
            .anchor(Anchor::TopRight)
            .offset(px(ensemblr_ui::parts::POPOVER_OFFSET))
            .trigger(
                Inner::icon(
                    "chat-tabs-closed-button",
                    Icon::default().path("icons/history.svg"),
                    tab_strip::CONTROL,
                )
                .selector("chat-tabs-closed-button")
                .tip(tip_with_keys(
                    words::CLOSED_TABS,
                    CommandId::ChatTab(ChatTabCommand::ReopenClosedTab),
                )),
            )
            .open(open.is_some())
            .on_open_change(cx.listener(|this, open: &bool, window, cx| {
                if *open {
                    this.open_closed(window, cx);
                } else if this.closed_menu.take().is_some() {
                    cx.notify();
                }
            }))
            .when_some(open, |popover, menu| {
                popover.content(move |_, _, _| menu.clone())
            });
        tab_strip::control_slot().pb_0().child(popover)
    }

    /// Opens the Closed tabs list under its button.
    pub(super) fn open_closed(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        // Each tab with what its Session is in its delegation tree, as the
        // summaries say now: a closed Session's summary stays.
        let store = self.app.read(cx).store();
        let closed: Vec<(ClosedTab, Kind)> = self
            .closed
            .iter()
            .map(|tab| {
                let of = store.sessions.get(&tab.session).map_or(Kind::Chat, kind);
                (tab.clone(), of)
            })
            .collect();
        let tabs = self.tabs.clone();
        let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
            closed_menu(menu, &closed, &tabs, window, cx)
        });
        cx.subscribe_in(&menu, window, |this, _, _: &DismissEvent, _, cx| {
            this.closed_menu = None;
            cx.notify();
        })
        .detach();
        menu.focus_handle(cx).focus(window, cx);
        self.closed_menu = Some(menu);
        cx.notify();
    }
}

/// The Closed tabs list: a row per closed tab, newest first, each with its
/// kind's icon.
fn closed_menu(
    menu: PopupMenu,
    closed: &[(ClosedTab, Kind)],
    tabs: &Entity<TabsModel>,
    window: &Window,
    cx: &App,
) -> PopupMenu {
    let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
    closed
        .iter()
        .fold(Menu::new(), |rows, (tab, kind)| {
            let (tabs, session, kind) = (tabs.clone(), tab.session, *kind);
            let label: SharedString = tab
                .name
                .as_deref()
                .filter(|name| !name.trim().is_empty())
                .unwrap_or(words::NEW_CHAT.get())
                .to_owned()
                .into();
            let when = tab
                .closed_at
                .map(|at| SharedString::from(crate::strings::review::ago(at, now)));
            rows.item_with_icon(
                PopupMenuItem::element(move |_, cx| row(kind, label.clone(), when.clone(), cx))
                    .on_click(move |_, _, cx| tabs.update(cx, |tabs, cx| tabs.reopen(session, cx))),
            )
        })
        .build(menu.min_w(px(MENU_WIDTH)).max_w(px(MENU_WIDTH)), window, cx)
}

/// A closed tab's row: its kind's icon, its name taking the free room and
/// cut short, when it closed in a right-aligned column, and the restore icon
/// in a slot of its own that shows only under the pointer.
///
/// `kind` picks the icon, `label` is the tab's name and `when` how long ago
/// it closed, if known. `cx` reads the theme's muted ink. Returns the row,
/// which takes no vertical padding, so the menu item's own minimum holds it
/// at a row's height.
fn row(kind: Kind, label: SharedString, when: Option<SharedString>, cx: &App) -> gpui::Div {
    let muted = cx.theme().muted_foreground;
    h_flex()
        .group(ROW_GROUP)
        .w(px(MENU_WIDTH - ROW_INSET))
        .gap_2()
        .child(
            kind_icon(kind)
                .size(px(icon_size::INLINE))
                .text_color(muted),
        )
        .child(div().flex_1().w_0().truncate().child(label))
        .children(when.map(|when| div().flex_none().text_small().text_color(muted).child(when)))
        .child(
            div()
                .flex_none()
                .invisible()
                .group_hover(ROW_GROUP, gpui::Styled::visible)
                .child(
                    Icon::default()
                        .path("icons/rotate-ccw.svg")
                        .size(px(icon_size::META))
                        .text_color(muted),
                ),
        )
}

#[cfg(any(test, feature = "ui-snapshots"))]
impl TabStrip {
    /// Opens the Closed tabs list, as a click would, for the snapshots.
    pub(crate) fn show_closed(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.open_closed(window, cx);
    }

    /// Whether the Closed tabs button shows.
    #[cfg(test)]
    pub(crate) fn shows_closed(&self) -> bool {
        !self.closed.is_empty()
    }
}
