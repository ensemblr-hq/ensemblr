//! Windows that float over the desktop rather than sit among the user's
//! windows: the Quick panel, and Computer use's consent prompt and overlay.
//!
//! On a Wayland compositor with wlr-layer-shell (KDE Plasma, Hyprland, Sway,
//! COSMIC and the other wlroots compositors) the window is a layer surface,
//! anchored where asked and above everything. GNOME has no layer shell and
//! X11 has no such thing, so there it is a borderless normal window placed
//! as close to the same spot as the desktop allows (ADR 0020).

use gpui::layer_shell::{
    Anchor, KeyboardInteractivity, Layer, LayerShellNotSupportedError, LayerShellOptions,
};
use gpui::{
    AnyWindowHandle, App, Bounds, Entity, Pixels, Render, Size, Window, WindowBackgroundAppearance,
    WindowBounds, WindowDecorations, WindowKind, WindowOptions, point, px,
};

use crate::app::APP_ID;

/// The name GPUI gives the Wayland backend.
const WAYLAND: &str = "Wayland";

/// Where and how an overlay floats.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Overlay {
    /// What compositors match rules on, such as Hyprland's `layerrule`.
    pub(crate) namespace: &'static str,
    /// Which layer-shell layer it sits on.
    pub(crate) layer: Layer,
    /// The screen edges it sticks to. An edge left out centres it on that
    /// axis.
    pub(crate) anchor: Anchor,
    /// How far it stays from the top of the screen.
    pub(crate) top: Pixels,
    /// Its size.
    pub(crate) size: Size<Pixels>,
    /// Whether it takes the keyboard.
    pub(crate) keyboard: KeyboardInteractivity,
    /// What shows through its transparent parts.
    pub(crate) background: WindowBackgroundAppearance,
}

/// What an overlay turned out to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Surface {
    /// A wlr-layer-shell surface.
    LayerShell,
    /// A normal window, where there is no layer shell.
    Window,
}

/// Opens `overlay` with the view `build` makes. `build` runs once, but may
/// be asked for twice when the layer surface can't be made.
///
/// # Errors
///
/// When the platform can't open even a normal window.
pub(crate) fn open<V: Render + 'static>(
    overlay: &Overlay,
    cx: &mut App,
    build: impl Fn(&mut Window, &mut App) -> Entity<V>,
) -> gpui::Result<(AnyWindowHandle, Entity<V>, Surface)> {
    if cx.compositor_name() == WAYLAND {
        match gpui::open_window(layer_shell_options(overlay), cx, &build) {
            Ok((window, view)) => return Ok((window, view, Surface::LayerShell)),
            Err(error) if error.is::<LayerShellNotSupportedError>() => {
                tracing::debug!("no layer shell here; the overlay is a normal window");
            }
            Err(error) => return Err(error),
        }
    }
    let options = window_options(overlay, cx);
    gpui::open_window(options, cx, &build).map(|(window, view)| (window, view, Surface::Window))
}

fn layer_shell_options(overlay: &Overlay) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(0.), px(0.)),
            size: overlay.size,
        })),
        titlebar: None,
        kind: WindowKind::LayerShell(LayerShellOptions {
            namespace: overlay.namespace.to_owned(),
            layer: overlay.layer,
            anchor: overlay.anchor,
            margin: Some((overlay.top, px(0.), px(0.), px(0.))),
            keyboard_interactivity: overlay.keyboard,
            ..LayerShellOptions::default()
        }),
        window_background: overlay.background,
        app_id: Some(APP_ID.to_owned()),
        ..WindowOptions::default()
    }
}

/// A borderless window centred across the primary display, `top` down from
/// its top edge. Wayland compositors without layer shell place it where they
/// like.
fn window_options(overlay: &Overlay, cx: &App) -> WindowOptions {
    let display = cx.primary_display().map(|display| display.bounds());
    let origin = display.map_or_else(
        || point(px(0.), overlay.top),
        |display| {
            point(
                display.origin.x + (display.size.width - overlay.size.width) / 2.,
                display.origin.y + overlay.top,
            )
        },
    );
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin,
            size: overlay.size,
        })),
        titlebar: None,
        kind: WindowKind::Normal,
        is_resizable: false,
        is_minimizable: false,
        window_decorations: Some(WindowDecorations::Client),
        window_background: overlay.background,
        app_id: Some(APP_ID.to_owned()),
        ..WindowOptions::default()
    }
}

/// How far below the top of the primary display an overlay starts when it
/// should sit at `fraction` of the display's height, or `fallback` when the
/// display isn't known yet.
pub(crate) fn below_top(cx: &App, fraction: f32, fallback: Pixels) -> Pixels {
    cx.primary_display()
        .map_or(fallback, |display| display.bounds().size.height * fraction)
}
