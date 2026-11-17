//! Runs tool calls against a backend session.

use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use tokio::time::timeout;

use crate::backend::{BackendError, BackendSession, BoxFuture};
use crate::keys;
use crate::mcp::ToolHandler;
use crate::tool::{Button, ToolCall, ToolFailure, ToolOutput};

/// How long [`Driver::stop`] waits for each held key or button to go up
/// before it closes the session anyway.
const RELEASE_PATIENCE: Duration = Duration::from_millis(500);

/// One session's tool calls, in order. It remembers the size of the latest
/// screenshot so a point outside it is refused before it reaches the
/// backend, and once stopped it refuses every call with the reason.
///
/// It also remembers every key and button it pressed and hasn't released.
/// A call can be dropped halfway, when the kill switch fires or the user
/// stops the session, and [`Driver::stop`] then lets go of whatever that
/// call left held before it closes the session.
#[derive(Debug)]
pub struct Driver {
    session: Option<Box<dyn BackendSession>>,
    /// The latest screenshot's width and height.
    size: Option<(u32, u32)>,
    /// Why the session stopped, once it has.
    stopped: Option<String>,
    /// What is pressed and not yet released.
    held: Held,
}

/// Keys and buttons that are down, in the order they went down.
#[derive(Debug, Default)]
struct Held {
    keys: Vec<u32>,
    buttons: Vec<Button>,
}

impl Driver {
    /// A driver for `session`.
    #[must_use]
    pub fn new(session: Box<dyn BackendSession>) -> Self {
        Self {
            session: Some(session),
            size: None,
            stopped: None,
            held: Held::default(),
        }
    }

    /// Whether the session has stopped.
    #[must_use]
    pub const fn is_stopped(&self) -> bool {
        self.stopped.is_some()
    }

    /// Releases every key and button still held, then closes the session.
    /// Every call from now on fails with `reason`.
    pub async fn stop(&mut self, reason: impl Into<String>) {
        self.stopped.get_or_insert_with(|| reason.into());
        if let Some(mut session) = self.session.take() {
            release_all(session.as_mut(), &mut self.held).await;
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
        let held = &mut self.held;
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
                click(session, held, *x, *y, *button, *double)
                    .await
                    .map_err(ToolFailure::from)?
            }
            ToolCall::TypeText { text } => {
                type_text(session, held, text)
                    .await
                    .map_err(ToolFailure::from)?;
                // Sent, not typed: a compositor may drop a character its
                // keyboard layout has no key for (ADR 0022).
                format!("Sent {} characters.", text.chars().count())
            }
            ToolCall::Key { chord } => {
                let parsed = keys::parse_chord(chord)
                    .map_err(|error| ToolFailure::new(error.to_string()))?;
                press(session, held, &parsed.keysyms)
                    .await
                    .map_err(ToolFailure::from)?;
                format!("Pressed {chord}.")
            }
        };
        Ok(ToolOutput::Text { text: done })
    }
}

/// Presses or releases the key for `keysym`, keeping `held` current. A key
/// counts as held from before it is pressed until it is released, so a
/// call dropped halfway leaves it for [`Driver::stop`] to release.
async fn key(
    session: &mut dyn BackendSession,
    held: &mut Held,
    keysym: u32,
    pressed: bool,
) -> Result<(), BackendError> {
    if pressed {
        held.keys.push(keysym);
    }
    let result = session.key(keysym, pressed).await;
    // Released, or never pressed after all.
    if pressed == result.is_err()
        && let Some(at) = held.keys.iter().rposition(|known| *known == keysym)
    {
        held.keys.remove(at);
    }
    result
}

/// Presses or releases `button`, keeping `held` current like [`key`].
async fn button(
    session: &mut dyn BackendSession,
    held: &mut Held,
    button: Button,
    pressed: bool,
) -> Result<(), BackendError> {
    if pressed {
        held.buttons.push(button);
    }
    let result = session.button(button, pressed).await;
    if pressed == result.is_err()
        && let Some(at) = held.buttons.iter().rposition(|known| *known == button)
    {
        held.buttons.remove(at);
    }
    result
}

/// Releases whatever `held` says is down, latest first, giving each
/// release [`RELEASE_PATIENCE`]. Errors are logged by nobody: the session
/// closes next either way.
async fn release_all(session: &mut dyn BackendSession, held: &mut Held) {
    for keysym in std::mem::take(&mut held.keys).into_iter().rev() {
        let _released = timeout(RELEASE_PATIENCE, session.key(keysym, false)).await;
    }
    for pressed in std::mem::take(&mut held.buttons).into_iter().rev() {
        let _released = timeout(RELEASE_PATIENCE, session.button(pressed, false)).await;
    }
}

/// Moves to `(x, y)` and clicks `button`, twice when `double`. Returns
/// what it did.
async fn click(
    session: &mut dyn BackendSession,
    held: &mut Held,
    x: u32,
    y: u32,
    pressed: Button,
    double: bool,
) -> Result<String, BackendError> {
    session.pointer_move(x, y).await?;
    let clicks = if double { 2 } else { 1 };
    for _ in 0..clicks {
        button(session, held, pressed, true).await?;
        button(session, held, pressed, false).await?;
    }
    let what = if double { "Double-clicked" } else { "Clicked" };
    Ok(format!("{what} the {pressed} button at ({x}, {y})."))
}

/// Sends each character of `text` as its keysym, pressed then released.
async fn type_text(
    session: &mut dyn BackendSession,
    held: &mut Held,
    text: &str,
) -> Result<(), BackendError> {
    for character in text.chars() {
        let keysym = keys::for_char(character).ok_or_else(|| {
            BackendError::Untypable(format!(
                "There's no key for the character U+{:04X}.",
                u32::from(character)
            ))
        })?;
        key(session, held, keysym, true).await?;
        key(session, held, keysym, false).await?;
        // Gives a cancelled call the chance to take effect between characters.
        tokio::task::yield_now().await;
    }
    Ok(())
}

impl ToolHandler for Driver {
    fn call(&mut self, call: ToolCall) -> BoxFuture<'_, Result<ToolOutput, ToolFailure>> {
        Box::pin(async move { self.run(&call).await })
    }
}

/// Presses `keysyms` in order, then releases them in reverse. A key
/// already pressed is released even when a later one fails, so no
/// modifier stays held down.
async fn press(
    session: &mut dyn BackendSession,
    held: &mut Held,
    keysyms: &[u32],
) -> Result<(), BackendError> {
    let mut pressed = 0;
    let mut result = Ok(());
    for keysym in keysyms {
        if let Err(error) = key(session, held, *keysym, true).await {
            result = Err(error);
            break;
        }
        pressed += 1;
    }
    for keysym in keysyms.iter().take(pressed).rev() {
        let released = key(session, held, *keysym, false).await;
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
    use std::time::Duration;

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

    #[tokio::test]
    async fn stopping_mid_chord_releases_what_the_dropped_call_held() {
        let backend = FakeBackend::new();
        let mut driver = driver(&backend).await;
        // Ctrl goes down, then pressing C never finishes.
        backend.hang_input(1);

        let chord = ToolCall::Key {
            chord: "ctrl+c".to_owned(),
        };
        let dropped = tokio::time::timeout(Duration::from_millis(20), driver.run(&chord)).await;
        assert!(dropped.is_err());
        driver.stop("Stopped by the kill switch.").await;

        let key = |keysym, pressed| FakeCall::Key { keysym, pressed };
        assert_eq!(
            backend.calls()[1..],
            [
                key(0xffe3, true),
                key(0x63, false),
                key(0xffe3, false),
                FakeCall::Close
            ]
        );
    }

    #[tokio::test]
    async fn stopping_mid_click_releases_the_button() {
        let backend = FakeBackend::new();
        let mut driver = driver(&backend).await;
        // The pointer moves and the button goes down; letting go hangs.
        backend.hang_input(2);

        let click = ToolCall::Click {
            x: 1,
            y: 1,
            button: Button::Left,
            double: false,
        };
        let dropped = tokio::time::timeout(Duration::from_millis(20), driver.run(&click)).await;
        assert!(dropped.is_err());
        driver.stop("Stopped.").await;

        let left = |pressed| FakeCall::Button {
            button: Button::Left,
            pressed,
        };
        assert_eq!(
            backend.calls()[1..],
            [
                FakeCall::PointerMove { x: 1, y: 1 },
                left(true),
                left(false),
                FakeCall::Close
            ]
        );
    }

    #[tokio::test]
    async fn a_cancelled_long_text_leaves_the_rest_unsent() {
        let backend = FakeBackend::new();
        let mut driver = driver(&backend).await;
        let text = "a".repeat(1000);

        // A backend that is always ready: only the loop's own yield lets
        // the cancellation in.
        let cancelled =
            tokio::time::timeout(Duration::ZERO, driver.run(&ToolCall::TypeText { text })).await;

        assert!(cancelled.is_err());
        assert!(backend.calls().len() < 1000, "{}", backend.calls().len());
    }

    #[tokio::test]
    async fn text_is_reported_as_sent() {
        let backend = FakeBackend::new();
        let mut driver = driver(&backend).await;

        let output = driver
            .run(&ToolCall::TypeText {
                text: "hé".to_owned(),
            })
            .await
            .unwrap();

        assert_eq!(
            output,
            ToolOutput::Text {
                text: "Sent 2 characters.".to_owned()
            }
        );
    }
}
