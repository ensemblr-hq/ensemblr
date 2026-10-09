//! What captures the screen and injects input.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use crate::keys;
use crate::tool::Button;

/// A future a trait object can return.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Why a backend couldn't do what it was asked. The message is for the
/// user, and for Claude.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BackendError {
    /// This desktop can't provide Computer use, or the backend isn't there.
    #[error("{0}")]
    Unavailable(String),
    /// The point is outside the screen.
    #[error("({x}, {y}) is outside the {width}×{height} screenshot.")]
    OutOfBounds {
        /// The point asked for.
        x: u32,
        /// The point asked for.
        y: u32,
        /// The screenshot's width in pixels.
        width: u32,
        /// The screenshot's height in pixels.
        height: u32,
    },
    /// The text holds a character no key can type.
    #[error("{0}")]
    Untypable(String),
    /// Something else went wrong.
    #[error("{0}")]
    Failed(String),
}

/// One screenshot, as PNG.
#[derive(Clone, PartialEq, Eq)]
pub struct Screenshot {
    /// The PNG file's bytes.
    pub png: Vec<u8>,
    /// Its width in pixels. Every coordinate a tool takes is in this space.
    pub width: u32,
    /// Its height in pixels.
    pub height: u32,
}

impl fmt::Debug for Screenshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Screenshot")
            .field("bytes", &self.png.len())
            .field("width", &self.width)
            .field("height", &self.height)
            .finish()
    }
}

/// Starts Computer use sessions. The daemon holds one and starts a session
/// only once the user has consented and a UI shows the overlay.
pub trait Backend: Send + Sync + fmt::Debug {
    /// Whether this desktop can run a session, or why not, for the user.
    /// `CheckGrants` asks it every time, so a backend that has to probe
    /// keeps its answer for a while. It never shows the user anything.
    fn availability(&self) -> BoxFuture<'_, Result<(), String>>;

    /// Starts a session: on Linux the portal session, whose own consent
    /// dialog the compositor shows.
    fn start_session(&self) -> BoxFuture<'_, Result<Box<dyn BackendSession>, BackendError>>;
}

/// One session: the screen it captures and the input it injects.
///
/// Every coordinate is in the pixels of the session's screenshots; the
/// session scales it to the screen.
pub trait BackendSession: Send + fmt::Debug {
    /// Captures the screen.
    fn capture(&mut self) -> BoxFuture<'_, Result<Screenshot, BackendError>>;

    /// Moves the pointer to `(x, y)`.
    fn pointer_move(&mut self, x: u32, y: u32) -> BoxFuture<'_, Result<(), BackendError>>;

    /// Presses or releases a mouse button where the pointer is.
    fn button(&mut self, button: Button, pressed: bool) -> BoxFuture<'_, Result<(), BackendError>>;

    /// Presses or releases the key for an X keysym.
    fn key(&mut self, keysym: u32, pressed: bool) -> BoxFuture<'_, Result<(), BackendError>>;

    /// Types `text`. The default presses and releases each character's
    /// keysym; a backend that can send text whole overrides it.
    fn type_text<'a>(&'a mut self, text: &'a str) -> BoxFuture<'a, Result<(), BackendError>> {
        Box::pin(async move {
            for character in text.chars() {
                let keysym = keys::for_char(character).ok_or_else(|| {
                    BackendError::Untypable(format!(
                        "There's no key for the character U+{:04X}.",
                        u32::from(character)
                    ))
                })?;
                self.key(keysym, true).await?;
                self.key(keysym, false).await?;
            }
            Ok(())
        })
    }

    /// Ends the session: on Linux it closes the portal session.
    fn close(self: Box<Self>) -> BoxFuture<'static, ()>;
}
