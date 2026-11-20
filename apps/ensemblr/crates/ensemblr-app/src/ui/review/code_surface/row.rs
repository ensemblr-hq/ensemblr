//! A line row (plan §3.2): the gutter, old and new numbers and the sign,
//! fixed while the text scrolls sideways under one shared offset; the
//! text in the mono face on its line's tint, its syntax colours, changed
//! words and hidden characters laid over each other. A split row is two
//! of these, old on the left. A gap row opens its lines 20 at a time.

use ensemblr_core::review::anchor::Side;
use ensemblr_core::review::rows::GAP_STEP;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::scrollbars::GUTTER;
use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, ElementId, Entity, HighlightStyle, Hsla, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, SharedString, Styled as _, StyledText, div,
    linear_color_stop, linear_gradient, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, h_flex};

use super::{CodeSurface, runs};
use crate::model::review::diff_rows::{Kind, Piece};
use crate::model::review::text::{Drawn, MAX_COLUMNS};
use crate::state::review::Prefs;
use crate::state::review::code_doc::interact::Open;
use crate::state::review::code_doc::{CodeDoc, LINE};
use crate::strings::review::surface as words;
use crate::ui::review::palette::DiffColors;
use crate::ui::review::parts::tnum;

/// A line number's column.
pub(super) const NUMBER: f32 = 44.;

/// The sign's column.
pub(super) const SIGN: f32 = 16.;

/// A gap row's height.
pub(super) const GAP: f32 = 28.;

/// The text area's left padding.
pub(super) const PAD: f32 = 4.;

/// What a row is drawn with.
pub(super) struct Paint<'a> {
    pub(super) doc: &'a CodeDoc,
    pub(super) prefs: Prefs,
    pub(super) colors: DiffColors,
    pub(super) mono: SharedString,
    /// What the code draws on, and the ink for text no syntax colours.
    pub(super) ground: Hsla,
    pub(super) ink: Option<Hsla>,
    /// The ligature setting, read once per list.
    pub(super) features: Option<gpui::FontFeatures>,
    /// A line number's colour, lifted to read on `ground`, once per list.
    pub(super) number_ink: Hsla,
}

impl Paint<'_> {
    /// A row's face: the mono family, ligatures per the setting, the ink.
    fn face(&self, row: Div) -> Div {
        row.font_family(self.mono.clone())
            .when_some(self.features.clone(), Div::font_features)
            .when_some(self.ink, Div::text_color)
    }
}

/// The tint under a line of `kind`.
fn line_tint(kind: Kind, colors: &DiffColors) -> Option<Hsla> {
    match kind {
        Kind::Removed => Some(colors.remove_line),
        Kind::Added => Some(colors.add_line),
        Kind::Context | Kind::Plain => None,
    }
}

/// A gutter's number: 1-based, on a piece's first row only.
fn number(line: Option<u32>, first: bool, ink: Hsla) -> Div {
    div()
        .w(px(NUMBER))
        .flex_none()
        .pr_2()
        .text_right()
        .text_small()
        .font_features(tnum())
        .text_color(ink)
        .children(line.filter(|_| first).map(|line| (line + 1).to_string()))
}

/// A sign's column.
fn sign(kind: Kind, first: bool, colors: &DiffColors) -> Div {
    let (sign, color) = match kind {
        Kind::Removed => ("\u{2212}", colors.remove),
        Kind::Added => ("+", colors.add),
        Kind::Context | Kind::Plain => ("", colors.add),
    };
    div()
        .w(px(SIGN))
        .flex_none()
        .text_color(color)
        .when(first, |column| column.child(sign))
}

/// `piece` of `side`'s text as styled runs.
pub(super) fn text(paint: &Paint<'_>, side: Side, piece: &Piece, cx: &App) -> (StyledText, u32) {
    let Some(lines) = paint.doc.lines(side) else {
        return (StyledText::new(""), 0);
    };
    let raw = lines.line(piece.line);
    let max = if piece.cut.is_some() {
        u32::MAX
    } else {
        MAX_COLUMNS
    };
    let drawn = Drawn::of(raw, lines.ending(piece.line), paint.prefs.hidden, max);
    let syntax: Vec<_> = paint
        .doc
        .colours(side)
        .map(|colours| {
            colours
                .line(piece.line)
                .iter()
                .map(|(range, style)| (drawn.map_range(range.clone()), *style))
                .collect()
        })
        .unwrap_or_default();
    let word_tint = match piece.kind {
        Kind::Removed => Some(paint.colors.remove_word),
        Kind::Added => Some(paint.colors.add_word),
        Kind::Context | Kind::Plain => None,
    };
    let words: Vec<_> = word_tint
        .map(|tint| {
            paint
                .doc
                .words(side, piece.line)
                .iter()
                .map(|range| {
                    let style = HighlightStyle {
                        background_color: Some(tint),
                        ..HighlightStyle::default()
                    };
                    (drawn.map_range(range.clone()), style)
                })
                .collect()
        })
        .unwrap_or_default();
    let dim = HighlightStyle {
        color: Some(cx.theme().muted_foreground.opacity(0.7)),
        ..HighlightStyle::default()
    };
    let marks: Vec<_> = drawn
        .marks
        .iter()
        .map(|range| (range.clone(), dim))
        .collect();
    let runs = runs::merge(drawn.text.len(), &[&syntax, &words, &marks]);
    let columns = drawn.columns;
    let styled = match &piece.cut {
        None => StyledText::new(drawn.text).with_highlights(runs),
        Some(cut) => {
            let text = drawn.text.get(cut.clone()).unwrap_or_default().to_owned();
            let shifted = runs
                .into_iter()
                .filter_map(|(range, style)| {
                    let (start, end) = (range.start.max(cut.start), range.end.min(cut.end));
                    (start < end).then(|| (start - cut.start..end - cut.start, style))
                })
                .collect::<Vec<_>>();
            StyledText::new(text).with_highlights(shifted)
        }
    };
    (styled, columns)
}

/// The text column: clipped, scrolled sideways by its side's offset.
fn text_column(paint: &Paint<'_>, side: Side, piece: &Piece, cx: &App) -> Div {
    let (styled, columns) = text(paint, side, piece, cx);
    // A line that runs on past the column's right edge fades there, on the
    // row's own fill, so a cut token reads as more to scroll to.
    let split = paint.prefs.split && paint.doc.can_split();
    let area = super::text_area(paint.doc, split);
    let offset = paint.doc.offset(side, split);
    let drawn = f32::from(u16::try_from(columns).unwrap_or(u16::MAX)) * paint.doc.advance();
    let clipped = piece.cut.is_none() && drawn - offset > area;
    let ground = paint.ground;
    let fill = line_tint(piece.kind, &paint.colors).map_or(ground, |tint| ground.blend(tint));
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_hidden()
        .pl(px(PAD))
        .child(div().ml(px(-offset)).whitespace_nowrap().child(styled))
        .when(clipped, |column| {
            column.child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .h_full()
                    .w(px(CLIP_FADE))
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(fill.opacity(0.), 0.),
                        linear_color_stop(fill, 1.),
                    )),
            )
        })
}

/// The fade over a line cut at its column's right edge.
const CLIP_FADE: f32 = 32.;

/// Room past the widest line at the sideways scroll's end, so its last
/// character never sits on the edge.
pub(super) const RIGHT_GUTTER: f32 = 12.;

/// A unified row: both numbers, the sign, the text.
pub(super) fn unified(
    paint: &Paint<'_>,
    surface: &Entity<CodeSurface>,
    old: Option<u32>,
    new: Option<u32>,
    piece: &Piece,
    cx: &App,
) -> AnyElement {
    let side = if piece.kind == Kind::Removed {
        Side::Old
    } else {
        Side::New
    };
    let line = if side == Side::Old { old } else { new };
    let diff = paint.doc.content_is_diff();
    let numbers = h_flex()
        .h_full()
        .flex_none()
        .when(diff, |gutter| {
            gutter.child(number(old, piece.first, paint.number_ink))
        })
        .child(number(new, piece.first, paint.number_ink))
        .when(diff, |gutter| {
            gutter.child(sign(piece.kind, piece.first, &paint.colors))
        });
    let line = line.filter(|_| paint.doc.anchors(side));
    let gutter = comment_target(numbers, surface, side, line, cx);
    line_frame(paint, piece.kind)
        .child(gutter)
        .child(text_column(paint, side, piece, cx))
        .into_any_element()
}

/// A split side with no line: a neutral filler tint, also across from a
/// card on the other side.
pub(super) fn empty_side(cx: &App) -> Div {
    // Dark's muted sits close to the surface: it needs more to show.
    let strength = if cx.theme().is_dark() { 0.8 } else { 0.35 };
    div().bg(cx.theme().muted.opacity(strength))
}

/// A split row: old on the left, new on the right, a hairline between.
pub(super) fn split(
    paint: &Paint<'_>,
    surface: &Entity<CodeSurface>,
    left: Option<&Piece>,
    right: Option<&Piece>,
    cx: &App,
) -> AnyElement {
    let half = |side: Side, piece: Option<&Piece>, cx: &App| {
        let Some(piece) = piece else {
            return empty_side(cx).flex_1().min_w_0().h_full();
        };
        let gutter = h_flex()
            .h_full()
            .flex_none()
            .child(number(Some(piece.line), piece.first, paint.number_ink))
            .child(sign(piece.kind, piece.first, &paint.colors));
        h_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .when_some(line_tint(piece.kind, &paint.colors), Div::bg)
            .child(comment_target(
                gutter,
                surface,
                side,
                paint.doc.anchors(side).then_some(piece.line),
                cx,
            ))
            .child(text_column(paint, side, piece, cx))
    };
    // The right half's padding keeps its text clear of the scrollbar under
    // its tint. A flex basis never drops below its padding, so both halves
    // still get the same room for text.
    paint
        .face(h_flex().h(px(LINE)).w_full())
        .text_body()
        .child(half(Side::Old, left, cx))
        .child(div().w(px(1.)).h_full().flex_none().bg(cx.theme().border))
        .child(half(Side::New, right, cx).pr(px(GUTTER)))
        .into_any_element()
}

/// A line row's frame: its height, face and tint, the tint running under
/// the scrollbar and the text kept clear of it.
fn line_frame(paint: &Paint<'_>, kind: Kind) -> Div {
    paint
        .face(h_flex().h(px(LINE)).w_full())
        .text_body()
        .pr(px(GUTTER))
        .when_some(line_tint(kind, &paint.colors), Div::bg)
}

/// A gutter a press on opens the composer on `line` of `side`.
fn comment_target(
    gutter: Div,
    surface: &Entity<CodeSurface>,
    side: Side,
    line: Option<u32>,
    cx: &App,
) -> AnyElement {
    let Some(line) = line else {
        return gutter.into_any_element();
    };
    let surface = surface.clone();
    let hover = Fill::Quiet.color(cx);
    gutter
        .cursor_pointer()
        .hover(move |gutter| gutter.bg(hover))
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            let surface = surface.clone();
            window.defer(cx, move |window, cx| {
                surface.update(cx, |surface, cx| {
                    surface.comment_at(Some((side, line)), window, cx);
                });
            });
        })
        .into_any_element()
}

/// A gap row: its hidden lines, opened 20 at a time from either end or
/// all at once, app-side.
pub(super) fn gap(
    doc: &Entity<CodeDoc>,
    key: u32,
    old: &std::ops::Range<u32>,
    cx: &App,
) -> AnyElement {
    let hidden = old.end.saturating_sub(old.start);
    let open = |id: &'static str, label: SharedString, how: Open| {
        let doc = doc.clone();
        Button::new(SharedString::from(format!("{id}-{key}")))
            .ghost()
            .dense()
            .label(label)
            .on_click(move |_, _, cx| doc.update(cx, |doc, cx| doc.open_gap(key, how, cx)))
    };
    h_flex()
        .id(ElementId::from(SharedString::from(format!("gap-{key}"))))
        .h(px(GAP))
        .w_full()
        .pl(px(NUMBER))
        .gap_1()
        .bg(cx.theme().muted)
        .text_small()
        .text_color(cx.theme().muted_foreground)
        // A step shows only when it opens less than the whole gap.
        .when(hidden > GAP_STEP && old.start > 0, |row| {
            row.child(open("gap-up", words::GAP_UP.into(), Open::Up))
        })
        .when(hidden > GAP_STEP, |row| {
            row.child(open("gap-down", words::GAP_DOWN.into(), Open::Down))
        })
        .child(open("gap-all", words::gap_all(hidden).into(), Open::All))
        .into_any_element()
}
