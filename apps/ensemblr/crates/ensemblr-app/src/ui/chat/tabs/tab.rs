//! One chat tab: its icon, its kind's (a chat's bubble, a Manager's bot, a
//! Leaf's leaf) that turns into a spinner while the agent works and a glyph
//! in the needs or failed hue when it waits or failed, and its label (one
//! weight; the accent's dot while unread), the close button under the
//! pointer or the keyboard, the 2 px ink line under the open one; a click
//! opens it, a double click or its menu renames it, a drag moves it
//! (`MoveSession`): dropped on a tab's first half it lands before that
//! tab's group, on its second half after it, and a 2 px ink bar on that
//! edge shows where, only where the drop would move it. A sub-agent's tab
//! that isn't open is its icon alone, named by its tooltip, with no ×: a
//! click there opens it. Open, it has a × unless the sub-agent works. It
//! isn't dragged, and inside its group takes no drop. A tab that starts a
//! group of its own sets a hairline divider off in the room before it. And
//! the menus: "N more"'s tabs, and a tab's own Rename and Close, which a
//! working sub-agent's lacks. A preview tab (phase 10) is its file's name,
//! italic until kept; a double click keeps it, and a drag moves it among
//! the preview tabs the same way.

use ensemblr_core::SessionId;
use ensemblr_core::modes::SessionModes;
use ensemblr_ui::focus::{Reach as _, keyboard_within};
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tab_strip;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Pixels, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, div, px,
};
use gpui_component::input::{Escape, Input, InputState};
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex};

use super::{PreviewFacts, TabFacts, TabStrip};
use crate::model::chat::TabKey;
use crate::model::chat::sub_agent::Kind;
use crate::model::chat::tabs::{DIVIDER_HEIGHT, DIVIDER_ROOM, DropTarget, Side};
use crate::state::chat::tabs::TabsModel;
use crate::strings::chat::tabs as words;
use crate::ui::chat::sub_agent::{kind_icon, tree_ink};
use crate::ui::status_mark::{TAB_ICON, tab_icon};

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
        drag_chip(self.label.clone(), cx)
    }
}

/// The `from`th preview tab being dragged to another place among them.
#[derive(Debug, Clone)]
struct DraggedPreview {
    from: usize,
    label: SharedString,
}

impl Render for DraggedPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        drag_chip(self.label.clone(), cx)
    }
}

/// What follows the pointer while a tab is dragged: its label on a chip.
fn drag_chip(label: SharedString, cx: &App) -> Div {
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
        .child(label)
}

/// One half of a tab, `side`, as a drop target for a dragged `T`: a 2 px
/// ink bar on that half's outer edge, where the tab would land, while
/// `lands` says a drop there moves it; `dropped` does the move. It lies
/// over the tab and blocks none of its clicks.
fn drop_half<T: 'static>(
    side: Side,
    lands: impl Fn(&T, &App) -> bool + 'static,
    dropped: impl Fn(&T, &mut App) + 'static,
    cx: &App,
) -> Div {
    let ink = cx.theme().foreground;
    let half = div().absolute().top_0().bottom_0().w_1_2();
    let half = match side {
        Side::Before => half.left_0(),
        Side::After => half.right_0(),
    };
    half.can_drop(move |dragged, _, cx| {
        dragged
            .downcast_ref::<T>()
            .is_some_and(|dragged| lands(dragged, cx))
    })
    .drag_over::<T>(move |style, _, _, _| match side {
        Side::Before => style.border_l(px(UNDERLINE)).border_color(ink),
        Side::After => style.border_r(px(UNDERLINE)).border_color(ink),
    })
    .on_drop(move |dragged: &T, _, cx| dropped(dragged, cx))
}

/// The `side` half of a chat tab that is `target`: a Session's tab dropped
/// there moves before or after the tab's group (`MoveSession`).
fn chat_drop(target: DropTarget, side: Side, tabs: &Entity<TabsModel>, cx: &App) -> Div {
    let tabs = tabs.clone();
    drop_half(
        side,
        move |dragged: &DraggedTab, _| target.landing(dragged.session, side).is_some(),
        move |dragged: &DraggedTab, cx| {
            let moved = dragged.session;
            if let Some(landing) = target.landing(moved, side) {
                tabs.update(cx, |tabs, cx| tabs.move_tab(moved, landing.before(), cx));
            }
        },
        cx,
    )
}

/// The `side` half of the `at`th preview tab: a preview tab dropped there
/// moves into the gap before or after it.
fn preview_drop(at: usize, side: Side, tabs: &Entity<TabsModel>, cx: &App) -> Div {
    let to = match side {
        Side::Before => at,
        Side::After => at + 1,
    };
    let (asked, moving) = (tabs.clone(), tabs.clone());
    drop_half(
        side,
        move |dragged: &DraggedPreview, cx| asked.read(cx).previews().moves(dragged.from, to),
        move |dragged: &DraggedPreview, cx| {
            let from = dragged.from;
            moving.update(cx, |tabs, cx| tabs.move_preview(from, to, cx));
        },
        cx,
    )
}

/// Where a tab sits in the strip.
#[derive(Debug, Clone, Copy)]
pub(super) struct Place {
    /// It is the open tab.
    pub(super) active: bool,
    /// It shows its label: it is open, or its name is being edited. A
    /// sub-agent's tab is its icon alone otherwise.
    pub(super) expanded: bool,
    /// It is the first tab, which sits in the panel's rounded corner.
    pub(super) corner: bool,
    /// A group divider goes before it, a hairline this wide.
    pub(super) divider: Option<Pixels>,
}

/// `element` with the halves a Session's tab that starts a group takes a
/// drop on, when `drop` says it does: before the group or after it. A drop
/// always meaning "before" left a tab dropped on its right neighbour where
/// it was.
fn drop_halves<E: gpui::ParentElement>(
    element: E,
    drop: Option<DropTarget>,
    corner: bool,
    tabs: &Entity<TabsModel>,
    cx: &App,
) -> E {
    let Some(target) = drop else {
        return element;
    };
    element
        .child(
            // The bar follows the panel's rounded corner, as the tab does.
            chat_drop(target, Side::Before, tabs, cx).when(corner, |half| {
                half.rounded_tl(px(ensemblr_ui::chrome::PANEL_RADIUS))
            }),
        )
        .child(chat_drop(target, Side::After, tabs, cx))
}

/// The modes a tab shows. A sub-agent always runs AFK, so saying so adds
/// nothing: its tab keeps its bot or leaf icon, untinted, whatever its
/// root's mode.
fn shown_modes(kind: Kind, modes: SessionModes) -> SessionModes {
    if kind == Kind::Chat {
        modes
    } else {
        SessionModes {
            afk: false,
            ..modes
        }
    }
}

/// The tab of `facts`, the `index`th, at `place`, its name being edited in
/// `renaming`.
pub(super) fn tab(
    index: usize,
    facts: &TabFacts,
    (place, focus): (Place, Focus<'_>),
    renaming: Option<Entity<InputState>>,
    tabs: &Entity<TabsModel>,
    strip: &WeakEntity<TabStrip>,
    cx: &App,
) -> AnyElement {
    let Place {
        active,
        expanded,
        corner,
        divider,
    } = place;
    let key = facts.key;
    let group = SharedString::from(format!("chat-tab-{index}"));
    let editing = renaming.is_some();
    // A sub-agent's tab at rest: its icon alone, named by its tooltip.
    let icon_only = !expanded && facts.kind != Kind::Chat;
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
    let element = tab_strip::tab(("chat-tab", index), active, cx);
    let element = if corner {
        tab_strip::in_corner(element)
    } else {
        element
    };
    // A mode's tint marks a tab behind; the one in front keeps the shared
    // fill under its underline.
    let modes = shown_modes(facts.kind, facts.modes);
    let tint = crate::ui::agent::modes::tab_tint(modes, cx).filter(|_| !active);
    let close = tab_strip::Close::new(
        SharedString::from(format!("chat-tab-close-{index}")),
        group.clone(),
        tab_strip::Under::tab(active, cx.theme().background, tint, cx),
        words::CLOSE,
        {
            let tabs = tabs.clone();
            move |_, window, cx| super::close::ask_to_close(&tabs, key, window, cx)
        },
    )
    .shown(focus.keyboard);
    let element = element
        .probe(format!("chat-tab-{index}"))
        .debug_selector(move || format!("chat-tab-{index}"))
        .group(group.clone())
        .w(px(facts.drawn_width(expanded)))
        .aria_label(name)
        .when_some(tint, gpui::Styled::bg)
        .when_some(divider, |tab, line| {
            tab.ml(px(DIVIDER_ROOM)).child(group_divider(line, cx))
        })
        .child(
            crate::ui::agent::modes::afk_mark(facts.mark, modes, cx).unwrap_or_else(|| {
                let ink = facts
                    .hue
                    .map_or_else(|| ink(active, cx), |hue| tree_ink(hue, cx));
                tab_icon(kind_icon(facts.kind), facts.mark, ink, cx)
            }),
        )
        .when(!icon_only, |tab| tab.child(label))
        // No × over the name being edited, none while a sub-agent works, and
        // none over a sub-agent's icon alone, where a click opens it.
        .when(!editing && facts.closable && !icon_only, |tab| tab.child(close))
        .when(active, |tab| tab.child(tab_strip::underline(cx)))
        .when(icon_only, |tab| tab.tip(Tip::new(tip_text(facts, &facts.label))))
        .when_some(facts.tooltip.clone().filter(|_| !icon_only), |tab, tooltip| {
            tab.tip(Tip::new(tip_text(facts, &tooltip)))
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
    let element = drop_halves(element, facts.drop, corner, tabs, cx);
    // A draft tab, and a sub-agent's tab, which stays under its root, isn't
    // dragged.
    let (TabKey::Session(session), Kind::Chat) = (key, facts.kind) else {
        return element.reachable_by(focus.handle).into_any_element();
    };
    let dragged = DraggedTab {
        session,
        label: facts.label.clone(),
    };
    element
        .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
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
    let close = tab_strip::Close::new(
        SharedString::from(format!("preview-tab-close-{at}")),
        group.clone(),
        tab_strip::Under::tab(active, cx.theme().background, None, cx),
        words::CLOSE,
        {
            let tabs = tabs.clone();
            move |_, _, cx| tabs.update(cx, |tabs, cx| tabs.close_preview(at, cx))
        },
    )
    .shown(focus.keyboard);
    let tip = if facts.kept {
        Tip::code(path.clone())
    } else {
        Tip::new(words::preview_tip(&path))
    };
    tab_strip::tab(("preview-tab", at), active, cx)
        .group(group.clone())
        .probe(format!("preview-tab-{at}"))
        .debug_selector(move || format!("preview-tab-{at}"))
        .w(px(facts.width))
        .aria_label(words::preview(&facts.label, facts.kept))
        .child(
            ensemblr_ui::file_icon::file_at(std::path::Path::new(&*facts.path))
                .render(px(TAB_ICON)),
        )
        .child(
            // Italic until kept: the next file opened takes its place.
            tab_strip::label(facts.label.clone(), active, cx)
                .flex_1()
                .when(!facts.kept, gpui::Styled::italic),
        )
        .child(close)
        .when(active, |tab| tab.child(tab_strip::underline(cx)))
        .tip(tip)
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
        // Dragged among the preview tabs only: they stay after the chat's.
        .on_drag(
            DraggedPreview {
                from: at,
                label: facts.label.clone(),
            },
            |dragged, _, _, cx| cx.new(|_| dragged.clone()),
        )
        .child(preview_drop(at, Side::Before, tabs, cx))
        .child(preview_drop(at, Side::After, tabs, cx))
        .reachable_by(focus.handle)
        .into_any_element()
}

/// The divider before a tab that starts a group: a hairline `line` wide,
/// [`DIVIDER_HEIGHT`] tall in the border colour, centred on the labels' line
/// in the room the tab's margin keeps ([`DIVIDER_ROOM`]). It lies outside the
/// tab's own box, so the strip's tab bounds stay the tabs'.
fn group_divider(line: Pixels, cx: &App) -> Div {
    div()
        .absolute()
        .top_0()
        .h_full()
        .left(px(-DIVIDER_ROOM / 2.) - line / 2.)
        // The labels' line sits the underline's room above the tab's middle.
        .pb(px(tab_strip::UNDERLINE))
        .flex()
        .items_center()
        .child(div().w(line).h(px(DIVIDER_HEIGHT)).bg(cx.theme().border))
}

/// A tab's ink: the open tab's, else secondary.
fn ink(active: bool, cx: &App) -> gpui::Hsla {
    if active {
        cx.theme().foreground
    } else {
        cx.theme().muted_foreground
    }
}

/// `first`, then the child worktree's line when the tab's Session runs in
/// one.
fn tip_text(facts: &TabFacts, first: &str) -> String {
    match &facts.worktree {
        Some(worktree) => format!("{first}\n{worktree}"),
        None => first.to_owned(),
    }
}

/// The label: the strip's, one weight in every state, the accent's dot
/// after it while unread.
fn label(facts: &TabFacts, active: bool, cx: &App) -> AnyElement {
    h_flex()
        .flex_1()
        .min_w_0()
        .gap_1()
        .child(tab_strip::label(facts.label.clone(), active, cx))
        .when(facts.worktree.is_some(), |label| {
            label.child(crate::ui::worktree_marks::glyph(cx))
        })
        .when(facts.unread, |label| label.child(tab_strip::unread_dot(cx)))
        .into_any_element()
}

/// The name being edited, in the label's place and type with no box of its
/// own: ↵ names the tab, ⎋ or leaving keeps its name.
fn rename_field(input: &Entity<InputState>, strip: &WeakEntity<TabStrip>) -> AnyElement {
    let strip = strip.clone();
    div()
        .flex_1()
        .min_w_0()
        .capture_action(move |_: &Escape, _, cx| {
            let _gone = strip.update(cx, |strip, cx| strip.finish_rename(None, cx));
            cx.stop_propagation();
        })
        .child(
            Input::new(input)
                .appearance(false)
                .dense()
                .px_0()
                .text_body()
                .font_weight(gpui::FontWeight::MEDIUM),
        )
        .into_any_element()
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
                            kind_icon(facts.kind),
                            facts.mark,
                            facts.hue.map_or_else(
                                || cx.theme().muted_foreground,
                                |hue| tree_ink(hue, cx),
                            ),
                            cx,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                // The menu's width less its padding and the mark's.
                                .max_w(px(MORE_LABEL))
                                .truncate()
                                .child(facts.label.clone()),
                        )
                        .when(facts.unread, |row| row.child(tab_strip::unread_dot(cx)))
                })
                .on_click(move |_, _, cx| tabs.update(cx, |tabs, cx| tabs.activate(key, cx))),
            )
        })
        .build(menu.min_w(px(200.)).max_w(px(320.)), window, cx)
}

/// A tab's own menu: Rename (a Session's) and Close, with Close's chord;
/// Close can't be picked on a sub-agent that works.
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
    let closable = tabs.read(cx).can_close(key, cx);
    let tabs = tabs.clone();
    let close = crate::command::chat::ChatTabCommand::CloseTab;
    let row = Row::new(crate::strings::chat::label(close))
        .icon(IconName::Close)
        .shortcut(crate::command::action(crate::command::CommandId::ChatTab(
            close,
        )))
        .on_click(move |_, window, cx| super::close::ask_to_close(&tabs, key, window, cx));
    let row = if closable {
        row
    } else {
        row.unavailable(words::CLOSE_WORKING)
    };
    rows.row(row).build(menu, window, cx)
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

#[cfg(test)]
mod shown_modes_tests {
    use ensemblr_core::modes::SessionModes;

    use super::shown_modes;
    use crate::model::chat::sub_agent::Kind;

    #[test]
    fn only_a_chat_tab_shows_afk_and_every_tab_keeps_plan_mode() {
        let both = SessionModes {
            plan: true,
            afk: true,
        };
        assert_eq!(shown_modes(Kind::Chat, both), both);
        for kind in [Kind::Manager, Kind::Leaf] {
            assert_eq!(
                shown_modes(kind, both),
                SessionModes {
                    plan: true,
                    afk: false
                }
            );
        }
    }
}
