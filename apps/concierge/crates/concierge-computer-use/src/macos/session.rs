//! One Computer use session on macOS: the main display, captured through
//! `ScreenCaptureKit`, and input as `CGEvent`s in that display's points.
//!
//! The session keeps what macOS doesn't keep for posted events: where the
//! pointer was put, which button is down, which modifiers are held and how
//! many clicks a press makes.

use std::time::{Duration, Instant};

use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGDirectDisplayID, CGEventFlags, CGMainDisplayID};
use tokio::time::sleep_until;

use super::capture;
use super::input::{self, Clicks};
use super::permission;
use crate::backend::{BackendError, BackendSession, BoxFuture, Screenshot};
use crate::frame::{self, Mapping};
use crate::tool::Button;

/// How long a screenshot waits after the last input, so what the input
/// changed is on screen. The same as on Linux.
const SETTLE: Duration = Duration::from_millis(200);

/// How the latest screenshot's pixels map to the display.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Placement {
    /// From screenshot pixels to the display's points.
    mapping: Mapping,
    /// The display's top left corner, in global display points.
    origin: (f64, f64),
}

impl Placement {
    /// The global display point at the centre of screenshot pixel
    /// `(x, y)`.
    fn point(self, x: u32, y: u32) -> CGPoint {
        let (x, y) = self.mapping.to_stream(x, y);
        CGPoint::new(self.origin.0 + x, self.origin.1 + y)
    }
}

/// A running session.
#[derive(Debug)]
pub(crate) struct MacSession {
    /// The display it captures and points on.
    display: CGDirectDisplayID,
    /// How the latest screenshot maps to the display.
    placement: Option<Placement>,
    /// Where the session last put the pointer.
    pointer: Option<CGPoint>,
    /// The button held down, which turns a move into a drag.
    held: Option<Button>,
    /// The modifiers held down, which every event carries.
    modifiers: CGEventFlags,
    clicks: Clicks,
    /// When input last went in, which the next screenshot waits on.
    last_input: Option<tokio::time::Instant>,
}

/// Starts a session on the main display, once the daemon holds both
/// permissions. macOS shows no dialog of its own here.
///
/// `CoreGraphics` connects to the window server on its first display call, which
/// `ScreenCaptureKit` counts on in a process without AppKit.
pub(crate) fn start() -> Result<MacSession, BackendError> {
    permission::require().map_err(BackendError::Unavailable)?;
    let display = CGMainDisplayID();
    Ok(MacSession {
        display,
        placement: None,
        pointer: None,
        held: None,
        modifiers: CGEventFlags::empty(),
        clicks: Clicks::default(),
        last_input: None,
    })
}

impl MacSession {
    /// Notes that input just went in.
    fn touched(&mut self) {
        self.last_input = Some(tokio::time::Instant::now());
    }
}

/// `edge`, a length such as a display's width in points, rounded to whole
/// units as [`Mapping`] takes it. Returns one for a length that is no
/// positive `u32`.
pub(super) fn whole(edge: f64) -> u32 {
    let edge = edge.round();
    if edge.is_finite() && edge >= 1.0 && edge <= f64::from(u32::MAX) {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "checked to be a whole number inside u32"
        )]
        let edge = edge as u32;
        edge
    } else {
        1
    }
}

impl BackendSession for MacSession {
    /// Takes a screenshot of the display, after the settle time since the
    /// last input. Returns it.
    fn capture(&mut self) -> BoxFuture<'_, Result<Screenshot, BackendError>> {
        Box::pin(async move {
            if let Some(last_input) = self.last_input {
                sleep_until(last_input + SETTLE).await;
            }
            let shot = capture::take(self.display).await?;
            let bounds = shot.bounds;
            let raw = shot.frame;
            let screenshot = tokio::task::spawn_blocking(move || frame::screenshot(&raw))
                .await
                .map_err(|error| {
                    BackendError::Failed(format!("Couldn't make the screenshot: {error}"))
                })??;
            self.placement = Some(Placement {
                mapping: Mapping::new(
                    (screenshot.width, screenshot.height),
                    (whole(bounds.size.width), whole(bounds.size.height)),
                ),
                origin: (bounds.origin.x, bounds.origin.y),
            });
            Ok(screenshot)
        })
    }

    fn pointer_move(&mut self, x: u32, y: u32) -> BoxFuture<'_, Result<(), BackendError>> {
        Box::pin(async move {
            let placement = self.placement.ok_or_else(|| {
                BackendError::Failed(
                    "Take a screenshot first, so the point has a screen to be on.".to_owned(),
                )
            })?;
            let point = placement.point(x, y);
            input::move_to(point, self.held, self.modifiers)?;
            self.pointer = Some(point);
            self.touched();
            Ok(())
        })
    }

    fn button(&mut self, button: Button, pressed: bool) -> BoxFuture<'_, Result<(), BackendError>> {
        Box::pin(async move {
            let point = self.pointer.unwrap_or_else(input::pointer);
            let clicks = if pressed {
                self.clicks.press(button, point, Instant::now())
            } else {
                self.clicks.release(button)
            };
            input::click(button, pressed, point, clicks, self.modifiers)?;
            self.held = if pressed {
                Some(button)
            } else {
                self.held.filter(|held| *held != button)
            };
            self.touched();
            Ok(())
        })
    }

    fn key(&mut self, keysym: u32, pressed: bool) -> BoxFuture<'_, Result<(), BackendError>> {
        Box::pin(async move {
            let key = input::key_for(keysym).ok_or_else(|| {
                BackendError::Untypable(format!(
                    "A Mac keyboard has no key for the keysym 0x{keysym:x}."
                ))
            })?;
            self.modifiers = input::key(key, pressed, self.modifiers)?;
            self.touched();
            Ok(())
        })
    }

    /// Nothing to close: the driver has released what the session held,
    /// and the permissions stay with the daemon.
    fn close(self: Box<Self>) -> BoxFuture<'static, ()> {
        Box::pin(async {})
    }
}

#[cfg(test)]
mod tests {
    use objc2_core_foundation::CGPoint;

    use super::{Placement, whole};
    use crate::frame::Mapping;

    #[test]
    fn a_screenshot_pixel_lands_on_its_display_in_global_points() {
        // A 1512×982-point display to the right of a main one 1920 wide,
        // pictured at 1568×1018.
        let placement = Placement {
            mapping: Mapping::new((1568, 1018), (1512, 982)),
            origin: (1920.0, 0.0),
        };
        let corner = placement.point(0, 0);
        assert!((corner.x - 1920.48).abs() < 0.01, "{corner:?}");
        assert!((corner.y - 0.48).abs() < 0.01, "{corner:?}");
        let last = placement.point(1567, 1017);
        assert!(last.x < 1920.0 + 1512.0 && last.y < 982.0, "{last:?}");
        assert_ne!(last, CGPoint::new(0.0, 0.0));
    }

    #[test]
    fn a_display_measures_in_whole_points() {
        assert_eq!(whole(1512.0), 1512);
        assert_eq!(whole(981.6), 982);
        assert_eq!(whole(f64::NAN), 1);
        assert_eq!(whole(-5.0), 1);
    }
}
