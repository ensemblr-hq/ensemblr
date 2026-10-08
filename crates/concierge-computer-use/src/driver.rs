//! Runs tool calls against a backend session.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use crate::backend::{BackendError, BackendSession, BoxFuture};
use crate::keys;
use crate::mcp::ToolHandler;
use crate::tool::{Button, ToolCall, ToolFailure, ToolOutput};

/// One session's tool calls, in order. It remembers the size of the latest
/// screenshot so a point outside it is refused before it reaches the
/// backend, and once stopped it refuses every call with the reason.
#[derive(Debug)]
pub struct Driver {
    session: Option<Box<dyn BackendSession>>,
    /// The latest screenshot's width and height.
    size: Option<(u32, u32)>,
    /// Why the session stopped, once it has.
    stopped: Option<String>,
}

impl Driver {
    /// A driver for `session`.
    #[must_use]
    pub fn new(session: Box<dyn BackendSession>) -> Self {
        Self {
            session: Some(session),
            size: None,
            stopped: None,
        }
    }

    /// Whether the session has stopped.
    #[must_use]
    pub const fn is_stopped(&self) -> bool {
        self.stopped.is_some()
    }

    /// Closes the session. Every call from now on fails with `reason`.
    pub async fn stop(&mut self, reason: impl Into<String>) {
        self.stopped.get_or_insert_with(|| reason.into());
        if let Some(session) = self.session.take() {
            session.close().await;
        }
    }

    /// Runs `call`.
    ///
    /// # Errors
    ///
    /// A [`ToolFailure`] when the session has stopped, the point is outside
    /// the latest screenshot, or the backend fails.
    pub async fn run(&mut self, call: &ToolCall) -> Result<ToolOutput, ToolFailure> {
        if let Some(reason) = &self.stopped {
            return Err(ToolFailure::new(reason.clone()));
        }
        let size = self.size;
        let Some(session) = self.session.as_mut() else {
            return Err(ToolFailure::new("The Computer use session has ended."));
        };
        let session = session.as_mut();
        let done = match call {
            ToolCall::Screenshot => {
                let screenshot = session.capture().await.map_err(ToolFailure::from)?;
                self.size = Some((screenshot.width, screenshot.height));
                return Ok(ToolOutput::Image {
                    data: STANDARD.encode(&screenshot.png),
                    width: screenshot.width,
                    height: screenshot.height,
                });
            }
            ToolCall::PointerMove { x, y } => {
                within(size, *x, *y).map_err(ToolFailure::from)?;
                session
                    .pointer_move(*x, *y)
                    .await
                    .map_err(ToolFailure::from)?;
                format!("Moved the pointer to ({x}, {y}).")
            }
            ToolCall::Click {
                x,
                y,
                button,
                double,
            } => {
                within(size, *x, *y).map_err(ToolFailure::from)?;
                click(session, *x, *y, *button, *double)
                    .await
                    .map_err(ToolFailure::from)?
            }
            ToolCall::TypeText { text } => {
                session.type_text(text).await.map_err(ToolFailure::from)?;
                format!("Typed {} characters.", text.chars().count())
            }
            ToolCall::Key { chord } => {
                let parsed = keys::parse_chord(chord)
                    .map_err(|error| ToolFailure::new(error.to_string()))?;
                press(session, &parsed.keysyms)
                    .await
                    .map_err(ToolFailure::from)?;
                format!("Pressed {chord}.")
            }
        };
        Ok(ToolOutput::Text { text: done })
    }
}

/// Moves to `(x, y)` and clicks `button`, twice when `double`. Returns
/// what it did.
async fn click(
    session: &mut dyn BackendSession,
    x: u32,
    y: u32,
    button: Button,
    double: bool,
) -> Result<String, BackendError> {
    session.pointer_move(x, y).await?;
    let clicks = if double { 2 } else { 1 };
    for _ in 0..clicks {
        session.button(button, true).await?;
        session.button(button, false).await?;
    }
    let what = if double { "Double-clicked" } else { "Clicked" };
    Ok(format!("{what} the {button} button at ({x}, {y})."))
}

impl ToolHandler for Driver {
    fn call(&mut self, call: ToolCall) -> BoxFuture<'_, Result<ToolOutput, ToolFailure>> {
        Box::pin(async move { self.run(&call).await })
    }
}

/// Presses `keysyms` in order, then releases them in reverse. A key
/// already pressed is released even when a later one fails, so no
/// modifier stays held down.
async fn press(session: &mut dyn BackendSession, keysyms: &[u32]) -> Result<(), BackendError> {
    let mut pressed = 0;
    let mut result = Ok(());
    for keysym in keysyms {
        if let Err(error) = session.key(*keysym, true).await {
            result = Err(error);
            break;
        }
        pressed += 1;
    }
    for keysym in keysyms.iter().take(pressed).rev() {
        let released = session.key(*keysym, false).await;
        if result.is_ok() {
            result = released;
        }
    }
    result
}

/// Whether `(x, y)` is inside a screenshot of `size`, when one was taken.
fn within(size: Option<(u32, u32)>, x: u32, y: u32) -> Result<(), BackendError> {
    match size {
        Some((width, height)) if x >= width || y >= height => Err(BackendError::OutOfBounds {
            x,
            y,
            width,
            height,
        }),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::Driver;
    use crate::backend::Backend;
    use crate::fake::{FakeBackend, FakeCall};
    use crate::tool::{Button, ToolCall, ToolOutput};

    async fn driver(backend: &FakeBackend) -> Driver {
        Driver::new(backend.start_session().await.unwrap())
    }

    #[tokio::test]
    async fn a_double_click_moves_once_and_clicks_twice() {
        let backend = FakeBackend::new();
        let mut driver = driver(&backend).await;

        driver
            .run(&ToolCall::Click {
                x: 5,
                y: 6,
                button: Button::Right,
                double: true,
            })
            .await
            .unwrap();

        let right = |pressed| FakeCall::Button {
            button: Button::Right,
            pressed,
        };
        assert_eq!(
            backend.calls(),
            [
                FakeCall::StartSession,
                FakeCall::PointerMove { x: 5, y: 6 },
                right(true),
                right(false),
                right(true),
                right(false),
            ]
        );
    }

    #[tokio::test]
    async fn a_chord_releases_its_keys_in_reverse() {
        let backend = FakeBackend::new();
        let mut driver = driver(&backend).await;

        driver
            .run(&ToolCall::Key {
                chord: "ctrl+c".to_owned(),
            })
            .await
            .unwrap();

        let key = |keysym, pressed| FakeCall::Key { keysym, pressed };
        assert_eq!(
            backend.calls()[1..],
            [
                key(0xffe3, true),
                key(0x63, true),
                key(0x63, false),
                key(0xffe3, false)
            ]
        );
    }

    #[tokio::test]
    async fn a_point_outside_the_latest_screenshot_never_reaches_the_backend() {
        let backend = FakeBackend::with_size(100, 50);
        let mut driver = driver(&backend).await;
        let shot = driver.run(&ToolCall::Screenshot).await.unwrap();
        assert!(matches!(
            shot,
            ToolOutput::Image {
                width: 100,
                height: 50,
                ..
            }
        ));

        let failure = driver
            .run(&ToolCall::PointerMove { x: 100, y: 10 })
            .await
            .unwrap_err();

        assert!(failure.message.contains("outside"), "{failure}");
        assert_eq!(backend.calls(), [FakeCall::StartSession, FakeCall::Capture]);
    }

    #[tokio::test]
    async fn a_stopped_driver_closes_its_session_and_refuses_every_call() {
        let backend = FakeBackend::new();
        let mut driver = driver(&backend).await;

        driver.stop("Stopped by the kill switch.").await;
        let failure = driver.run(&ToolCall::Screenshot).await.unwrap_err();

        assert_eq!(failure.message, "Stopped by the kill switch.");
        assert_eq!(backend.calls(), [FakeCall::StartSession, FakeCall::Close]);
        assert!(driver.is_stopped());
    }
}
