//! The one tooltip both apps show, on every control and row that has one.
//!
//! [`Tipped::tip`] puts a [`Tip`] on any interactive element, gpui-component's
//! `Button` included. The tip is a raised card on the popover's surface:
//! sized to its text and on one line when the text is short, with a
//! shortcut muted at its right; at most [`MAX_WIDTH`] wide when it is long,
//! wrapping inside, and cut with an ellipsis past [`MAX_LINES`] lines.
//! [`Tip::code`] sets a command or a path in the mono font, which breaks a
//! token anywhere when it has no space to break at, and never inside a token
//! at a hyphen ([`no_break_after_hyphens`]).
//!
//! The tip places itself. GPUI puts a tooltip at the pointer and, near the
//! window's right edge, clamps it wrongly, so the card is drawn through
//! [`anchored`] at the spot [`place`] picks: below the pointer, else above
//! it, and always [`MARGIN`] inside the window's visible edges. A tip of a
//! control on the title band opens below the band, centred on the pointer,
//! so it never covers the breadcrumb beside the control. GPUI hands a
//! tooltip no bounds of the control it belongs to, so the band's height
//! stands in for them. A card that belongs beside a row, not at the pointer,
//! is placed by [`place_beside`].

use std::cell::Cell;

use gpui::{
    Action, AnchoredPositionMode, AnyElement, AnyView, App, AppContext as _, AsKeystroke as _,
    Bounds, Context, Decorations, Div, Edges, InteractiveElement, IntoElement, ParentElement as _,
    Pixels, Point, Render, SharedString, Size, Styled as _, Window, anchored, div, point, px, size,
};
use gpui_component::{ActiveTheme as _, kbd::Kbd};

use crate::type_ramp::{SMALL, TypeRamp as _};

/// The widest a tip grows, in px, when the window has the room.
pub const MAX_WIDTH: f32 = 420.;

/// The most lines a tip shows before it ends in an ellipsis. At
/// [`MAX_WIDTH`] that is about 440 characters of a command, so a long
/// command is shown whole and only a really long one is cut.
pub const MAX_LINES: usize = 8;

/// The space kept between a tip and the window's visible edges, in px.
pub const MARGIN: f32 = 8.;

/// How far below the pointer a tip starts, in px, so the cursor doesn't
/// cover its first line.
const BELOW_POINTER: f32 = 20.;
/// How far above the pointer a tip ends when it goes above, in px: clear
/// of the row the pointer is on.
const ABOVE_POINTER: f32 = 16.;
/// The card's padding, in px.
const PAD_X: f32 = 10.;
const PAD_Y: f32 = 6.;
/// The card's border, in px.
const BORDER: f32 = 1.;
/// The space between the text and the shortcut, in px.
const SHORTCUT_GAP: f32 = 12.;
/// How far below the title band a tip of one of its controls hangs, in px.
const BELOW_BAND: f32 = crate::space::TIGHT;
/// How far right of a row's edge a surface placed beside it starts, in px:
/// clear of the border of the panel the row is in. A hover card that stays
/// open while the pointer crosses to it fills this gap with an invisible
/// bridge of its own.
pub const BESIDE_GAP: f32 = MARGIN;
/// U+2060 WORD JOINER. UAX #14 forbids a line break on either side of it,
/// and it is zero-width and drawn as nothing. GPUI's line wrapper may break
/// after a hyphen-minus; code puts this after each one so a token such as
/// `--document-private-items` breaks at a space or not at all.
pub const NO_BREAK: char = '\u{2060}';

/// What a tooltip says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tip {
    text: SharedString,
    shortcut: Option<SharedString>,
    code: bool,
    detail: Option<SharedString>,
}

impl Tip {
    /// A tip in the interface's font.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            shortcut: None,
            code: false,
            detail: None,
        }
    }

    /// A tip for a command, a path or other code: the mono font, with no
    /// line break allowed after a hyphen ([`no_break_after_hyphens`]).
    pub fn code(text: impl Into<SharedString>) -> Self {
        let text: SharedString = text.into();
        Self {
            code: true,
            ..Self::new(no_break_after_hyphens(&text))
        }
    }

    /// Adds `text` under the tip's words, muted and in the mono font: the
    /// path or command the words act on, with no line break allowed after a
    /// hyphen, as [`Tip::code`] has.
    #[must_use]
    pub fn detail(self, text: impl Into<SharedString>) -> Self {
        let text: SharedString = text.into();
        Self {
            detail: Some(no_break_after_hyphens(&text).into()),
            ..self
        }
    }

    /// Shows `keys` muted at the tip's right.
    #[must_use]
    pub fn shortcut(self, keys: impl Into<SharedString>) -> Self {
        Self {
            shortcut: Some(keys.into()),
            ..self
        }
    }

    /// Shows the keys bound to `action` at the tip's right, when it has
    /// any; for a tooltip built where the window is at hand.
    #[must_use]
    pub fn shortcut_for(self, action: &dyn Action, window: &Window) -> Self {
        let Some(binding) = window.highest_precedence_binding_for_action(action) else {
            return self;
        };
        let keys: Vec<String> = binding
            .keystrokes()
            .iter()
            .map(|key| Kbd::format(key.as_keystroke()))
            .collect();
        self.shortcut(keys.join(" "))
    }

    /// The tip as GPUI's tooltip view, placed by the pointer where it is now.
    pub fn build(self, window: &mut Window, cx: &mut App) -> AnyView {
        let pointer = window.mouse_position();
        cx.new(|_| TipView { tip: self, pointer }).into()
    }

    /// The tip as it is drawn for a pointer at `pointer`, in window
    /// coordinates. What [`Self::build`]'s view renders; snapshot scenes
    /// draw it directly, since they can't hover.
    pub fn render_at(&self, pointer: Point<Pixels>, window: &mut Window, cx: &App) -> AnyElement {
        let clear = keep_clear(window);
        let viewport = window.viewport_size();
        let theme = cx.theme();
        let measure = |text: &SharedString, code: bool, wrap: Option<Pixels>| {
            let mut style = window.text_style();
            style.font_family = if code {
                theme.mono_font_family.clone()
            } else {
                theme.font_family.clone()
            };
            let run = style.to_run(text.len());
            let lines = window
                .text_system()
                .shape_text(text.clone(), px(SMALL.size), &[run], wrap, None)
                .ok()?;
            let widest = lines.iter().map(|line| line.width()).max()?;
            let count = lines
                .iter()
                .map(|line| line.wrap_boundaries().len() + 1)
                .sum();
            Some(Measured {
                widest,
                lines: count,
            })
        };
        let shape = self.shape(max_width(viewport.width, clear), measure);
        let band_top = clear.top - px(MARGIN);
        let band = band_top..band_top + px(crate::title_bar::HEIGHT);
        let origin = place(pointer, shape.size(), viewport, clear, band);
        anchored()
            .position_mode(AnchoredPositionMode::Window)
            .position(origin)
            .child(self.card(&shape, cx))
            .into_any_element()
    }

    /// The card's width and lines when it may be at most `max_width` wide,
    /// its text measured by `measure`: the text, whether it is code, and
    /// the width to wrap at, if any.
    fn shape(
        &self,
        max_width: Pixels,
        measure: impl Fn(&SharedString, bool, Option<Pixels>) -> Option<Measured>,
    ) -> Shape {
        let shortcut = self.shortcut.as_ref().map_or(Pixels::ZERO, |keys| {
            let width = measure(keys, false, None).map_or(Pixels::ZERO, |keys| keys.widest);
            width.ceil() + px(SHORTCUT_GAP)
        });
        let chrome = px(2. * (PAD_X + BORDER)) + shortcut;
        let room = (max_width - chrome).max(px(1.));
        let parts = [(Some(&self.text), self.code), (self.detail.as_ref(), true)];
        let mut widest = Pixels::ZERO;
        let mut lines = [0, 0];
        for (slot, (text, code)) in lines.iter_mut().zip(parts.iter()) {
            let Some(text) = text else { continue };
            let Some(natural) = measure(text, *code, None) else {
                return Shape::new(max_width, 1);
            };
            widest = widest.max(natural.widest);
            *slot = natural.lines;
        }
        if widest <= room {
            return Shape::split(widest.ceil() + chrome, lines);
        }
        let mut wrapped = [0, 0];
        for (slot, (text, code)) in wrapped.iter_mut().zip(parts.iter()) {
            let Some(text) = text else { continue };
            *slot = measure(text, *code, Some(room)).map_or(MAX_LINES, |m| m.lines);
        }
        Shape::split(max_width, wrapped)
    }

    /// The raised card, `shape` wide. The text keeps at most [`MAX_LINES`]
    /// lines and the detail what is left of them (one at least), the same
    /// budget `shape` measured, so the card is as tall as it was sized. A tip
    /// without a detail is the plain card.
    fn card(&self, shape: &Shape, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        let family = if self.code {
            theme.mono_font_family.clone()
        } else {
            theme.font_family.clone()
        };
        surface(cx)
            .flex()
            .flex_row()
            .w(shape.width)
            .items_start()
            .gap(px(SHORTCUT_GAP))
            .font_family(theme.font_family.clone())
            .text_small()
            .child(match self.detail.clone() {
                None => div()
                    .flex_1()
                    .min_w_0()
                    .font_family(family)
                    .line_clamp(MAX_LINES)
                    .text_ellipsis()
                    .child(self.text.clone()),
                Some(detail) => div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .min_w_0()
                            .font_family(family)
                            .line_clamp(MAX_LINES - shape.detail_lines)
                            .text_ellipsis()
                            .child(self.text.clone()),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .font_family(theme.mono_font_family.clone())
                            .text_color(theme.muted_foreground)
                            .line_clamp(shape.detail_lines)
                            .text_ellipsis()
                            .child(detail),
                    ),
            })
            .children(self.shortcut.clone().map(|keys| {
                div()
                    .flex_none()
                    .text_color(theme.muted_foreground)
                    .child(keys)
            }))
    }
}

impl From<&'static str> for Tip {
    fn from(text: &'static str) -> Self {
        Self::new(text)
    }
}

impl From<String> for Tip {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

impl From<SharedString> for Tip {
    fn from(text: SharedString) -> Self {
        Self::new(text)
    }
}

impl From<ensemblr_lang::Msg> for Tip {
    /// A tip of the message, in the language on screen.
    fn from(message: ensemblr_lang::Msg) -> Self {
        Self::new(message.get())
    }
}

/// The raised card every tooltip and hover preview floats on: the
/// popover's surface, border, corners and shadow, and the tooltip's
/// padding. A preview richer than a [`Tip`], such as the timeline rail's,
/// puts its own content on it and places it itself.
pub fn surface(cx: &App) -> Div {
    let theme = cx.theme();
    let card = div()
        .px(px(PAD_X))
        .py(px(PAD_Y))
        .bg(theme.popover)
        .text_color(theme.popover_foreground)
        .border(px(BORDER))
        .border_color(theme.border)
        .rounded(theme.radius)
        .shadow_md();
    crate::chrome::floating(card, cx)
}

/// How far the pointer moves from where it pressed the element before the
/// tip may show again, in px. GPUI's press hides a shown tooltip but not
/// one still waiting out its delay, which then opened after the click,
/// over the menu the click opened and with words from before it
/// (`docs/gpui.md` §Tooltips).
const AWAY_FROM_PRESS: f32 = 4.;

/// Whether a tip whose element was last pressed at `pressed` stays away
/// with the pointer at `pointer`.
fn quiet_after(pressed: Option<Point<Pixels>>, pointer: Point<Pixels>) -> bool {
    pressed.is_some_and(|pressed| {
        (pointer.x - pressed.x).abs() < px(AWAY_FROM_PRESS)
            && (pointer.y - pressed.y).abs() < px(AWAY_FROM_PRESS)
    })
}

thread_local! {
    /// Where the pointer last pressed an element with a tip. One for the
    /// thread: the element is built again every frame, so a cell of its
    /// own would be a new, empty one by the time its tip builds.
    static PRESSED: Cell<Option<Point<Pixels>>> = const { Cell::new(None) };
}

/// Puts `build`'s tip on `element`, unless it would open where the pointer
/// just pressed.
fn tip_on<E: InteractiveElement>(
    mut element: E,
    build: impl Fn(&mut Window, &mut App) -> AnyView + 'static,
) -> E {
    element
        .interactivity()
        .capture_any_mouse_down(|event, _, _| PRESSED.set(Some(event.position)));
    element.interactivity().tooltip(move |window, cx| {
        if quiet_after(PRESSED.get(), window.mouse_position()) {
            cx.new(|_| gpui::Empty).into()
        } else {
            build(window, cx)
        }
    });
    element
}

/// A [`Tip`] on any interactive element.
pub trait Tipped: InteractiveElement + Sized {
    /// Shows `tip` while the pointer rests on the element. The element
    /// needs an id, as every GPUI tooltip does; a `Button` has one.
    #[must_use]
    fn tip(self, tip: impl Into<Tip>) -> Self {
        let tip = tip.into();
        tip_on(self, move |window, cx| tip.clone().build(window, cx))
    }

    /// [`Self::tip`], with the keys bound to `action` muted at its right.
    #[must_use]
    fn tip_with_action(self, tip: impl Into<Tip>, action: &dyn Action) -> Self {
        let (tip, action) = (tip.into(), action.boxed_clone());
        tip_on(self, move |window, cx| {
            tip.clone()
                .shortcut_for(action.as_ref(), window)
                .build(window, cx)
        })
    }
}

impl<T: InteractiveElement> Tipped for T {}

/// GPUI's tooltip view of a [`Tip`], placed by where the pointer was when
/// it opened.
struct TipView {
    tip: Tip,
    pointer: Point<Pixels>,
}

impl Render for TipView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        self.tip.render_at(self.pointer, window, cx)
    }
}

/// `text` with [`NO_BREAK`] after every hyphen-minus, for mono command text
/// that GPUI's line wrapper would otherwise break after a hyphen, inside a
/// token. The joiner is zero-width and drawn as nothing, so measure and draw
/// this text, not the original.
///
/// # Arguments
/// * `text` - the command or path as the user knows it.
///
/// Returns the text to measure and draw.
#[must_use]
pub fn no_break_after_hyphens(text: &str) -> String {
    let mut joined = String::with_capacity(text.len());
    for c in text.chars() {
        joined.push(c);
        if c == '-' {
            joined.push(NO_BREAK);
        }
    }
    joined
}

/// What a text measures: its widest line, and how many lines it takes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Measured {
    widest: Pixels,
    lines: usize,
}

/// A card's width and how many lines it shows.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shape {
    width: Pixels,
    lines: usize,
    detail_lines: usize,
}

impl Shape {
    /// `lines` of text, at most [`MAX_LINES`] shown.
    fn new(width: Pixels, lines: usize) -> Self {
        Self {
            width,
            lines: lines.clamp(1, MAX_LINES),
            detail_lines: 0,
        }
    }

    /// A card of the words' `lines[0]` and the detail's `lines[1]` (0 for
    /// none), within one [`MAX_LINES`] budget: the words keep at most
    /// `MAX_LINES - 1` while a detail follows, and the detail gets what is
    /// left, one line at least. [`Tip::card`] clamps by the same numbers.
    fn split(width: Pixels, lines: [usize; 2]) -> Self {
        if lines[1] == 0 {
            return Self::new(width, lines[0]);
        }
        let words = lines[0].clamp(1, MAX_LINES - 1);
        let detail_lines = lines[1].clamp(1, MAX_LINES - words);
        Self {
            width,
            lines: words + detail_lines,
            detail_lines,
        }
    }

    fn size(self) -> Size<Pixels> {
        let lines = f32::from(u16::try_from(self.lines).unwrap_or(u16::MAX));
        size(self.width, px(lines * SMALL.line + 2. * (PAD_Y + BORDER)))
    }
}

/// What a tip keeps clear of on each side: [`MARGIN`], plus the client
/// inset where the window draws its own frame and shadow and isn't tiled.
pub fn keep_clear(window: &Window) -> Edges<Pixels> {
    let inset = window.client_inset().unwrap_or_default();
    let frame = match window.window_decorations() {
        Decorations::Server => Edges::default(),
        Decorations::Client { tiling } => Edges {
            top: if tiling.top { Pixels::ZERO } else { inset },
            right: if tiling.right { Pixels::ZERO } else { inset },
            bottom: if tiling.bottom { Pixels::ZERO } else { inset },
            left: if tiling.left { Pixels::ZERO } else { inset },
        },
    };
    frame.map(|edge| *edge + px(MARGIN))
}

/// The widest a tip may be in a window `viewport_width` wide.
fn max_width(viewport_width: Pixels, clear: Edges<Pixels>) -> Pixels {
    (viewport_width - clear.left - clear.right)
        .min(px(MAX_WIDTH))
        .max(px(1.))
}

/// Where a tip of `tip` size goes for a pointer at `pointer`: below it
/// when it fits, else above it, else on the side with more room; starting
/// at the pointer and shifted left to stay `clear` of the window's edges.
/// A pointer on `band`, the title band's top and bottom edges, puts the tip
/// under the band instead (see [`below_band`]).
fn place(
    pointer: Point<Pixels>,
    tip: Size<Pixels>,
    viewport: Size<Pixels>,
    clear: Edges<Pixels>,
    band: std::ops::Range<Pixels>,
) -> Point<Pixels> {
    let right = viewport.width - clear.right;
    let bottom = viewport.height - clear.bottom;
    if pointer.y < band.end {
        return below_band(pointer, tip, right, clear.left, band);
    }
    let x = pointer.x.min(right - tip.width).max(clear.left);
    let below = pointer.y + px(BELOW_POINTER);
    let above = pointer.y - px(ABOVE_POINTER) - tip.height;
    let y = if below + tip.height <= bottom {
        below
    } else if above >= clear.top {
        above
    } else if bottom - pointer.y >= pointer.y - clear.top {
        bottom - tip.height
    } else {
        clear.top
    };
    point(x, y.min(bottom - tip.height).max(clear.top))
}

/// Where a surface of `tip` size goes beside the row at `row`: [`BESIDE_GAP`]
/// right of the row's right edge, its top on the row's top, or its bottom on
/// the row's bottom when it would run past the window's bottom; kept `clear`
/// of the window's edges. `None` when it doesn't fit to the row's right, for
/// the caller to place it at the pointer with [`place`].
///
/// # Arguments
/// * `row` - the hovered row's bounds, in window coordinates.
/// * `tip` - the size of the surface to place.
/// * `viewport` - the window's size.
/// * `clear` - what to keep clear of on each side, see [`keep_clear`].
#[must_use]
pub fn place_beside(
    row: Bounds<Pixels>,
    tip: Size<Pixels>,
    viewport: Size<Pixels>,
    clear: Edges<Pixels>,
) -> Option<Point<Pixels>> {
    let x = row.right() + px(BESIDE_GAP);
    let bottom = viewport.height - clear.bottom;
    if x + tip.width > viewport.width - clear.right || tip.height > bottom - clear.top {
        return None;
    }
    let y = if row.top() + tip.height <= bottom {
        row.top()
    } else {
        row.bottom() - tip.height
    };
    Some(point(x, y.min(bottom - tip.height).max(clear.top)))
}

/// A title-band tip's spot: [`BELOW_BAND`] under `band`, centred on the
/// pointer, so it never covers the breadcrumb or another band control;
/// kept between `left` and `right`.
fn below_band(
    pointer: Point<Pixels>,
    tip: Size<Pixels>,
    right: Pixels,
    left: Pixels,
    band: std::ops::Range<Pixels>,
) -> Point<Pixels> {
    let x = pointer.x - tip.width / 2.;
    point(
        x.min(right - tip.width).max(left),
        band.end + px(BELOW_BAND),
    )
}

#[cfg(test)]
mod tests;
