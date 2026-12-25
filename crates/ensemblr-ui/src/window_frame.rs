//! The Main window's frame: rounded corners, a soft shadow and the edges it
//! resizes from. The window draws its own decorations (CSD), so the app
//! draws these too.
//!
//! gpui-component wraps every window in its `window_border`, whose corners
//! are square: GPUI clips to rectangles, so a frame that doesn't know the
//! content can't round it. The Main window does know it: only the frame
//! paints at its corners, because the title bar and the sidebar are
//! transparent and the content panel is inset, the way Zed rounds its
//! windows.
//!
//! The overlays (the Quick panel and Computer use's windows) are cards with
//! rounded corners of their own; they ask to be [`bare`]: no frame, and
//! nothing painted behind them.
//!
//! Root plugins decorate the window's surface in the order they were
//! registered. [`Capture`], registered before gpui-component, takes the
//! surface of a window that asked for its own look before `window_border`
//! sees it; [`Frame`], registered after, drops `window_border`'s wrapper and
//! gives the surface that look instead. Every other window keeps
//! `window_border`.
//!
//! An open dialog dims the window. gpui-component's backdrop would cover the
//! whole surface, shadow and corners included, so the theme leaves it
//! transparent and [`Frame`]'s layer dims the window's own shape instead,
//! fading in and out with the dialog.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use gpui::base::motion::Presence;
use gpui::base::{Root, RootPlugin};
use gpui::{
    AnyElement, App, Bounds, BoxShadow, Context, Corners, CursorStyle, Decorations, Div, Edges,
    Global, Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Pixels,
    Point, Render, ResizeEdge, Size, Stateful, Styled, Tiling, Window, WindowId, div, hsla, point,
    px, relative, size,
};
use gpui_component::{ActiveTheme as _, WindowExt as _};

use crate::background_blur::{self, Blur};
use crate::parts::no_text_selection;
use crate::theme;

mod stacked;

pub use self::stacked::over_chrome;

/// How far the visible frame sits inside the window's surface, leaving room
/// for its shadow. gpui-component's dialogs and sheets read it back from the
/// window to lay themselves out.
const SHADOW_INSET: Pixels = px(24.);

/// The soft shadow's blur. GPUI draws a shadow out to three times its blur,
/// and cuts it off at the surface's edge, so the blur, its offset and its
/// spread together stay within [`SHADOW_INSET`].
const SHADOW_BLUR: Pixels = px(7.);

/// How round the frame's corners are.
pub const RADIUS: Pixels = px(12.);

/// How wide the nearly opaque rim inside the frame's edge is: one logical
/// pixel, as far as the blur region's steps stray from a corner's curve.
const RIM_WIDTH: Pixels = px(1.);

/// How opaque that rim is.
const RIM_OPACITY: f32 = 0.85;

/// How far either side of the frame's edge a press starts a resize.
const RESIZE_REACH: Pixels = px(4.);

/// The line height of text in these windows, against its size.
const LINE_HEIGHT: f32 = 1.45;

/// How a window that doesn't want `window_border` looks instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    /// In the rounded frame.
    Rounded,
    /// As its view paints itself, on nothing.
    Bare,
}

/// The windows that asked for a look of their own.
#[derive(Default)]
struct Looks(HashMap<WindowId, Look>);

impl Global for Looks {}

/// Registers the plugin that takes the surface of a framed window. Call it
/// before `gpui_component::init`, then [`register_frame`] after.
pub(crate) fn register_capture(cx: &mut App) {
    Root::register_plugin(cx, Capture::new);
}

/// Registers the plugin that draws the frame. Call it after
/// `gpui_component::init`.
pub(crate) fn register_frame(cx: &mut App) {
    Root::register_plugin(cx, Frame::new);
}

/// Gives `window` the rounded frame. Call it while building the window's
/// view, before its first frame.
pub fn round(window: &Window, cx: &mut App) {
    set_look(window, Look::Rounded, cx);
}

/// Leaves `window` to its view, which paints its own rounded background:
/// no frame, and nothing behind it. Call it while building the view.
pub fn bare(window: &Window, cx: &mut App) {
    set_look(window, Look::Bare, cx);
}

/// `color` as translucent chrome paints it: as it is where the compositor
/// blurs what shows through, and opaque where it doesn't, so text on the
/// chrome stays readable whatever is behind the window. Increased contrast
/// paints it opaque everywhere (phase 15 §1.9).
#[must_use]
pub fn see_through(color: Hsla, cx: &App) -> Hsla {
    let blurred = !cx.has_global::<Offscreen>()
        && background_blur::available(cx)
        && theme::contrast(cx) == theme::Contrast::Normal;
    see_through_when(color, blurred)
}

/// Marks an app whose windows render offscreen, for the snapshots: nothing
/// is behind them to blur, so [`see_through`] paints the chrome opaque, as
/// it does where the compositor can't blur. Without it macOS, where blur is
/// always on offer, composites the translucent chrome over black.
#[derive(Debug, Default)]
pub(crate) struct Offscreen;

impl Global for Offscreen {}

fn see_through_when(color: Hsla, blurred: bool) -> Hsla {
    if blurred {
        color
    } else {
        Hsla { a: 1., ..color }
    }
}

fn set_look(window: &Window, look: Look, cx: &mut App) {
    // Joined now, so `see_through` knows before the first frame.
    background_blur::connect(window, cx);
    cx.default_global::<Looks>()
        .0
        .insert(window.window_handle().window_id(), look);
}

fn look(window: &Window, cx: &App) -> Option<Look> {
    cx.try_global::<Looks>()
        .and_then(|looks| looks.0.get(&window.window_handle().window_id()).copied())
}

/// Holds the surface of a window with a look of its own between the two
/// plugins' turns. Empty between frames.
struct Capture {
    surface: RefCell<Option<AnyElement>>,
}

impl Capture {
    const fn new(_: &mut Window, _: &mut Context<'_, Self>) -> Self {
        Self {
            surface: RefCell::new(None),
        }
    }
}

impl Render for Capture {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        gpui::Empty
    }
}

impl RootPlugin for Capture {
    fn decorate(
        &self,
        surface: AnyElement,
        _root: &Root,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        if look(window, cx).is_none() {
            return surface;
        }
        self.surface.replace(Some(surface));
        // What `window_border` wraps; `Frame` throws it away.
        div().into_any_element()
    }
}

/// Gives the surface `Capture` took its window's look, and blurs what is
/// behind that look's shape.
struct Frame {
    /// The window's blur, once attached; `None` where it can't have one.
    blur: RefCell<Option<Blur>>,
    /// Whether attaching was tried. Once per window: a surface takes one
    /// background effect.
    tried_blur: Cell<bool>,
    /// Whether the dialog dim showed last frame, fading in, held, or
    /// fading out after its dialog closed.
    dimmed: bool,
}

impl Frame {
    const fn new(_: &mut Window, _: &mut Context<'_, Self>) -> Self {
        Self {
            blur: RefCell::new(None),
            tried_blur: Cell::new(false),
            dimmed: false,
        }
    }

    /// Blurs behind `look`'s shape on `window`, attaching the blur the first
    /// time.
    fn blur(&self, look: Look, window: &mut Window, cx: &mut App) {
        if background_blur::refresh(cx) {
            // The compositor started or stopped blurring; `see_through`
            // changes with it.
            window.request_animation_frame();
        }
        if !self.tried_blur.replace(true) {
            self.blur.replace(Blur::attach(window, cx));
        }
        if let Some(blur) = self.blur.borrow_mut().as_mut() {
            let (bounds, radii) = shape(look, window);
            blur.set(bounds, radii, cx);
        }
    }
}

impl Render for Frame {
    // The Root's layers render once the Root itself has, so unlike the hooks
    // below this can read the window's dialogs.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        dialog_dim(&mut self.dimmed, window, cx)
    }
}

impl RootPlugin for Frame {
    fn style(&self, surface: &mut Stateful<Div>, window: &mut Window, cx: &mut App) {
        // The frame or the view paints the background, rounded; the
        // surface's own square one would show past the corners. Text sits
        // on tighter lines than GPUI's golden-ratio default.
        if look(window, cx).is_some() {
            let style = surface.style();
            style.background = Some(gpui::transparent_black().into());
            style.text.line_height = Some(relative(LINE_HEIGHT));
            style.text.font_fallbacks = theme::ui_font_fallbacks(cx);
        }
    }

    fn decorate(
        &self,
        surface: AnyElement,
        root: &Root,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let captured = root
            .plugin::<Capture>()
            .and_then(|capture| capture.read(cx).surface.take());
        let (Some(content), Some(look)) = (captured, look(window, cx)) else {
            return surface;
        };
        self.blur(look, window, cx);
        match look {
            Look::Rounded => frame(content, window, cx),
            Look::Bare => content,
        }
    }
}

/// Where `look` shows on `window`, and how round its corners are: the frame
/// inside its shadow, or the whole surface of a bare window.
///
/// Measured from the window geometry's corner, which is where `KWin` reads a
/// blur region from, though the protocol says the surface's: for a framed
/// window that is the frame's corner, past the shadow.
///
/// The size is the surface's now: `window_bounds` gives a maximized
/// window's size from before it was maximized.
fn shape(look: Look, window: &Window) -> (Bounds<Pixels>, Corners<Pixels>) {
    let surface = window.viewport_size();
    let whole = Bounds::new(Point::default(), surface);
    match (look, window.window_decorations()) {
        (Look::Bare, _) => (whole, Corners::all(RADIUS)),
        (Look::Rounded, Decorations::Server) => (whole, Corners::all(px(0.))),
        (Look::Rounded, Decorations::Client { tiling }) => {
            let insets = insets(tiling);
            let frame = Bounds::new(
                Point::default(),
                size(
                    surface.width - insets.left - insets.right,
                    surface.height - insets.top - insets.bottom,
                ),
            );
            (frame, corners(tiling))
        }
    }
}

/// The frame's corners: round while the window floats free, and square all
/// round once any edge is tiled, as GTK draws a tiled window. `KWin` reports
/// only the edges that touch the screen, so a corner between two tiled
/// neighbours would otherwise stay round.
fn corners(tiling: Tiling) -> Corners<Pixels> {
    Corners::all(if tiling.is_tiled() { px(0.) } else { RADIUS })
}

/// While a dialog is open, the window's shape, dimmed: over the view, and
/// under the dialog, which GPUI draws after everything else. It fades in
/// as the dialog does and out as the last one closes, on the dialog's own
/// fade ([`crate::dialog::fade`]), so neither pops ahead of the other; the
/// shadow fades with it. `dimmed` says whether it showed last frame.
/// Nothing for a window without a look of its own, or with no dialog open
/// or fading out.
fn dialog_dim(dimmed: &mut bool, window: &mut Window, cx: &mut App) -> AnyElement {
    let open = window.has_active_dialog(cx);
    // A fade sampled first while absent would run its whole length with
    // nothing to show, so it starts with the first dialog.
    let fade = (open || *dimmed).then(|| {
        Presence::new(DIM_FADE, open)
            .transition(crate::dialog::fade(cx))
            .sample(window, cx)
    });
    let fade = fade.filter(|fade| fade.should_render());
    *dimmed = fade.is_some();
    let Some(fade) = fade else {
        crate::dialog::forget_shown(window);
        return gpui::Empty.into_any_element();
    };
    let Some(look) = look(window, cx) else {
        return gpui::Empty.into_any_element();
    };
    let radii = layer_corners(look, window.window_decorations(), window.scale_factor());
    let dark = cx.theme().is_dark();
    // The dialog's shadow, under it and over the dim, so the dialog lifts
    // off the dimmed window; gpui-component's own barely shows there.
    let shadow = crate::dialog::begin_frame(window).map(|shown| {
        div()
            .absolute()
            .left(shown.origin.x)
            .top(shown.origin.y)
            .w(shown.size.width)
            .h(shown.size.height)
            .rounded(cx.theme().radius_lg)
            .shadow(crate::chrome::dialog_shadow(dark))
    });
    div()
        .debug_selector(|| "dialog-dim".to_owned())
        .absolute()
        .inset_0()
        .bg(dim(dark, cx.theme().foreground))
        .rounded_tl(radii.top_left)
        .rounded_tr(radii.top_right)
        .rounded_bl(radii.bottom_left)
        .rounded_br(radii.bottom_right)
        .children(shadow)
        .opacity(fade.progress)
        .into_any_element()
}

/// The dialog dim's fade, one per window.
const DIM_FADE: &str = "dialog-dim-fade";

/// The corners of the box the Root's layers fill, at `scale`: a bare
/// window's card, the whole surface of a window the desktop decorates, or
/// the frame inside its hairline border.
fn layer_corners(look: Look, decorations: Decorations, scale: f32) -> Corners<Pixels> {
    match (look, decorations) {
        (Look::Bare, _) => Corners::all(RADIUS),
        (Look::Rounded, Decorations::Server) => Corners::all(px(0.)),
        (Look::Rounded, Decorations::Client { tiling }) => {
            let hairline = px(1. / scale);
            corners(tiling).map(|radius| (*radius - hairline).max(px(0.)))
        }
    }
}

/// How much black an open dialog lays over a dark window, the title band
/// and sidebar included. At 0.55 a dark page went almost to black; at 0.4
/// the dialog still read as part of a live window.
const DARK_DIM: f32 = 0.45;

/// How much a cool slate an open dialog lays over a light window: enough
/// that the sidebar and title band visibly step back, as dark's does. At
/// 0.08 the light scrim barely registered.
const LIGHT_DIM: f32 = 0.2;

/// What an open dialog dims the window with: a cool slate, faintly, in
/// light mode, and black in dark mode, where the ink is light.
fn dim(dark: bool, _ink: Hsla) -> Hsla {
    if dark {
        hsla(0., 0., 0., DARK_DIM)
    } else {
        hsla(220. / 360., 0.25, 0.2, LIGHT_DIM)
    }
}

/// `content` in the frame: inset for the shadow on every side that isn't
/// tiled, with a border and rounded corners where it floats free.
fn frame(content: AnyElement, window: &mut Window, cx: &App) -> AnyElement {
    let chrome = see_through(cx.theme().sidebar, cx);
    let Decorations::Client { tiling } = window.window_decorations() else {
        return div()
            .size_full()
            .bg(chrome)
            .child(content)
            .into_any_element();
    };
    // Kept even when every side is tiled: clearing it makes the first resize
    // after a restore count the shadow twice.
    window.set_client_inset(SHADOW_INSET);
    let insets = insets(tiling);
    let corners = corners(tiling);
    let size = window.viewport_size();
    let shadows = shadows(
        chrome,
        cx.theme().is_dark(),
        window.is_window_active(),
        tiling.is_tiled(),
    );
    div()
        .id("window-frame")
        .size_full()
        .pt(insets.top)
        .pb(insets.bottom)
        .pl(insets.left)
        .pr(insets.right)
        .on_mouse_down(MouseButton::Left, |_, window, _| {
            let Decorations::Client { tiling } = window.window_decorations() else {
                return;
            };
            let size = window.viewport_size();
            if let Some(edge) = resize_edge(window.mouse_position(), size, tiling) {
                window.start_window_resize(edge);
            }
        })
        .child(
            hairline_edges(
                div()
                    .size_full()
                    .overflow_hidden()
                    .bg(chrome)
                    .border_color(cx.theme().window_border)
                    .rounded_tl(corners.top_left)
                    .rounded_tr(corners.top_right)
                    .rounded_bl(corners.bottom_left)
                    .rounded_br(corners.bottom_right)
                    .shadow(shadows),
                tiling,
                window.scale_factor(),
            )
            .child(content),
        )
        .children(resize_zones(size, tiling))
        .into_any_element()
}

/// `frame` with a border one device pixel wide on each side that isn't
/// tiled. GPUI's border methods only come in whole logical pixels, which a
/// fractional `scale` blurs across two device pixels.
fn hairline_edges(mut frame: Div, tiling: Tiling, scale: f32) -> Div {
    let hairline = px(1. / scale);
    let edge = |tiled: bool| (!tiled).then(|| hairline.into());
    let widths = &mut frame.style().border_widths;
    widths.top = edge(tiling.top);
    widths.right = edge(tiling.right);
    widths.bottom = edge(tiling.bottom);
    widths.left = edge(tiling.left);
    frame
}

/// The space between the window's surface and the visible frame.
fn insets(tiling: Tiling) -> Edges<Pixels> {
    let side = |tiled: bool| if tiled { px(0.) } else { SHADOW_INSET };
    Edges {
        top: side(tiling.top),
        right: side(tiling.right),
        bottom: side(tiling.bottom),
        left: side(tiling.left),
    }
}

/// The frame's shadows: where it floats free, a soft drop shadow and a
/// tight one under it, fainter while the window is in the background; and
/// always a thin rim of nearly opaque `chrome` just inside its edge.
///
/// GPUI fills a drop shadow under its element as well as around it, so the
/// translucent chrome shows it through and darkens; the drop shadows are
/// kept faint for that. Both stay inside [`SHADOW_INSET`]: GPUI doesn't paint
/// past the window's surface. The rim covers the blur region's stair-steps
/// at the rounded corners, where whole logical pixels can't follow the
/// curve.
fn shadows(chrome: Hsla, dark: bool, active: bool, tiled: bool) -> Vec<BoxShadow> {
    let rim = BoxShadow {
        color: Hsla {
            a: RIM_OPACITY,
            ..chrome
        },
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: RIM_WIDTH,
        inset: true,
    };
    if tiled {
        return vec![rim];
    }
    let strength = match (dark, active) {
        (true, true) => 0.26,
        (true, false) => 0.16,
        (false, true) => 0.12,
        (false, false) => 0.07,
    };
    let black = |alpha: f32| -> Hsla { hsla(0., 0., 0., alpha) };
    vec![
        BoxShadow {
            color: black(strength),
            offset: point(px(0.), px(3.)),
            blur_radius: SHADOW_BLUR,
            spread_radius: px(-3.),
            inset: false,
        },
        BoxShadow {
            color: black(strength * 0.3),
            offset: point(px(0.), px(0.5)),
            blur_radius: px(1.),
            spread_radius: px(0.),
            inset: false,
        },
        rim,
    ]
}

/// Bands along the frame's free edges that show a resize cursor. Corners
/// come last, so they win where two bands cross.
///
/// A press on one resizes (see [`frame`]) and starts no text selection: the
/// compositor keeps the release, so a selection would follow the pointer
/// afterwards. The bands paint over the content, so they claim the press
/// before the window's selection sees it; the frame itself is too far out.
fn resize_zones(size: Size<Pixels>, tiling: Tiling) -> Vec<AnyElement> {
    let insets = insets(tiling);
    let (left, top) = (insets.left, insets.top);
    let (right, bottom) = (size.width - insets.right, size.height - insets.bottom);
    let band = RESIZE_REACH + RESIZE_REACH;
    let across = right - left + band;
    let down = bottom - top + band;
    let zone = |edge: ResizeEdge, x: Pixels, y: Pixels, width: Pixels, height: Pixels| {
        no_text_selection(div())
            .absolute()
            .left(x - RESIZE_REACH)
            .top(y - RESIZE_REACH)
            .w(width)
            .h(height)
            .cursor(cursor(edge))
            .into_any_element()
    };
    let mut zones = Vec::new();
    if !tiling.top {
        zones.push(zone(ResizeEdge::Top, left, top, across, band));
    }
    if !tiling.bottom {
        zones.push(zone(ResizeEdge::Bottom, left, bottom, across, band));
    }
    if !tiling.left {
        zones.push(zone(ResizeEdge::Left, left, top, band, down));
    }
    if !tiling.right {
        zones.push(zone(ResizeEdge::Right, right, top, band, down));
    }
    for (edge, x, y, free) in [
        (ResizeEdge::TopLeft, left, top, !(tiling.top || tiling.left)),
        (
            ResizeEdge::TopRight,
            right,
            top,
            !(tiling.top || tiling.right),
        ),
        (
            ResizeEdge::BottomLeft,
            left,
            bottom,
            !(tiling.bottom || tiling.left),
        ),
        (
            ResizeEdge::BottomRight,
            right,
            bottom,
            !(tiling.bottom || tiling.right),
        ),
    ] {
        if free {
            zones.push(zone(edge, x, y, band, band));
        }
    }
    zones
}

const fn cursor(edge: ResizeEdge) -> CursorStyle {
    match edge {
        ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
        ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
        ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
        ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
    }
}

/// The edge a press at `position` resizes from, in a window of `size`:
/// within [`RESIZE_REACH`] of a free edge of the frame, corners first.
fn resize_edge(position: Point<Pixels>, size: Size<Pixels>, tiling: Tiling) -> Option<ResizeEdge> {
    /// The edge each pair of sides names: rows by the vertical side (none,
    /// top, bottom), columns by the horizontal one (none, left, right).
    const EDGES: [[Option<ResizeEdge>; 3]; 3] = [
        [None, Some(ResizeEdge::Left), Some(ResizeEdge::Right)],
        [
            Some(ResizeEdge::Top),
            Some(ResizeEdge::TopLeft),
            Some(ResizeEdge::TopRight),
        ],
        [
            Some(ResizeEdge::Bottom),
            Some(ResizeEdge::BottomLeft),
            Some(ResizeEdge::BottomRight),
        ],
    ];
    let insets = insets(tiling);
    let vertical = side(
        position.y,
        (insets.top, size.height - insets.bottom),
        (tiling.top, tiling.bottom),
    )?;
    let horizontal = side(
        position.x,
        (insets.left, size.width - insets.right),
        (tiling.left, tiling.right),
    )?;
    EDGES
        .get(vertical)
        .and_then(|row| row.get(horizontal))
        .copied()
        .flatten()
}

/// Where `at` falls along one axis of the frame, which runs `from` one edge
/// `to` the other: 1 near the first edge, 2 near the second, 0 between them.
/// `None` past either edge's reach. A tiled edge has no reach.
fn side(
    at: Pixels,
    (from, to): (Pixels, Pixels),
    (from_tiled, to_tiled): (bool, bool),
) -> Option<usize> {
    let near = |edge: Pixels, tiled: bool| {
        !tiled && at >= edge - RESIZE_REACH && at <= edge + RESIZE_REACH
    };
    if near(from, from_tiled) {
        Some(1)
    } else if near(to, to_tiled) {
        Some(2)
    } else if at >= from - RESIZE_REACH && at <= to + RESIZE_REACH {
        Some(0)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::base::Root;
    use gpui::{
        AppContext as _, Bounds, Context, Corners, Decorations, IntoElement, ParentElement as _,
        Point, Render, SharedString, Styled as _, TestAppContext, Tiling, VisualTestContext,
        Window, div, hsla, point, px, size,
    };
    use gpui_component::WindowExt;

    use super::{
        Look, RADIUS, ResizeEdge, SHADOW_INSET, corners, dim, layer_corners, resize_edge,
        see_through_when,
    };
    use crate::dialog::{Dialog, Size};

    #[test]
    fn a_light_dialog_dim_registers_and_keeps_the_panels_apart() {
        // About a fifth: the sidebar and title band visibly step back,
        // while a uniform layer keeps four fifths of the panels' step.
        let dim = dim(false, gpui::black());
        assert!(dim.a <= 0.25, "dims by {}", dim.a);
        assert!(dim.a >= 0.15, "dims by only {}", dim.a);
    }

    #[test]
    fn a_light_dialog_dim_is_never_weaker_than_darks() {
        // CIE L* of an sRGB grey from 0 to 1.
        fn lightness(value: f32) -> f32 {
            let linear = if value <= 0.040_45 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            };
            if linear > 0.008_856 {
                116. * linear.cbrt() - 16.
            } else {
                903.3 * linear
            }
        }
        // Each mode's page, under its dim.
        let laid = |page: f32, dim: gpui::Hsla| {
            let tint = gpui::Rgba::from(dim);
            page * (1. - dim.a) + tint.g * dim.a
        };
        let (light_page, dark_page) = (252. / 255., 27. / 255.);
        let light = lightness(light_page) - lightness(laid(light_page, dim(false, gpui::black())));
        let dark = lightness(dark_page) - lightness(laid(dark_page, dim(true, gpui::white())));
        assert!(
            light >= dark,
            "dark dims {dark:.1} L*, light only {light:.1}"
        );
        assert!(
            dim(true, gpui::white()).a < 0.55,
            "the page behind stays legible"
        );
    }

    /// A view with nothing in it, for a window to frame.
    struct Blank;

    impl Render for Blank {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            div().size_full()
        }
    }

    /// Draws the window, then returns where the dialog dim lies, if anywhere.
    fn dim_after_drawing(cx: &mut VisualTestContext) -> Option<Bounds<gpui::Pixels>> {
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
        cx.debug_bounds("dialog-dim")
    }

    /// Lets every dialog fade play out, then draws twice: once for what
    /// finished to go, once for the window as it is then.
    fn after_the_fades(cx: &mut VisualTestContext) -> Option<Bounds<gpui::Pixels>> {
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.update(|window, _| window.refresh());
        dim_after_drawing(cx);
        dim_after_drawing(cx)
    }

    /// A framed window over nothing, with the theme the dialogs read.
    fn framed(cx: &mut TestAppContext) -> &mut VisualTestContext {
        cx.update(crate::theme::init);
        let (_, cx) = cx.add_window_view(|window, cx| {
            super::round(window, cx);
            let view = cx.new(|_| Blank);
            Root::new(view, window, cx)
        });
        cx
    }

    /// A dialog with a title and nothing to press.
    struct Said(&'static str);

    impl Render for Said {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            div().child("Every key, one list.")
        }
    }

    impl Dialog for Said {
        fn title(&self, _: &Context<'_, Self>) -> Option<SharedString> {
            Some(self.0.into())
        }
    }

    /// Opens a dialog titled `title`, `size` wide.
    fn say(cx: &mut VisualTestContext, size: Size, title: &'static str) {
        cx.update(|window, cx| {
            let said = cx.new(|_| Said(title));
            crate::dialog::open_view(size, &said, window, cx);
        });
    }

    #[gpui::test]
    fn a_dialog_fades_in_where_it_rests_without_sliding(cx: &mut TestAppContext) {
        let cx = framed(cx);
        say(cx, Size::Small, "Shortcuts");
        // The first frame measures the dialog, still transparent; it rests
        // from the second on, every frame of its fade. Each frame renders
        // the dialog again, as the fade's animation frames do in the app.
        dim_after_drawing(cx);
        let mut tops = Vec::new();
        for _ in 0..12 {
            cx.executor().advance_clock(Duration::from_millis(20));
            cx.update(|window, _| window.refresh());
            dim_after_drawing(cx);
            tops.push(cx.debug_bounds("dialog-0").map(|surface| surface.top()));
        }
        assert!(tops[0].is_some());
        assert!(tops.iter().all(|top| *top == tops[0]), "{tops:?}");
        after_the_fades(cx);
        let rest = cx.debug_bounds("dialog-0").map(|surface| surface.top());
        assert_eq!(rest, tops[0], "it rests where it faded in");
    }

    #[gpui::test]
    fn an_open_dialog_dims_the_framed_window_until_it_closes(cx: &mut TestAppContext) {
        let cx = framed(cx);
        assert_eq!(dim_after_drawing(cx), None);

        cx.update(|window, cx| {
            window.open_alert_dialog(cx, |alert, _, _| alert.title("Delete “New Task”?"));
        });
        // The test window is decorated by the desktop, so the dim is the
        // whole surface.
        let surface = cx.update(|window, _| Bounds::new(Point::default(), window.viewport_size()));
        assert_eq!(dim_after_drawing(cx), Some(surface));
        assert_eq!(after_the_fades(cx), Some(surface));

        // The dim fades out with the dialog, then goes.
        cx.update(WindowExt::close_dialog);
        assert_eq!(dim_after_drawing(cx), Some(surface));
        assert_eq!(after_the_fades(cx), None);
    }

    #[gpui::test]
    fn two_stacked_dialogs_leave_the_shadow_with_the_newer_one(cx: &mut TestAppContext) {
        let cx = framed(cx);
        say(cx, Size::Medium, "Discard all uncommitted changes?");
        dim_after_drawing(cx);
        dim_after_drawing(cx);
        let under = cx.update(|window, _| crate::dialog::shown(window));
        say(cx, Size::Small, "Sign out?");
        let mut boxes = Vec::new();
        for _ in 0..6 {
            dim_after_drawing(cx);
            boxes.push(cx.update(|window, _| crate::dialog::shown(window)));
        }
        let newer = boxes.last().copied().flatten();
        assert!(newer.is_some());
        assert_ne!(newer, under, "the newer dialog owns the shadow");
        // Once the newer dialog measured itself, the box never goes back to
        // the one under it: two dialogs no longer redraw each other.
        let settled = boxes.iter().skip_while(|shown| **shown != newer);
        assert!(settled.clone().count() >= 3);
        assert!(settled.into_iter().all(|shown| *shown == newer));
    }

    #[gpui::test]
    fn a_closed_dialog_leaves_no_shadow_for_the_next_one(cx: &mut TestAppContext) {
        let cx = framed(cx);
        say(cx, Size::Small, "Discard all uncommitted changes?");
        dim_after_drawing(cx);
        dim_after_drawing(cx);
        assert!(
            cx.update(|window, _| crate::dialog::shown(window))
                .is_some()
        );

        cx.update(crate::dialog::dismiss);
        after_the_fades(cx);
        assert_eq!(cx.update(|window, _| crate::dialog::shown(window)), None);

        // A dialog opened past the shared openers gets no shadow at all,
        // least of all the closed one's.
        cx.update(|window, cx| {
            window.open_alert_dialog(cx, |alert, _, _| alert.title("Unpublish this copy?"));
        });
        dim_after_drawing(cx);
        assert_eq!(cx.update(|window, _| crate::dialog::shown(window)), None);
    }

    #[test]
    fn translucent_chrome_turns_opaque_where_nothing_blurs_behind_it() {
        let chrome = hsla(0.1, 0.05, 0.94, 0.7);
        assert!((see_through_when(chrome, true).a - 0.7).abs() < f32::EPSILON);
        let opaque = see_through_when(chrome, false);
        assert!((opaque.a - 1.).abs() < f32::EPSILON);
        assert!((opaque.l - chrome.l).abs() < f32::EPSILON);
    }

    const FREE: Tiling = Tiling {
        top: false,
        left: false,
        right: false,
        bottom: false,
    };

    #[test]
    fn a_press_on_the_frame_edge_resizes_from_that_edge() {
        let window = size(px(800.), px(600.));
        let inset = SHADOW_INSET;
        assert_eq!(
            resize_edge(point(px(400.), inset), window, FREE),
            Some(ResizeEdge::Top)
        );
        assert_eq!(
            resize_edge(point(px(801.) - inset, px(300.)), window, FREE),
            Some(ResizeEdge::Right)
        );
        assert_eq!(
            resize_edge(point(inset - px(2.), px(602.) - inset), window, FREE),
            Some(ResizeEdge::BottomLeft)
        );
    }

    #[test]
    fn a_press_inside_the_frame_or_far_out_in_the_shadow_does_not_resize() {
        let window = size(px(800.), px(600.));
        assert_eq!(resize_edge(point(px(400.), px(300.)), window, FREE), None);
        assert_eq!(resize_edge(point(px(4.), px(300.)), window, FREE), None);
    }

    #[test]
    fn a_tiled_edge_does_not_resize() {
        let tiled = Tiling { left: true, ..FREE };
        let window = size(px(800.), px(600.));
        assert_eq!(resize_edge(point(px(0.), px(300.)), window, tiled), None);
        assert_eq!(resize_edge(point(px(1.), px(300.)), window, tiled), None);
    }

    #[test]
    fn a_dialog_dims_the_frame_with_corners_that_follow_its_border() {
        let free = Decorations::Client { tiling: FREE };
        let inside = RADIUS - px(0.5);
        assert_eq!(
            layer_corners(Look::Rounded, free, 2.),
            Corners {
                top_left: inside,
                top_right: inside,
                bottom_right: inside,
                bottom_left: inside,
            }
        );
    }

    #[test]
    fn a_window_tiled_into_a_quarter_has_no_round_corner() {
        // KWin's top-left quarter: only the edges on the screen are tiled.
        let quarter = Tiling {
            top: true,
            left: true,
            ..FREE
        };
        assert_eq!(corners(quarter), Corners::all(px(0.)));
        assert_eq!(corners(FREE), Corners::all(RADIUS));
    }

    #[test]
    fn a_dialog_dims_square_corners_where_the_frame_has_them() {
        let tiled = Decorations::Client {
            tiling: Tiling { left: true, ..FREE },
        };
        assert_eq!(
            layer_corners(Look::Rounded, tiled, 1.),
            Corners::all(px(0.))
        );
        assert_eq!(
            layer_corners(Look::Rounded, Decorations::Server, 1.),
            Corners::all(px(0.))
        );
        assert_eq!(
            layer_corners(Look::Bare, Decorations::Server, 1.),
            Corners::all(RADIUS)
        );
    }
}
