//! The Connectors panel both apps draw (Concierge ADR 0056, ADR 0145): the
//! plug and its count that opens it upward from the composer's footer, the
//! panel's heading and note, the scrolling box its list sits in, and each
//! row: the kind's icon, the title with where it comes from, a status line
//! for a Connector that needs the user, the setting's control at the end
//! and a warning under it. Each app maps its own model into [`Row`]s; the
//! look is this one.

use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, Div, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::button::Button;
use gpui_component::popover::Popover;
use gpui_component::scroll::Scrollbar;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::settings_parts::note;
use crate::tooltip::Tipped as _;
use crate::type_ramp::{SMALL, TypeRamp as _};

/// The glyph of the button that opens the panel. Its SVG must be one the
/// app's assets serve, or the icon draws nothing.
pub const GLYPH: Lucide = Lucide::Plug;

/// How wide the panel is.
pub const PANEL_WIDTH: f32 = 480.;

/// How tall the list gets before it scrolls, the window allowing.
const LIST_HEIGHT: f32 = 600.;

/// What the panel leaves free of the window besides the list: its own
/// heading and padding, the title band, and the composer the button sits
/// under.
const WINDOW_ROOM: f32 = 240.;

/// What the panel takes besides its list when it rises above the
/// composer: its padding, heading and note, its gap to the composer and
/// a margin under the window's top.
const ABOVE_ROOM: f32 = 152.;

/// The shortest the list gets in a small window.
const LIST_MIN: f32 = 120.;

/// What a footer under the list takes from its room: a title, a note on
/// up to two lines, their padding and the gap above.
const FOOTER_ROOM: f32 = 88.;

/// How wide a status dot is.
const DOT_SIZE: f32 = 6.;

/// How far a row's warning is indented: past the kind's icon.
const WARNING_INDENT: f32 = 28.;

/// One Connector's row, as an app maps it.
#[expect(
    missing_debug_implementations,
    reason = "it holds elements, which have no Debug"
)]
pub struct Row {
    /// Its element id, which names its parts' ids.
    pub id: SharedString,
    /// The icon for its kind.
    pub icon: Icon,
    /// Its kind, named in the icon's tooltip.
    pub kind: SharedString,
    /// Its title.
    pub title: SharedString,
    /// Where it comes from, quieter after the title.
    pub origin: Option<SharedString>,
    /// Its status, in its colour, when it needs the user.
    pub status: Option<(Hsla, SharedString)>,
    /// The control at the row's end.
    pub control: AnyElement,
    /// A warning under the title: [`warning_line`].
    pub warning: Option<AnyElement>,
}

/// `row`, laid out: the kind's icon, the title and the setting's control
/// on one line, centred on the control; the status under them, full
/// width past the icon, so a long reason wraps across the panel and not
/// in a column beside the control; the warning last.
#[must_use]
pub fn row(row: Row, cx: &App) -> AnyElement {
    let Row {
        id,
        icon,
        kind,
        title,
        origin,
        status,
        control,
        warning,
    } = row;
    v_flex()
        .gap_1()
        .px_3()
        .py_2()
        .child(
            h_flex()
                .gap_3()
                .child(
                    div()
                        .id(SharedString::from(format!("{id}-kind")))
                        .flex_none()
                        .tip(kind)
                        .child(icon.small().text_color(cx.theme().muted_foreground)),
                )
                .child(div().flex_1().min_w_0().child(title_line(title, origin, cx)))
                // The choice at the row's end, as a Setting's picker is.
                .child(div().flex_none().child(control)),
        )
        .when_some(status, |row, (color, word)| {
            // A long reason wraps beside the dot, which stays on its first
            // line.
            row.child(
                h_flex()
                    .pl(px(WARNING_INDENT))
                    .items_start()
                    .gap_2()
                    .child(h_flex().h(px(SMALL.line)).child(status_dot(color)))
                    .child(note(word, cx).flex_1().min_w_0()),
            )
        })
        .children(warning.map(|warning| div().pl(px(WARNING_INDENT)).child(warning)))
        .into_any_element()
}

/// `title`, and `origin`, where it comes from, after it in a quieter line that
/// takes its colour from `cx`'s theme.
pub fn title_line(title: SharedString, origin: Option<SharedString>, cx: &App) -> impl IntoElement {
    h_flex()
        .min_w_0()
        .gap_2()
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .child(title),
        )
        .children(origin.map(|origin| note(origin, cx).flex_none()))
}

/// A dot in `color`, for a status.
#[must_use]
pub fn status_dot(color: Hsla) -> Div {
    div()
        .size(px(DOT_SIZE))
        .flex_none()
        .rounded_full()
        .bg(color)
}

/// The line a Connector that can reach more than its name says carries:
/// `text` after a warning sign, on a faint warning tint, so what it can
/// reach stands apart from the muted lines around it.
#[must_use]
pub fn warning_line(text: impl Into<SharedString>, cx: &App) -> AnyElement {
    h_flex()
        .items_start()
        .gap_2()
        .px_2()
        .py_1()
        .rounded_md()
        .bg(cx.theme().warning.opacity(0.08))
        .text_small()
        // What a Connector can do to the user's files reads in the body's
        // ink, above the muted technical lines around it.
        .text_color(cx.theme().foreground)
        .child(
            div().pt_px().child(
                Icon::new(IconName::TriangleAlert)
                    .xsmall()
                    .text_color(cx.theme().warning),
            ),
        )
        .child(div().flex_1().min_w_0().child(text.into()))
        .into_any_element()
}

/// `list` in a box at most `most` tall that scrolls with the wheel and a
/// scrollbar. The box can't be `overflow_y_scrollbar`: that wraps the
/// scrolled area in a `size_full` one, which an auto-height parent
/// doesn't bound, so the list was clipped at `most` and never scrolled.
/// The box draws the border, so its edges stay put while the rows move
/// under them; the list inside draws only the rules between its rows.
/// `id` keeps the scroll position across frames.
pub fn scrolling_list(
    id: &'static str,
    most: Pixels,
    list: AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    scroll_box(id, most, list, true, window, cx)
}

/// [`scrolling_list`]'s box, `bordered` in a dialog; bare inside the
/// panel's popover, whose own edge already frames it.
fn scroll_box(
    id: &'static str,
    most: Pixels,
    list: AnyElement,
    bordered: bool,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let scroll = window.use_keyed_state(ElementId::from(id), cx, |_, _| ScrollHandle::new());
    let scroll = scroll.read(cx).clone();
    div()
        .relative()
        .map(|frame| {
            if bordered {
                frame
                    .rounded_lg()
                    .border_1()
                    .border_color(cx.theme().border)
            } else {
                // Bare, the rows' own inset reaches out to the panel's,
                // so their icons line up under the heading.
                frame.mx(px(-crate::space::STACK))
            }
        })
        .overflow_hidden()
        .child(
            div()
                .id(id)
                .max_h(most)
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .child(list),
        )
        .child(Scrollbar::vertical(&scroll))
}

/// The panel's list: its rows in a scrolling box named `id`, and a
/// footer under the box, outside it, so it always shows.
pub struct List {
    /// The scrolling box's element id.
    pub id: &'static str,
    /// The rows.
    pub rows: AnyElement,
    /// What stays under the rows, if anything.
    pub footer: Option<AnyElement>,
}

impl std::fmt::Debug for List {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("List")
            .field("id", &self.id)
            .field("footer", &self.footer.is_some())
            .finish_non_exhaustive()
    }
}

/// The panel's content: `heading` with `action` at its end, `about` under
/// both, and `list` in its scrolling box, as tall as `window` allows, or
/// when it rises above the composer, as the room over `above` (the
/// composer's top edge) allows; `footer`, if any, under the list and
/// outside it, so it always shows.
pub fn panel(
    heading: impl Into<SharedString>,
    action: Option<AnyElement>,
    about: impl Into<SharedString>,
    list: List,
    above: Option<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let room = above.map_or_else(
        || window.viewport_size().height - px(WINDOW_ROOM),
        |top| top - px(ABOVE_ROOM),
    ) - if list.footer.is_some() {
        px(FOOTER_ROOM)
    } else {
        px(0.)
    };
    let most = px(LIST_HEIGHT).min(room).max(px(LIST_MIN));
    let List { id, rows, footer } = list;
    v_flex()
        .w(px(PANEL_WIDTH))
        .gap_3()
        // The title and its action on one line, the note wrapping under
        // both, so nothing runs past the panel's edge.
        .child(
            v_flex()
                .gap_1()
                .child(
                    h_flex()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .min_w_0()
                                .text_body()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().foreground)
                                .child(heading.into()),
                        )
                        .children(action),
                )
                .child(note(about, cx)),
        )
        .child(scroll_box(id, most, rows, false, window, cx))
        // Outside the scrolling list, so it always shows; ruled off from
        // it, its inset the rows'.
        .children(footer.map(|footer| {
            div()
                .mx(px(-crate::space::STACK))
                .border_t_1()
                .border_color(cx.theme().border)
                .child(footer)
        }))
}

/// The panel's popover: `trigger`, the app's own button, opens `content`
/// upward. `open` is whether it shows; `on_open_change` hears the user
/// open or close it.
pub fn popover(
    id: impl Into<ElementId>,
    trigger: Button,
    open: bool,
    on_open_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    content: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
) -> Popover {
    Popover::new(id)
        .anchor(Anchor::BottomLeft)
        .open(open)
        .on_open_change(on_open_change)
        .trigger(trigger)
        .content(move |_, window, cx| content(window, cx))
}
