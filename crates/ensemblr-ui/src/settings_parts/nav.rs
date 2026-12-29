//! The Settings nav both apps draw in the sidebar's place, as Linear's
//! preferences do: ← Back with its Esc cap, then each group's heading over
//! its pages, a 28 px row each with a 16 px icon. It sits on the chrome as
//! the sidebar does, with no background of its own. Each app says what the
//! rows are and what a click does; the shape is here.

pub mod icons;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled, Window, div, px,
};
use gpui_component::scroll::Scrollbar;
use gpui_component::{ActiveTheme as _, Icon, IconName, v_flex};

use crate::focus::{Reach as _, Reachable};
use crate::icon_size::Row as _;
use crate::nav_row;
use crate::type_ramp::TypeRamp as _;

/// A nav row's height, the sidebar's.
pub const ROW_HEIGHT: f32 = nav_row::HEIGHT;

/// A group heading's height: its words sit at the bottom, a step over the
/// first row.
const HEADING_HEIGHT: f32 = 24.;

/// The nav: `back` pinned at the top, `items` (headings, rows, and
/// [`gap`]s between groups) scrolling under it at the minimum height,
/// [`nav_row::GAP`] apart so neighbouring fills never touch. While the
/// list runs past its foot, as the Repository panes do at 960x600, its
/// foot fades into the chrome, so the panes below the fold read as there, as
/// its head does once it is scrolled;
/// its scrollbar hides at rest, as every bar does. `active` is the place in
/// `items` of the page shown, which is scrolled into view when it changes.
#[must_use]
pub fn column(back: AnyElement, items: Vec<AnyElement>, active: Option<usize>) -> Column {
    Column {
        back,
        items,
        active,
    }
}

/// Where the nav is scrolled, and the row it last brought into view.
#[derive(Default)]
struct Place {
    scroll: ScrollHandle,
    shown: Option<usize>,
}

/// [`column`]'s element.
#[derive(IntoElement)]
pub struct Column {
    back: AnyElement,
    items: Vec<AnyElement>,
    active: Option<usize>,
}

impl std::fmt::Debug for Column {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Column")
            .field("items", &self.items.len())
            .finish_non_exhaustive()
    }
}

impl RenderOnce for Column {
    /// Draws the nav, and brings the page's row into view when the page changed.
    ///
    /// # Remarks
    ///
    /// gpui 0.3.12 forgets a row asked for before the list was first laid out,
    /// so the first draw asks for another frame instead.
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let place = window.use_keyed_state(ElementId::from("settings-nav-scroll"), cx, |_, _| {
            Place::default()
        });
        let active = self.active;
        let scroll = place.update(cx, |place, _| {
            if place.scroll.bounds().size.height == px(0.) {
                window.request_animation_frame();
            } else if place.shown != active {
                if let Some(row) = active {
                    place
                        .scroll
                        .scroll_to_item(clear_of_foot(&place.scroll, row));
                }
                place.shown = active;
            }
            place.scroll.clone()
        });
        // From the last layout: the list's overflow, and whether more of it
        // waits below.
        let more = more_below(scroll.max_offset().y, scroll.offset().y);
        let chrome = crate::window_frame::see_through(cx.theme().sidebar, cx);
        crate::parts::no_text_selection(v_flex())
            .id("settings-nav")
            .size_full()
            .min_w_0()
            .child(v_flex().flex_none().px_2().pt_1().pb_1().child(self.back))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        nav_row::list()
                            .id("settings-nav-panes")
                            .size_full()
                            .px_2()
                            .pb_3()
                            .overflow_y_scroll()
                            .track_scroll(&scroll)
                            .children(self.items),
                    )
                    .when(scroll.offset().y < px(-1.), |list| {
                        list.child(crate::chrome::fade_from(chrome).top_0())
                    })
                    .when(more, |list| {
                        list.child(crate::chrome::fade_into(chrome).bottom_0())
                    })
                    // Hidden at rest as every bar is; the fade is the cue.
                    .child(Scrollbar::vertical(&scroll)),
            )
    }
}

/// The item of `scroll` to bring into view so that `row` is read whole: the
/// next one for a row at or below the foot, where the fade lies.
fn clear_of_foot(scroll: &ScrollHandle, row: usize) -> usize {
    let foot = scroll.bounds().bottom() - px(ROW_HEIGHT);
    let low = scroll
        .bounds_for_item(row)
        .is_some_and(|item| item.bottom() + scroll.offset().y > foot);
    let last = scroll.children_count().saturating_sub(1);
    if low { (row + 1).min(last) } else { row }
}

/// Whether a list that can scroll `max` has more below its viewport at
/// `offset` (zero at the top, negative further down); a pixel's slack, so
/// a list scrolled to its end shows no fade.
fn more_below(max: Pixels, offset: Pixels) -> bool {
    max > px(0.) && -offset < max - px(1.)
}

/// The room between one group and the next heading: with the list's gap
/// on each side, 12 px.
#[must_use]
pub fn gap() -> AnyElement {
    div().h_1().flex_none().into_any_element()
}

/// A group's heading: small, medium, muted.
pub fn heading(text: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .h(px(HEADING_HEIGHT))
        .flex_none()
        .px_2()
        .pb_1()
        .flex()
        .items_end()
        .text_small()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
        .into_any_element()
}

/// ← Back, with the Esc cap that does the same; the keyboard reaches it.
/// The app adds the click.
pub fn back(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Reachable {
    frame(id.into(), false, true, cx)
        .reachable()
        .child(
            Icon::new(IconName::ArrowLeft)
                .medium()
                .text_color(cx.theme().muted_foreground),
        )
        .child(div().flex_1().child(label.into()))
        .child(crate::parts::keycap("Esc", cx))
}

/// A page's row: its icon and name, the selection's fill when it shows,
/// its name muted when it can't be opened; the keyboard reaches it. The
/// app adds the click.
pub fn item(
    id: impl Into<ElementId>,
    icon: Icon,
    label: impl Into<SharedString>,
    active: bool,
    enabled: bool,
    cx: &App,
) -> Reachable {
    frame(id.into(), active, enabled, cx)
        .reachable()
        .child(icon.medium().text_color(cx.theme().muted_foreground))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .when(!enabled, |label| {
                    label.text_color(cx.theme().muted_foreground)
                })
                .child(label.into()),
        )
}

/// An icon the default bundle leaves out, from its SVG in [`icons`].
#[must_use]
pub fn svg_icon(svg: &'static [u8]) -> Icon {
    Icon::default().data(svg)
}

/// A nav row's frame: the shared [`nav_row`](crate::nav_row).
fn frame(id: ElementId, active: bool, enabled: bool, cx: &App) -> Stateful<Div> {
    let hover = nav_row::hover_bg(cx);
    nav_row::frame(active, cx)
        .id(id)
        .flex_none()
        .when(enabled, Styled::cursor_pointer)
        .when(active, |row| row.font_weight(nav_row::SELECTED_WEIGHT))
        .when(!active && enabled, |row| {
            row.hover(move |style| style.bg(hover))
        })
}

#[cfg(test)]
mod tests {
    #[test]
    fn settings_nav_rows_draw_the_shared_nav_row() {
        let source = include_str!("nav.rs");
        let nav = source.split("#[cfg(test)]").next().unwrap_or_default();
        assert!(nav.contains("nav_row::frame("));
        assert!(nav.contains("nav_row::list()"));
    }

    /// The foot fades only while panes wait below it: never on a list that
    /// fits, nor once it is scrolled to its end.
    #[test]
    fn the_nav_fades_its_foot_only_while_more_waits_below() {
        use gpui::px;
        assert!(!super::more_below(px(0.), px(0.)), "a list that fits");
        assert!(super::more_below(px(120.), px(0.)), "at the top");
        assert!(super::more_below(px(120.), px(-60.)), "halfway");
        assert!(!super::more_below(px(120.), px(-120.)), "at the end");
        assert!(!super::more_below(px(120.), px(-119.5)), "within a pixel");
    }
}
