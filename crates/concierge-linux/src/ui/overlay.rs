//! Windows that float over the desktop rather than sit among the user's
//! windows: the Quick panel, and Computer use's consent prompt and overlay.
//!
//! On a Wayland compositor with wlr-layer-shell (KDE Plasma, Hyprland, Sway,
//! COSMIC and the other wlroots compositors) the window is a layer surface,
//! anchored where asked and above everything. GNOME has no layer shell and
//! X11 has no such thing, so there it is a borderless window placed as close
//! to the same spot as the desktop allows (ADR 0020). What that window may
//! do is the overlay's [`Fallback`]: the Quick panel takes the keyboard, while
//! Computer use's windows must not take it from the app Claude drives, and
//! ask to stay above it (ADR 0022).

use gpui::layer_shell::{
    Anchor, KeyboardInteractivity, Layer, LayerShellNotSupportedError, LayerShellOptions,
};
use gpui::{
    AnyWindowHandle, App, Bounds, Entity, Pixels, Render, Size, Window, WindowBackgroundAppearance,
    WindowBounds, WindowDecorations, WindowKind, WindowOptions, point, px,
};

use crate::app::APP_ID;
use crate::ui::window_frame;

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
    /// What it is where there is no layer shell.
    pub(crate) fallback: Fallback,
}

/// The window an overlay becomes where there is no layer shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fallback {
    /// A normal window that takes focus, for something the user types in.
    Window,
    /// A window that doesn't take focus and asks to stay above the others.
    /// On X11 it is override-redirect, so it stays on top and the window
    /// manager leaves it alone. A Wayland compositor without layer shell,
    /// such as GNOME's, has no way to ask for that: there it is an unfocused
    /// window other windows can cover.
    AboveUnfocused,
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
    // Every overlay is a card that paints its own rounded background.
    let build = |window: &mut Window, cx: &mut App| {
        window_frame::bare(window, cx);
        build(window, cx)
    };
    if cx.compositor_name() == WAYLAND {
        match gpui::open_window(layer_shell_options(overlay), cx, build) {
            Ok((window, view)) => return Ok((window, view, Surface::LayerShell)),
            Err(error) if error.is::<LayerShellNotSupportedError>() => {
                tracing::debug!("no layer shell here; the overlay is a normal window");
            }
            Err(error) => return Err(error),
        }
    }
    let display = cx.primary_display().map(|display| display.bounds());
    let options = window_options(overlay, display);
    gpui::open_window(options, cx, build).map(|(window, view)| (window, view, Surface::Window))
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

/// A borderless window centred across `display`, the primary one, `top`
/// down from its top edge, as `overlay.fallback` says. Wayland compositors
/// without layer shell place it where they like.
fn window_options(overlay: &Overlay, display: Option<Bounds<Pixels>>) -> WindowOptions {
    let (kind, focus) = match overlay.fallback {
        Fallback::Window => (WindowKind::Normal, true),
        Fallback::AboveUnfocused => (WindowKind::PopUp, false),
    };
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
        kind,
        focus,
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

#[cfg(test)]
mod tests {
    use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer};
    use gpui::{Bounds, WindowBackgroundAppearance, WindowBounds, WindowKind, point, px, size};

    use super::{Fallback, Overlay, window_options};

    fn overlay(fallback: Fallback) -> Overlay {
        Overlay {
            namespace: "test",
            layer: Layer::Overlay,
            anchor: Anchor::TOP,
            top: px(12.),
            size: size(px(600.), px(50.)),
            keyboard: KeyboardInteractivity::None,
            background: WindowBackgroundAppearance::Transparent,
            fallback,
        }
    }

    #[test]
    fn computer_uses_fallback_window_takes_no_focus_and_asks_to_stay_on_top() {
        let display = Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(1920.), px(1080.)),
        };

        let options = window_options(&overlay(Fallback::AboveUnfocused), Some(display));

        assert_eq!(options.kind, WindowKind::PopUp);
        assert!(!options.focus);
        assert_eq!(
            options.window_bounds,
            Some(WindowBounds::Windowed(Bounds {
                origin: point(px(660.), px(12.)),
                size: size(px(600.), px(50.)),
            }))
        );
    }

    #[test]
    fn the_quick_panels_fallback_window_takes_the_keyboard() {
        let options = window_options(&overlay(Fallback::Window), None);

        assert_eq!(options.kind, WindowKind::Normal);
        assert!(options.focus);
    }
}
