//! Windows that float over the desktop rather than sit among the user's
//! windows: the Quick panel, the Share picker, and Computer use's consent
//! prompt and overlay.
//!
//! On macOS each is a GPUI pop-up window: a non-activating panel at the
//! pop-up level that joins every Space and floats over full-screen apps,
//! near the top of the screen the pointer is on (ADR 0063). It takes the
//! keyboard without taking the app in front away from the user.
//!
//! On a Wayland compositor with wlr-layer-shell (KDE Plasma, Hyprland, Sway,
//! COSMIC and the other wlroots compositors) the window is a layer surface,
//! anchored where asked and above everything. GNOME has no layer shell and
//! X11 has no such thing, so there it is a borderless window placed as close
//! to the same spot as the desktop allows (ADR 0020). What that window may
//! do is the overlay's [`Fallback`]: the Quick panel takes the keyboard, while
//! Computer use's windows must not take it from the app Claude drives, and
//! ask to stay above it (ADR 0022).

#[cfg(target_os = "linux")]
use gpui::layer_shell::{
    Anchor, KeyboardInteractivity, Layer, LayerShellNotSupportedError, LayerShellOptions,
};
use std::rc::Rc;

use gpui::{
    AnyWindowHandle, App, Bounds, Entity, Pixels, PlatformDisplay, Render, Size, Window,
    WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowKind, WindowOptions, point,
    px,
};

use crate::app::APP_ID;
use crate::ui::window_frame;

/// The name GPUI gives the Wayland backend.
#[cfg(target_os = "linux")]
const WAYLAND: &str = "Wayland";

/// Where and how an overlay floats. Every overlay sits on the layer shell's
/// overlay layer, centred along the top of the screen.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Overlay {
    /// What compositors match rules on, such as Hyprland's `layerrule`.
    pub(crate) namespace: &'static str,
    /// How far it stays from the top of the screen.
    pub(crate) top: Pixels,
    /// Its size.
    pub(crate) size: Size<Pixels>,
    /// Whether it takes the keyboard, as a layer surface.
    pub(crate) keyboard: Keyboard,
    /// What shows through its transparent parts.
    pub(crate) background: WindowBackgroundAppearance,
    /// What it is where there is no layer shell.
    pub(crate) fallback: Fallback,
}

/// Whether a layer surface takes the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Keyboard {
    /// Takes it while it is open, from every other window.
    Exclusive,
    /// Takes it when clicked, like a window.
    OnDemand,
    /// Never takes it.
    None,
}

#[cfg(target_os = "linux")]
impl Keyboard {
    const fn interactivity(self) -> KeyboardInteractivity {
        match self {
            Self::Exclusive => KeyboardInteractivity::Exclusive,
            Self::OnDemand => KeyboardInteractivity::OnDemand,
            Self::None => KeyboardInteractivity::None,
        }
    }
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
#[cfg_attr(
    not(target_os = "linux"),
    expect(dead_code, reason = "only Wayland has layer surfaces")
)]
pub(crate) enum Surface {
    /// A wlr-layer-shell surface.
    LayerShell,
    /// A normal window, where there is no layer shell.
    Window,
}

/// Opens `overlay` with the view `build` makes. `build` runs once, but may
/// be asked for twice when the layer surface can't be made, on Linux.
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
        // AppKit blurs the whole window behind the card; clipping the window
        // to the card's corners keeps the blur inside them.
        #[cfg(target_os = "macos")]
        macos::round_corners(window, window_frame::RADIUS);
        build(window, cx)
    };
    #[cfg(target_os = "linux")]
    if cx.compositor_name() == WAYLAND {
        match gpui::open_window(layer_shell_options(overlay), cx, build) {
            Ok((window, view)) => return Ok((window, view, Surface::LayerShell)),
            Err(error) if error.is::<LayerShellNotSupportedError>() => {
                tracing::debug!("no layer shell here; the overlay is a normal window");
            }
            Err(error) => return Err(error),
        }
    }
    let display = display(cx);
    let options = WindowOptions {
        // GPUI places a window on macOS relative to the display it names.
        #[cfg(target_os = "macos")]
        display_id: display.as_ref().map(|display| display.id()),
        // On macOS GPUI blurs behind the window, as the compositor does
        // behind the card on Linux.
        #[cfg(target_os = "macos")]
        window_background: WindowBackgroundAppearance::Blurred,
        ..window_options(overlay, display.map(|display| display.bounds()))
    };
    gpui::open_window(options, cx, build).map(|(window, view)| (window, view, Surface::Window))
}

/// Gives an open overlay a new `size`, keeping its top edge where it is, so
/// a panel that grows grows downwards. A layer surface anchored to the top
/// does that by itself; AppKit keeps a window's bottom edge instead, so on
/// macOS the window's frame is set from its top.
pub(crate) fn resize(window: &mut Window, size: Size<Pixels>) {
    #[cfg(target_os = "macos")]
    if macos::resize_from_top(window, size) {
        return;
    }
    window.resize(size);
}

/// The display an overlay opens on: the one the pointer is on, on macOS,
/// and the primary display elsewhere.
fn display(cx: &App) -> Option<Rc<dyn PlatformDisplay>> {
    #[cfg(target_os = "macos")]
    if let Some(id) = macos::screen_under_pointer() {
        let under = cx
            .displays()
            .into_iter()
            .find(|display| u64::from(display.id()) == id);
        if under.is_some() {
            return under;
        }
    }
    cx.primary_display()
}

#[cfg(target_os = "linux")]
fn layer_shell_options(overlay: &Overlay) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(0.), px(0.)),
            size: overlay.size,
        })),
        titlebar: None,
        kind: WindowKind::LayerShell(LayerShellOptions {
            namespace: overlay.namespace.to_owned(),
            layer: Layer::Overlay,
            anchor: Anchor::TOP,
            margin: Some((overlay.top, px(0.), px(0.), px(0.))),
            keyboard_interactivity: overlay.keyboard.interactivity(),
            ..LayerShellOptions::default()
        }),
        window_background: overlay.background,
        app_id: Some(APP_ID.to_owned()),
        ..WindowOptions::default()
    }
}

/// A borderless window centred across `display`, `top` down from its top
/// edge, as `overlay.fallback` says. Wayland compositors without layer shell
/// place it where they like. On macOS every overlay is a pop-up panel, which
/// takes the keyboard when the overlay is for typing in.
fn window_options(overlay: &Overlay, display: Option<Bounds<Pixels>>) -> WindowOptions {
    let (kind, focus) = match overlay.fallback {
        Fallback::Window if cfg!(target_os = "macos") => (WindowKind::PopUp, true),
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

/// How far below the top of the display an overlay opens on it starts when
/// it should sit at `fraction` of the display's height, or `fallback` when
/// the display isn't known yet.
pub(crate) fn below_top(cx: &App, fraction: f32, fallback: Pixels) -> Pixels {
    display(cx).map_or(fallback, |display| display.bounds().size.height * fraction)
}

/// What GPUI has no API for on macOS: where the pointer is, and setting a
/// window's frame from its top.
#[cfg(target_os = "macos")]
mod macos {
    use std::ptr::NonNull;

    use gpui::{Pixels, Size, Window};
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSEvent, NSScreen, NSView, NSWindow};
    use objc2_foundation::{NSNumber, NSPoint, NSRect, NSSize, ns_string};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    /// The display id (`CGDirectDisplayID`, which GPUI names its displays
    /// by) of the screen the pointer is on. Screen frames and the pointer
    /// are both in AppKit's coordinates, so they compare as they are.
    pub(super) fn screen_under_pointer() -> Option<u64> {
        let mtm = MainThreadMarker::new()?;
        let pointer = NSEvent::mouseLocation();
        let screen = NSScreen::screens(mtm)
            .iter()
            .find(|screen| contains(screen.frame(), pointer))?;
        let number = screen
            .deviceDescription()
            .objectForKey(ns_string!("NSScreenNumber"))?
            .downcast::<NSNumber>()
            .ok()?;
        Some(u64::from(number.unsignedIntValue()))
    }

    /// `rect` holds `point` as AppKit counts it, upwards from the bottom:
    /// its left and top edges in, its right and bottom edges out, so the
    /// pointer at the very top of a screen is on that screen.
    fn contains(rect: NSRect, point: NSPoint) -> bool {
        let (left, bottom) = (rect.origin.x, rect.origin.y);
        (left..left + rect.size.width).contains(&point.x)
            && point.y > bottom
            && point.y <= bottom + rect.size.height
    }

    /// Sets `window`'s frame to `size`, its top left corner where it is.
    /// False when the window isn't an AppKit one, as in tests.
    pub(super) fn resize_from_top(window: &Window, size: Size<Pixels>) -> bool {
        let Some(native) = native_window(window) else {
            return false;
        };
        let content = native.contentRectForFrameRect(native.frame());
        let top = content.origin.y + content.size.height;
        let height = f64::from(size.height.as_f32());
        let resized = NSRect::new(
            NSPoint::new(content.origin.x, top - height),
            NSSize::new(f64::from(size.width.as_f32()), height),
        );
        native.setFrame_display(native.frameRectForContentRect(resized), true);
        true
    }

    /// Clips `window`, and the blur AppKit draws behind it, to corners
    /// `radius` round, the card's own.
    pub(super) fn round_corners(window: &Window, radius: Pixels) {
        let Some(content) = native_window(window).and_then(|native| native.contentView()) else {
            return;
        };
        content.setWantsLayer(true);
        if let Some(layer) = content.layer() {
            layer.setCornerRadius(f64::from(radius.as_f32()));
            layer.setMasksToBounds(true);
        }
    }

    /// The `NSWindow` behind `window`. `None` when it isn't an AppKit one,
    /// as in tests.
    fn native_window(window: &Window) -> Option<Retained<NSWindow>> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            return None;
        };
        view(handle.ns_view).window()
    }

    /// The `NSView` GPUI draws `window` into.
    #[expect(
        unsafe_code,
        reason = "raw-window-handle hands the NSView over as a raw pointer"
    )]
    fn view<'a>(pointer: NonNull<std::ffi::c_void>) -> &'a NSView {
        // SAFETY: an AppKit window handle's `ns_view` points to the live
        // NSView of the window it came from, which outlives this call.
        unsafe { pointer.cast::<NSView>().as_ref() }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, WindowBackgroundAppearance, WindowBounds, WindowKind, point, px, size};

    use super::{Fallback, Keyboard, Overlay, window_options};

    fn overlay(fallback: Fallback) -> Overlay {
        Overlay {
            namespace: "test",
            top: px(12.),
            size: size(px(600.), px(50.)),
            keyboard: Keyboard::None,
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

        // A pop-up panel on macOS takes the keyboard without activating the
        // app; elsewhere it is a normal window.
        let kind = if cfg!(target_os = "macos") {
            WindowKind::PopUp
        } else {
            WindowKind::Normal
        };
        assert_eq!(options.kind, kind);
        assert!(options.focus);
    }
}
