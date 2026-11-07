//! One chat tab: its icon, a chat bubble that turns into a spinner while
//! the agent works and a glyph in the needs or failed hue when it waits or
//! failed, and its label (600 while unread), the close button
//! on hover and on the open tab, the 2 px ink line under the open one; a
//! click opens it, a double click or its menu renames it, a drag moves it
//! (`MoveSession`, a 2 px ink bar where it would land). And the menus: "N
//! more"'s tabs, and a tab's own Rename and Close. A preview tab (phase 10)
//! is its file's name, italic until kept; a double click keeps it.

use ensemblr_core::SessionId;
use ensemblr_ui::focus::{Reach as _, keyboard_within};
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, FontWeight,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Escape, Input, InputState};
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex};

use super::{PreviewFacts, STRIP_HEIGHT, TabFacts, TabStrip};
use crate::model::chat::TabKey;
use crate::state::chat::tabs::TabsModel;
use crate::strings::chat::tabs as words;
use crate::ui::status_mark::tab_icon;

/// The widest a name in "N more" gets before it is cut short.
const MORE_LABEL: f32 = 256.;

/// The open tab's line, on the strip's hairline.
const UNDERLINE: f32 = 2.;

/// A Session's tab being dragged to another place.
#[derive(Debug, Clone)]
pub(super) struct DraggedTab {
    session: SessionId,
    label: SharedString,
}

impl Render for DraggedTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .max_w(px(220.))
            .px_2()
            .py_1()
            .rounded_md()
            .truncate()
            .text_body()
            .bg(cx.theme().popover)
            .text_color(cx.theme().popover_foreground)
            .border_1()
            .border_color(cx.theme().border)
            .shadow_md()
            .child(self.label.clone())
    }
}

/// The tab of `facts`, the `index`th, open when `active`, its name being
/// edited in `renaming`.
pub(super) fn tab(
    index: usize,
    facts: &TabFacts,
    (active, focus): (bool, Focus<'_>),
    renaming: Option<Entity<InputState>>,
    tabs: &Entity<TabsModel>,
    strip: &WeakEntity<TabStrip>,
    cx: &App,
) -> AnyElement {
    let key = facts.key;
    let group = SharedString::from(format!("chat-tab-{index}"));
    let label = if let Some(input) = renaming {
        rename_field(&input, strip)
    } else {
        label(facts, active, cx)
    };
    let name = if facts.unread {
        words::unread(&facts.label)
    } else {
        facts.label.to_string()
    };
    let element = h_flex()
        .id(("chat-tab", index))
        .probe(format!("chat-tab-{index}"))
        .group(group.clone())
        .relative()
        .flex_none()
        .w(px(facts.width))
        .h(px(STRIP_HEIGHT))
        .role(gpui::Role::Tab)
        .aria_label(name)
        .pl_3()
        .pr_1()
        .gap_2()
        .rounded_t_md()
        .cursor_pointer()
        .when_some(
            crate::ui::agent::modes::tab_tint(facts.modes, cx),
            gpui::Styled::bg,
        )
        // The tab in front keeps a neutral fill beside its underline; a
        // press is a small step past hover, never stronger than the front.
        .when(active, |tab| tab.bg(cx.theme().secondary))
        .hover(|style| style.bg(cx.theme().list_hover))
        .active(|style| style.bg(cx.theme().secondary_hover))
        .child(
            crate::ui::agent::modes::afk_mark(facts.mark, facts.modes, cx)
                .unwrap_or_else(|| tab_icon(chat_icon(), facts.mark, ink(active, cx), cx)),
        )
        .child(label)
        .child(close_button(
            ("chat-tab-close", index),
            active || focus.keyboard,
            &group,
            {
                let tabs = tabs.clone();
                move |window, cx| super::close::ask_to_close(&tabs, key, window, cx)
            },
        ))
        .when(active, |tab| tab.child(underline(cx)))
        .when_some(facts.tooltip.clone(), |tab, tooltip| {
            tab.tip(tooltip.clone())
        })
        .on_click({
            let (tabs, strip) = (tabs.clone(), strip.clone());
            move |event, window, cx| {
                if event.click_count() == 2
                    && let TabKey::Session(session) = key
                {
                    let _gone =
                        strip.update(cx, |strip, cx| strip.start_rename(session, window, cx));
                } else {
                    tabs.update(cx, |tabs, cx| tabs.activate(key, cx));
                }
            }
        })
        .on_mouse_down(MouseButton::Right, {
            let strip = strip.clone();
            move |event, window, cx| {
                let at = event.position;
                let _gone = strip.update(cx, |strip, cx| strip.open_tab_menu(key, at, window, cx));
            }
        });
    let TabKey::Session(session) = key else {
        return element.reachable_by(focus.handle).into_any_element();
    };
    let dragged = DraggedTab {
        session,
        label: facts.label.clone(),
    };
    let ink = cx.theme().foreground;
    let tabs = tabs.clone();
    element
        .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
        .drag_over::<DraggedTab>(move |style, _, _, _| {
            style.border_l(px(UNDERLINE)).border_color(ink)
        })
        .on_drop(move |dragged: &DraggedTab, _, cx| {
            let moved = dragged.session;
            tabs.update(cx, |tabs, cx| tabs.move_tab(moved, Some(session), cx));
        })
        .reachable_by(focus.handle)
        .into_any_element()
}

/// A tab's keyboard focus: its handle, and whether the keyboard is on it
/// (its close button shows then, as under the pointer).
#[derive(Clone, Copy)]
pub(super) struct Focus<'a> {
    handle: &'a FocusHandle,
    keyboard: bool,
}

impl<'a> Focus<'a> {
    /// `handle`'s, in `window` now.
    pub(super) fn of(handle: &'a FocusHandle, window: &Window, cx: &App) -> Self {
        Self {
            handle,
            keyboard: keyboard_within(handle, window, cx),
        }
    }
}

/// The `at`th preview tab, of `facts`, in front when `active`: a click
/// brings it to the front, a double click keeps it.
pub(super) fn preview_tab(
    at: usize,
    facts: &PreviewFacts,
    (active, focus): (bool, Focus<'_>),
    tabs: &Entity<TabsModel>,
    cx: &App,
) -> AnyElement {
    let group = SharedString::from(format!("preview-tab-{at}"));
    let path = facts.path.clone();
    let color = if active {
        cx.theme().foreground
    } else {
        cx.theme().muted_foreground
    };
    h_flex()
        .id(("preview-tab", at))
        .group(group.clone())
        .relative()
        .flex_none()
        .w(px(facts.width))
        .h(px(STRIP_HEIGHT))
        .role(gpui::Role::Tab)
        .aria_label(words::preview(&facts.label, facts.kept))
        .pl_3()
        .pr_1()
        .gap_2()
        .rounded_t_md()
        .cursor_pointer()
        // The tab in front keeps a neutral fill beside its underline; a
        // press is a small step past hover, never stronger than the front.
        .when(active, |tab| tab.bg(cx.theme().secondary))
        .hover(|style| style.bg(cx.theme().list_hover))
        .active(|style| style.bg(cx.theme().secondary_hover))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .when(!facts.kept, gpui::Styled::italic)
                .text_color(color)
                .child(facts.label.clone()),
        )
        .child(close_button(
            ("preview-tab-close", at),
            active || focus.keyboard,
            &group,
            {
                let tabs = tabs.clone();
                move |_, cx| tabs.update(cx, |tabs, cx| tabs.close_preview(at, cx))
            },
        ))
        .when(active, |tab| tab.child(underline(cx)))
        .tip(Tip::code(path.clone()))
        .on_click({
            let tabs = tabs.clone();
            move |event, _, cx| {
                tabs.update(cx, |tabs, cx| {
                    tabs.show_preview(at, cx);
                    if event.click_count() == 2 {
                        tabs.keep_preview(cx);
                    }
                });
            }
        })
        .reachable_by(focus.handle)
        .into_any_element()
}

/// A chat tab's icon at rest.
fn chat_icon() -> Icon {
    Icon::default().path("icons/message-square.svg")
}

/// A tab's ink: the open tab's, else secondary.
fn ink(active: bool, cx: &App) -> gpui::Hsla {
    if active {
        cx.theme().foreground
    } else {
        cx.theme().muted_foreground
    }
}

/// The 2 px ink line under the tab in front, on the strip's hairline.
fn underline(cx: &App) -> impl IntoElement {
    div()
        .absolute()
        .bottom_0()
        .left_2()
        .right_2()
        .h(px(UNDERLINE))
        .bg(cx.theme().foreground)
}

/// The label: 13 px, ink on the open tab and secondary on the others, 600
/// while unread.
fn label(facts: &TabFacts, active: bool, cx: &App) -> AnyElement {
    let color = ink(active, cx);
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_body()
        .font_weight(if facts.unread {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .text_color(color)
        .child(facts.label.clone())
        .into_any_element()
}

/// The name being edited: ↵ names the tab, ⎋ or leaving keeps its name.
fn rename_field(input: &Entity<InputState>, strip: &WeakEntity<TabStrip>) -> AnyElement {
    let strip = strip.clone();
    div()
        .flex_1()
        .min_w_0()
        .capture_action(move |_: &Escape, _, cx| {
            let _gone = strip.update(cx, |strip, cx| strip.finish_rename(None, cx));
            cx.stop_propagation();
        })
        .child(Input::new(input).dense())
        .into_any_element()
}

/// The close button: on the open tab always, on the others on hover. Shown
/// by visibility, never by display (`docs/gpui.md` §Clicks and drags).
fn close_button(
    id: (&'static str, usize),
    active: bool,
    group: &SharedString,
    close: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .flex_none()
        // Clear, not hidden, while it waits for the pointer: a hidden control
        // is no tab stop, so Shift+Tab would pass it by.
        .when(!active, |close| {
            close
                .opacity(0.)
                .group_hover(group.clone(), |close| close.opacity(1.))
        })
        .child(
            Button::new(id)
                .ghost()
                .dense()
                .icon(IconName::Close)
                .tip(words::CLOSE)
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    close(window, cx);
                }),
        )
}

/// "N more"'s menu: the tabs that didn't fit, each with its icon,
/// scrolling only when they outgrow the window.
pub(super) fn more_menu(
    menu: PopupMenu,
    more: &[TabFacts],
    tabs: &Entity<TabsModel>,
    window: &Window,
    cx: &App,
) -> PopupMenu {
    more.iter()
        .fold(Menu::new(), |rows, facts| {
            let (facts, tabs) = (facts.clone(), tabs.clone());
            let key = facts.key;
            rows.item_with_icon(
                PopupMenuItem::element(move |_, cx| {
                    h_flex()
                        .w_full()
                        .gap_2()
                        .child(tab_icon(
                            chat_icon(),
                            facts.mark,
                            cx.theme().muted_foreground,
                            cx,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                // The menu's width less its padding and the mark's.
                                .max_w(px(MORE_LABEL))
                                .truncate()
                                .font_weight(if facts.unread {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .child(facts.label.clone()),
                        )
                })
                .on_click(move |_, _, cx| tabs.update(cx, |tabs, cx| tabs.activate(key, cx))),
            )
        })
        .build(menu.min_w(px(200.)).max_w(px(320.)), window, cx)
}

/// A tab's own menu: Rename (a Session's) and Close, with Close's chord.
pub(super) fn tab_menu(
    menu: PopupMenu,
    key: TabKey,
    tabs: &Entity<TabsModel>,
    strip: &WeakEntity<TabStrip>,
    window: &Window,
    cx: &App,
) -> PopupMenu {
    let rows = match key {
        TabKey::Session(session) => {
            let strip = strip.clone();
            Menu::new().row(
                Row::new(words::RENAME)
                    .icon(Icon::default().path("icons/pencil.svg"))
                    .on_click(move |_, window, cx| {
                        let _gone =
                            strip.update(cx, |strip, cx| strip.start_rename(session, window, cx));
                    }),
            )
        }
        TabKey::Draft(_) => Menu::new(),
    };
    let tabs = tabs.clone();
    let close = crate::command::chat::ChatTabCommand::CloseTab;
    rows.row(
        Row::new(crate::strings::chat::label(close))
            .icon(IconName::Close)
            .shortcut(crate::command::action(crate::command::CommandId::ChatTab(
                close,
            )))
            .on_click(move |_, window, cx| super::close::ask_to_close(&tabs, key, window, cx)),
    )
    .build(menu, window, cx)
}

/// The strip's room after its last control: a Session tab dropped there
/// goes last, the place no tab's own drop reaches.
pub(super) fn end_drop(tabs: &Entity<TabsModel>, cx: &App) -> impl IntoElement {
    let ink = cx.theme().foreground;
    let tabs = tabs.clone();
    div()
        .id("chat-tab-end")
        .flex_1()
        .min_w_0()
        .h_full()
        .drag_over::<DraggedTab>(move |style, _, _, _| {
            style.border_l(px(UNDERLINE)).border_color(ink)
        })
        .on_drop(move |dragged: &DraggedTab, _, cx| {
            let moved = dragged.session;
            tabs.update(cx, |tabs, cx| tabs.move_tab(moved, None, cx));
        })
}
