//! Small pieces the review views share: the status pill (DL §2.3), a
//! panel row's frame, a section heading, change stats, a status letter,
//! the pull request's mark, a failure banner, the neutral primary on a
//! tint, a tab that follows the review, and the surface its tools float on.

use ensemblr_client::ChangeTotals;
use ensemblr_core::activity::Mark;
use ensemblr_core::review::comment::CommentAuthor;
use ensemblr_core::review::pr::PrPill;
use ensemblr_core::review::{ChangeStatus, Lines};
use ensemblr_core::timeline::TurnFailure;
use ensemblr_ui::parts::DENSE_CONTROL;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::status_mark::{Shape, Tone as MarkTone};
use ensemblr_ui::tab_strip::STRIP_HEIGHT;
use ensemblr_ui::type_ramp::TypeRamp as _;
use ensemblr_ui::{scrollbars, space};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Bounds, Context, Div, Entity, FontFeatures, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Point, SharedString, Size,
    Styled as _, Subscription, div, px, size,
};
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_component::scroll::ScrollbarHandle;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex};

use super::palette;
use crate::model::status::{shape, tone};
use crate::state::review::ReviewState;
use crate::strings::review::checks as checks_words;
use crate::strings::review::panel as words;

/// A file row's, a check's and a heading's height (DL §2.8).
pub(crate) const ROW: f32 = space::rows::DENSE;

pub(crate) use ensemblr_ui::pill::{Tone, pill};

/// Who wrote a comment, as its thread names them: an agent by its Session's
/// name in `review`'s app, read with `cx`.
pub(crate) fn author_name(review: &ReviewState, author: &CommentAuthor, cx: &App) -> String {
    let session = match author {
        CommentAuthor::Agent { session } => review
            .app()
            .read(cx)
            .store()
            .sessions
            .get(session)
            .and_then(|summary| summary.name.clone()),
        _ => None,
    };
    checks_words::author(author, session.as_deref())
}

/// The 12 px mark a pull request's state draws beside its pill or tab,
/// when it has one: running checks turn, a failure is the crossed circle,
/// ready is the pull request with a check, in green.
pub(crate) fn pr_mark(pill: PrPill) -> Option<(Shape, MarkTone)> {
    let mark = match pill {
        PrPill::Ready => return Some((Shape::PullRequestReady, MarkTone::Finished)),
        PrPill::Checking => Mark::Working,
        PrPill::Failing | PrPill::Conflicting => Mark::Failed {
            failure: TurnFailure::Refusal,
        },
        PrPill::Merged => Mark::Finished,
        PrPill::Draft | PrPill::Open | PrPill::Closed => return None,
    };
    Some((shape(&mark), tone(&mark)))
}

/// Tabular figures, for numbers that are compared or change.
pub(crate) fn tnum() -> FontFeatures {
    FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))
}

/// A Changes row's numbers, in mono: the status's letter in the meta ink
/// where the mark alone would leave it unsaid (added, untracked, deleted,
/// renamed), then `+a` and `−r` in the diff's colours, a zero side left
/// out (DL §2.4); a dash for a binary file or one too big to count.
pub(crate) fn change_numbers(status: &ChangeStatus, lines: Option<Lines>, cx: &App) -> Div {
    let letter = !matches!(status, ChangeStatus::Modified | ChangeStatus::Conflicted);
    let counted = lines.filter(|lines| lines.added > 0 || lines.removed > 0);
    let meta = ensemblr_ui::ink::meta(cx);
    h_flex()
        .flex_none()
        .gap_1()
        .text_small()
        .font_family(cx.theme().mono_font_family.clone())
        .font_features(tnum())
        .when(letter, |row| {
            row.child(div().text_color(meta).child(words::letter(status)))
        })
        .map(|row| match counted {
            Some(lines) => row.children(stats_in(Some(lines), {
                let colors = palette::colors(cx);
                (colors.add, colors.remove)
            })),
            None => row.child(div().text_color(meta).child("\u{2014}")),
        })
}

/// A change's 14 px mark, its shape the status (so colour isn't alone):
/// a dotted square for modified and renamed, in the meta ink; a plus for
/// added and untracked in the diff's green, a minus for deleted in its
/// red; the warning triangle for a conflict, failed.
pub(crate) fn change_mark(status: &ChangeStatus, cx: &App) -> Icon {
    let colors = palette::colors(cx);
    let (path, color) = match status {
        ChangeStatus::Modified | ChangeStatus::Renamed { .. } => {
            ("icons/square-dot.svg", cx.theme().muted_foreground)
        }
        ChangeStatus::Added | ChangeStatus::Untracked => ("icons/square-plus.svg", colors.add),
        ChangeStatus::Deleted => ("icons/square-minus.svg", colors.remove),
        ChangeStatus::Conflicted => {
            return Icon::new(IconName::TriangleAlert)
                .size_3p5()
                .flex_none()
                .text_color(ensemblr_ui::theme::hues(cx).failed);
        }
    };
    Icon::default()
        .path(path)
        .size_3p5()
        .flex_none()
        .text_color(color)
}

/// A file's path in mono: in a flat list its folder in the meta ink, cut
/// with an ellipsis at its end, then its name in the foreground, cut too
/// only once the folder is gone; `folder` none, the name alone. A deleted
/// file is struck through.
pub(crate) fn path_cell(folder: Option<&str>, name: &str, deleted: bool, cx: &App) -> Div {
    h_flex()
        .flex_1()
        .min_w_0()
        .text_small()
        .font_family(cx.theme().mono_font_family.clone())
        .when(deleted, gpui::Styled::line_through)
        .when_some(folder, |cell, folder| {
            cell.child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(ensemblr_ui::ink::meta(cx))
                    .child(format!("{folder}/")),
            )
        })
        .child(
            // Never shrinks, so the folder gives way first, but no wider
            // than the cell, so a long name ends in an ellipsis rather than
            // running under the row's numbers.
            div()
                .flex_none()
                .max_w_full()
                .truncate()
                .text_color(cx.theme().foreground)
                .child(name.to_owned()),
        )
}

/// A diff's `+a −r` in the diff's own colours: the code surface's header.
pub(crate) fn diff_stats(lines: Option<Lines>, cx: &App) -> Option<Div> {
    let colors = palette::colors(cx);
    stats_in(lines, (colors.add, colors.remove))
}

/// `+a −r` in `add` and `remove`, a zero side left out.
fn stats_in(lines: Option<Lines>, (add, remove): (Hsla, Hsla)) -> Option<Div> {
    let lines = lines?;
    Some(
        h_flex()
            .flex_none()
            .gap_2()
            .text_small()
            .font_features(tnum())
            .when(lines.added > 0, |row| {
                row.child(div().text_color(add).child(format!("+{}", lines.added)))
            })
            .when(lines.removed > 0, |row| {
                row.child(
                    div()
                        .text_color(remove)
                        .child(format!("\u{2212}{}", lines.removed)),
                )
            }),
    )
}

/// A Workspace's change totals on its Board card: quiet metadata in the
/// meta ink, where a column of them in green and red would outshout the
/// names; nothing while they aren't known or the diff is empty, so a card
/// with no changes says nothing rather than `±0`.
pub(crate) fn change_stats(totals: Option<&ChangeTotals>, cx: &App) -> Option<Div> {
    let muted = ensemblr_ui::ink::meta(cx);
    stats_in(changed_lines(totals), (muted, muted))
}

/// [`change_stats`] in the diff's own green and red: a sidebar row's, as
/// Ensemblr 0.2's rows showed them.
pub(crate) fn change_stats_in_color(totals: Option<&ChangeTotals>, cx: &App) -> Option<Div> {
    diff_stats(changed_lines(totals), cx)
}

/// A Workspace's change totals as lines; `None` while they aren't known or
/// the diff is empty.
fn changed_lines(totals: Option<&ChangeTotals>) -> Option<Lines> {
    let totals = totals.filter(|totals| totals.added > 0 || totals.removed > 0)?;
    let lines = |count: u64| u32::try_from(count).unwrap_or(u32::MAX);
    Some(Lines {
        added: lines(totals.added),
        removed: lines(totals.removed),
    })
}

/// A status's letter in a 14 px slot, coloured where the diff colours
/// it: added and untracked green, deleted red, conflicted failed.
pub(crate) fn status_letter(status: &ChangeStatus, cx: &App) -> Div {
    let colors = palette::colors(cx);
    let color = match status {
        ChangeStatus::Added | ChangeStatus::Untracked => colors.add,
        ChangeStatus::Deleted => colors.remove,
        ChangeStatus::Conflicted => {
            crate::ui::status_mark::color(crate::model::status::Tone::Failed, cx)
        }
        ChangeStatus::Modified | ChangeStatus::Renamed { .. } => cx.theme().muted_foreground,
    };
    div()
        .flex_none()
        .w(px(14.))
        .text_small()
        .font_weight(FontWeight::SEMIBOLD)
        .font_family(cx.theme().mono_font_family.clone())
        .text_color(color)
        .child(words::letter(status))
}

/// A section's heading row: its name, small, semibold and muted, under a
/// 16 px gap, then whatever sits at its right.
pub(crate) fn heading(name: &'static str, cx: &App) -> Div {
    h_flex()
        .h(px(ROW + 16.))
        .pt_4()
        .px_3()
        .gap_2()
        .items_center()
        .text_small()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().muted_foreground)
        .child(name)
}

/// A quiet action at a row's or a heading's end: a ghost button in the
/// small regular type and the muted ink.
pub(crate) fn subtle(button: Button, cx: &App) -> Div {
    div()
        .flex_none()
        .font_weight(FontWeight::NORMAL)
        .child(button.ghost().text_color(cx.theme().muted_foreground))
}

/// `button` as the primary on a tinted band or banner, the PR band's and
/// the Missing banner's: neutral, never the accent, so no blue sits on a
/// tint ([`ensemblr_ui::state::neutral_primary_fills`]); while it can't
/// act, it takes the shared off look
/// ([`ensemblr_ui::state::disabled_primary`]).
pub(crate) fn neutral_primary(button: Button, on: bool, cx: &App) -> Button {
    if !on {
        let (fill, ink) = ensemblr_ui::state::disabled_primary(cx);
        return button
            .disabled(true)
            .bg(fill)
            .border_color(fill)
            .text_color(ink);
    }
    let fills = ensemblr_ui::state::neutral_primary_fills(cx);
    // A custom variant fills at a fifth of its colour: the fill is set on
    // the button itself, as `chrome::raised` sets its own.
    button
        .custom(
            ButtonCustomVariant::new(cx)
                .color(fills.rest)
                .foreground(fills.ink)
                .hover(fills.hover)
                .active(fills.pressed),
        )
        .bg(fills.rest)
}

/// How much of the failed hue a failure banner's edge keeps.
const BANNER_EDGE: f32 = 0.25;
/// How much of it its fill keeps.
const BANNER_TINT: f32 = 0.08;

/// A banner for something that stopped or failed: the failed hue's edge
/// and tint, the warning triangle, then `body` in the small type.
pub(crate) fn failed_banner(body: impl IntoElement, cx: &App) -> Div {
    let failed = ensemblr_ui::theme::hues(cx).failed;
    h_flex()
        .px_3()
        .py_2()
        .gap_2()
        .items_start()
        .rounded_lg()
        .border_1()
        .border_color(failed.opacity(BANNER_EDGE))
        .bg(failed.opacity(BANNER_TINT))
        .text_small()
        .child(
            Icon::new(IconName::TriangleAlert)
                .size_3p5()
                .flex_none()
                .mt(px(2.))
                .text_color(failed),
        )
        .child(div().flex_1().min_w_0().child(body))
}

/// The room round the tools inside their floating surface: a control's focus
/// ring, 3 px outside it, just fits, its corner the surface's own.
const FLOAT_PAD: f32 = 3.;

/// The floating tools' surface: a dense control, the room round it and the
/// surface's edges.
const FLOAT_HEIGHT: f32 = DENSE_CONTROL + 2. * FLOAT_PAD + 2.;

/// The room on every side of the island: above it, beside it, and below it
/// to the first row.
const FLOAT_GAP: f32 = space::INLINE;

/// The room a tab's content keeps at its top while its tools float there.
const FLOAT_ROOM: f32 = FLOAT_HEIGHT + 2. * FLOAT_GAP;

/// How far down [`FLOAT_ROOM`] the shade under the island stays solid: past
/// its middle, so a row is gone before it would show above the island.
const SHADE_SOLID: f32 = 0.6;

/// How tall the line between two of the island's controls is.
const DIVIDER: f32 = 16.;

/// The room the shown tab's content keeps at its top, in px: the floating
/// tools' while `review`'s tools float, none while they sit in the tab strip.
pub(crate) fn tools_room(review: &ReviewState) -> Option<Pixels> {
    review.tools_float().then_some(px(FLOAT_ROOM))
}

/// [`tools_room`] for content that brings its own padding at its top, a
/// banner, a line or the pull request's title: that much less, so it starts
/// as far under the island as a list's first row does.
pub(crate) fn padded_tools_room(review: &ReviewState) -> Option<Pixels> {
    tools_room(review).map(|room| room - px(space::INLINE))
}

/// The bar of a tab's pane that scrolls `handle`, starting under the island
/// while the pane keeps `room` for it, so its thumb is never behind it.
#[track_caller]
pub(crate) fn pane_bar<H: ScrollbarHandle + Clone>(handle: &H, room: Option<Pixels>) -> Div {
    let cut = room.map_or(px(0.), |room| room - px(FLOAT_GAP));
    scrollbars::pane_edge(&ShortBar {
        handle: handle.clone(),
        cut,
    })
    .top(cut)
}

/// A pane's scroll handle for a bar that is `cut` shorter than the pane. The
/// bar takes how far the pane scrolls from its content's height less the bar's
/// own, so the content counts as that much shorter too.
#[derive(Clone)]
struct ShortBar<H> {
    handle: H,
    cut: Pixels,
}

impl<H: ScrollbarHandle> ScrollbarHandle for ShortBar<H> {
    /// The pane's own bounds.
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.handle.viewport_bounds()
    }

    /// How far the pane is scrolled.
    fn offset(&self) -> Point<Pixels> {
        self.handle.offset()
    }

    /// Scrolls the pane to `offset`.
    fn set_offset(&self, offset: Point<Pixels>) {
        self.handle.set_offset(offset);
    }

    /// The content's size, as much shorter as the bar is.
    fn content_size(&self) -> Size<Pixels> {
        let content = self.handle.content_size();
        size(content.width, content.height - self.cut)
    }

    /// Tells the pane a drag of the thumb began.
    fn start_drag(&self) {
        self.handle.start_drag();
    }

    /// Tells the pane the drag ended.
    fn end_drag(&self) {
        self.handle.end_drag();
    }
}

/// The shade a pane scrolled to `offset` lays behind the island: rows fade
/// out as they pass under it rather than showing again above it. None at the
/// top, where nothing is under it, or without `room` for the island. It takes
/// the pointer from the rows it hides but lets the wheel through.
pub(crate) fn island_shade(offset: Pixels, room: Option<Pixels>, cx: &App) -> Option<Div> {
    let room = room.filter(|_| offset < px(0.))?;
    let background = cx.theme().background;
    Some(
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(room)
            .block_mouse_except_scroll()
            .bg(gpui::linear_gradient(
                180.,
                gpui::linear_color_stop(background, SHADE_SOLID),
                gpui::linear_color_stop(background.opacity(0.), 1.),
            )),
    )
}

/// The island's one row, the same on every tab: `context`, what the tab
/// shows, takes the room there is, and `actions`, what can be done to it, sit
/// at the end.
pub(crate) fn island_row(context: impl IntoElement, actions: Vec<AnyElement>) -> Div {
    h_flex()
        .w_full()
        .min_w_0()
        .gap_1()
        .child(h_flex().flex_1().min_w_0().gap_1().child(context))
        .children(actions)
}

/// A line of the island's that says how things stand and does nothing.
pub(crate) fn island_note(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .px_2()
        .truncate()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// The line between two of the island's controls that would read as one.
pub(crate) fn island_divider(cx: &App) -> Div {
    div()
        .flex_none()
        .w(px(1.))
        .h(px(DIVIDER))
        .bg(cx.theme().border)
}

/// A tab's `tools` after the tab strip, on a line with it.
pub(crate) fn strip_tools(tools: AnyElement, cx: &App) -> Div {
    h_flex()
        .flex_none()
        .h(px(STRIP_HEIGHT))
        .pr_2()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(tools)
}

/// The island (ADR 0313): a tab's `tools` floating over the top of its content, on one
/// opaque raised surface as wide as the panel, the same size and in the same
/// place on every tab. Rows scroll under it. It keeps the pointer from the row
/// beneath it but lets the wheel through.
pub(crate) fn floating_tools(tools: AnyElement, cx: &App) -> Div {
    h_flex()
        .absolute()
        .top(px(FLOAT_GAP))
        .left(px(FLOAT_GAP))
        .right(px(FLOAT_GAP))
        .child(
            island_surface(cx)
                .block_mouse_except_scroll()
                .probe("panel-tools-floating")
                .child(tools),
        )
}

/// The surface of [`floating_tools`], in `cx`'s colours. Rows rest right under
/// it, so its small shadow replaces the deep one `chrome::floating` casts in
/// dark, which would lie over the first of them.
fn island_surface(cx: &App) -> Div {
    let surface = h_flex()
        .w_full()
        .min_w_0()
        .h(px(FLOAT_HEIGHT))
        .p(px(FLOAT_PAD))
        .border_1()
        .border_color(cx.theme().border)
        .rounded(cx.theme().radius_lg)
        .bg(cx.theme().popover);
    ensemblr_ui::chrome::floating(surface, cx).shadow_sm()
}

/// A sentence in secondary text where a section's rows would be.
pub(crate) fn quiet(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .px_3()
        .py_1()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// `element` with a line one device pixel thin along its bottom, in the
/// panel's border colour (`docs/gpui.md` §Borders).
pub(crate) fn hairline_bottom(mut element: Div, window: &gpui::Window, cx: &App) -> Div {
    element.style().border_widths.bottom = Some(px(1. / window.scale_factor()).into());
    element.border_color(cx.theme().border)
}

/// The fill of a selected row: Concierge's 7% ink pill.
pub(crate) fn selected_fill(cx: &App) -> Hsla {
    Fill::Selected.color(cx)
}

/// The fill of a row under the pointer.
pub(crate) fn hover_fill(cx: &App) -> Hsla {
    Fill::Hover.color(cx)
}

/// A tab of `review`, made by `make` with the subscription that lays it
/// out again with `relayout` and redraws it whenever `review` changes;
/// laid out once now.
pub(crate) fn tab<T: 'static>(
    review: Entity<ReviewState>,
    relayout: fn(&mut T, &App),
    cx: &mut Context<'_, T>,
    make: impl FnOnce(Entity<ReviewState>, Vec<Subscription>) -> T,
) -> T {
    let subscriptions = vec![cx.observe(&review, move |tab, _, cx| {
        relayout(tab, cx);
        cx.notify();
    })];
    let mut tab = make(review, subscriptions);
    relayout(&mut tab, cx);
    tab
}

/// Whether `keys` open a row's menu: Shift+F10, the Board's chord, held
/// with no other modifier.
pub(crate) fn menu_key(keys: &gpui::Keystroke) -> bool {
    let mods = keys.modifiers;
    keys.key == "f10" && mods.shift && !(mods.control || mods.alt || mods.platform)
}

#[cfg(test)]
mod menu_key_tests {
    #[test]
    fn shift_f10_alone_opens_the_row_menu() {
        let keys = |text: &'static str| gpui::Keystroke::parse(text).unwrap();
        assert!(super::menu_key(&keys("shift-f10")));
        assert!(!super::menu_key(&keys("f10")));
        assert!(!super::menu_key(&keys("ctrl-shift-f10")));
    }
}

#[cfg(test)]
mod island_tests {
    use ensemblr_ui::theme::{self, Look};
    use gpui::{Styled as _, TestAppContext, div};
    use gpui_component::{Theme, ThemeMode};

    #[gpui::test]
    fn the_island_casts_the_small_shadow_in_both_modes(cx: &mut TestAppContext) {
        cx.update(|cx| theme::init_with(Look::Ensemblr, cx));
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| {
                Theme::change(mode, None, cx);
                let shadow = super::island_surface(cx).style().box_shadow.clone();
                assert_eq!(shadow, div().shadow_sm().style().box_shadow, "{mode:?}");
            });
        }
    }
}

#[cfg(test)]
mod short_bar_tests {
    use gpui::{Bounds, Pixels, Point, Size, point, px, size};
    use gpui_component::scroll::ScrollbarHandle;

    use super::ShortBar;

    /// How tall the pane is.
    const PANE: Pixels = px(400.);

    /// A pane whose content is as tall as this.
    struct Pane(Pixels);

    impl ScrollbarHandle for Pane {
        /// The pane at the window's corner.
        fn viewport_bounds(&self) -> Bounds<Pixels> {
            Bounds::new(point(px(0.), px(0.)), size(px(300.), PANE))
        }

        /// Never scrolled.
        fn offset(&self) -> Point<Pixels> {
            Point::default()
        }

        /// Stays where it is.
        fn set_offset(&self, _: Point<Pixels>) {}

        /// The content, as wide as the pane.
        fn content_size(&self) -> Size<Pixels> {
            size(px(300.), self.0)
        }
    }

    #[test]
    fn a_bar_below_the_island_scrolls_as_far_as_the_pane_does() {
        let cut = px(44.);
        for content in [PANE, px(1000.)] {
            let bar = ShortBar {
                handle: Pane(content),
                cut,
            };
            let reach = bar.content_size().height - (PANE - cut);
            assert_eq!(reach, content - PANE, "{content:?} tall");
        }
    }
}
