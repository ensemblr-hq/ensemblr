//! The one tooltip both apps show, on every control and row that has one.
//!
//! [`Tipped::tip`] puts a [`Tip`] on any interactive element, gpui-component's
//! `Button` included. The tip is a raised card on the popover's surface:
//! sized to its text and on one line when the text is short, with a
//! shortcut muted at its right; at most [`MAX_WIDTH`] wide when it is long,
//! wrapping inside, and cut with an ellipsis past [`MAX_LINES`] lines.
//! [`Tip::code`] sets a command or a path in the mono font, which breaks a
//! token anywhere when it has no space to break at.
//!
//! The tip places itself. GPUI puts a tooltip at the pointer and, near the
//! window's right edge, clamps it wrongly, so the card is drawn through
//! [`anchored`] at the spot [`place`] picks: below the pointer, else above
//! it, and always [`MARGIN`] inside the window's visible edges. A tip of a
//! control on the title band opens below the band, centred on the pointer,
//! so it never covers the breadcrumb beside the control. GPUI hands a
//! tooltip no bounds of the control it belongs to, so the band's height
//! stands in for them.

use std::cell::Cell;

use gpui::{
    Action, AnchoredPositionMode, AnyElement, AnyView, App, AppContext as _, AsKeystroke as _,
    Context, Decorations, Div, Edges, InteractiveElement, IntoElement, ParentElement as _, Pixels,
    Point, Render, SharedString, Size, Styled as _, Window, anchored, div, point, px, size,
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

/// What a tooltip says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tip {
    text: SharedString,
    shortcut: Option<SharedString>,
    code: bool,
    rising: bool,
}

/// How far above the composer's top edge a tip of its toolbar ends, in px.
pub const ABOVE_COMPOSER: f32 = crate::space::INLINE;

thread_local! {
    /// Each window's composer top, as its frame last painted: where a
    /// [`Tip::rising`] tip ends above.
    static COMPOSER_TOPS: std::cell::RefCell<std::collections::HashMap<gpui::WindowId, Pixels>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Records `top` as `window`'s composer top edge, as the composer paints.
fn composer_top(top: Pixels, window: &Window) {
    let id = window.window_handle().window_id();
    COMPOSER_TOPS.with_borrow_mut(|tops| tops.insert(id, top));
}

/// A probe to lay over the composer's frame (it fills its parent, which
/// must be `relative`): its toolbar's [`Tip::rising`] tips open above
/// this edge.
#[must_use]
pub fn composer_edge() -> impl IntoElement {
    gpui::canvas(
        |bounds: gpui::Bounds<Pixels>, window, _| composer_top(bounds.origin.y, window),
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The tip's top for `origin`, `height` tall: above the composer, ending
/// [`ABOVE_COMPOSER`] over its top edge `top`, when it fits under
/// `clear_top`; where [`place`] put it otherwise.
fn above_composer(
    origin: Point<Pixels>,
    height: Pixels,
    top: Pixels,
    clear_top: Pixels,
) -> Point<Pixels> {
    let y = top - px(ABOVE_COMPOSER) - height;
    if y >= clear_top {
        point(origin.x, y)
    } else {
        origin
    }
}

impl Tip {
    /// A tip in the interface's font.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            shortcut: None,
            code: false,
            rising: false,
        }
    }

    /// A tip of a composer toolbar control: it opens above the composer,
    /// [`ABOVE_COMPOSER`] over its top edge, so it never covers the draft.
    #[must_use]
    pub fn rising(self) -> Self {
        Self {
            rising: true,
            ..self
        }
    }

    /// A tip for a command, a path or other code: the mono font.
    pub fn code(text: impl Into<SharedString>) -> Self {
        Self {
            code: true,
            ..Self::new(text)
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
        let mut origin = place(pointer, shape.size(), viewport, clear, band);
        if self.rising {
            let id = window.window_handle().window_id();
            if let Some(top) = COMPOSER_TOPS.with_borrow(|tops| tops.get(&id).copied()) {
                origin = above_composer(origin, shape.size().height, top, clear.top);
            }
        }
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
        let Some(natural) = measure(&self.text, self.code, None) else {
            return Shape::new(max_width, 1);
        };
        if natural.widest <= room {
            return Shape::new(natural.widest.ceil() + chrome, natural.lines);
        }
        let wrapped = measure(&self.text, self.code, Some(room)).map_or(MAX_LINES, |m| m.lines);
        Shape::new(max_width, wrapped)
    }

    /// The raised card, `shape` wide.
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
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_family(family)
                    .line_clamp(MAX_LINES)
                    .text_ellipsis()
                    .child(self.text.clone()),
            )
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
}

impl Shape {
    /// `lines` of text, at most [`MAX_LINES`] shown.
    fn new(width: Pixels, lines: usize) -> Self {
        Self {
            width,
            lines: lines.clamp(1, MAX_LINES),
        }
    }

    fn size(self) -> Size<Pixels> {
        let lines = f32::from(u16::try_from(self.lines).unwrap_or(u16::MAX));
        size(self.width, px(lines * SMALL.line + 2. * (PAD_Y + BORDER)))
    }
}

/// What a tip keeps clear of on each side: [`MARGIN`], plus the client
/// inset where the window draws its own frame and shadow and isn't tiled.
fn keep_clear(window: &Window) -> Edges<Pixels> {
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
