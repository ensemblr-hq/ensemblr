//! One Computer use session on the portals: a `RemoteDesktop` session with
//! a `ScreenCast` source in it, so one consent dialog covers both and the
//! pointer moves in the coordinates of the stream that is captured.

use std::time::Duration;

use ashpd::desktop::remote_desktop::{
    DeviceType, KeyState, NotifyKeyboardKeysymOptions, NotifyPointerButtonOptions,
    NotifyPointerMotionAbsoluteOptions, RemoteDesktop, SelectDevicesOptions, StartOptions,
};
use ashpd::desktop::screencast::{
    CursorMode, OpenPipeWireRemoteOptions, Screencast, SelectSourcesOptions, SourceType,
};
use ashpd::desktop::{CreateSessionOptions, PersistMode, ResponseError, Session};
use ashpd::enumflags2::BitFlags;
use tokio::time::{Instant, sleep_until, timeout};

use super::capture::Capture;
use super::frame::{self, Mapping};
use super::{PORTAL_PATIENCE, connection};
use crate::backend::{BackendError, BackendSession, BoxFuture, Screenshot};
use crate::tool::Button;

/// How long a screenshot waits after the last input, so what the input
/// changed is on screen.
const SETTLE: Duration = Duration::from_millis(200);

/// Linux evdev button codes, which `NotifyPointerButton` takes.
const BTN_LEFT: i32 = 0x110;
const BTN_RIGHT: i32 = 0x111;
const BTN_MIDDLE: i32 = 0x112;

/// The evdev code of `button`.
pub(crate) const fn button_code(button: Button) -> i32 {
    match button {
        Button::Left => BTN_LEFT,
        Button::Right => BTN_RIGHT,
        Button::Middle => BTN_MIDDLE,
    }
}

/// The portal's key state for pressed or released.
const fn key_state(pressed: bool) -> KeyState {
    if pressed {
        KeyState::Pressed
    } else {
        KeyState::Released
    }
}

/// A running session.
#[derive(Debug)]
pub(crate) struct PortalSession {
    remote: RemoteDesktop,
    session: Session<RemoteDesktop>,
    /// The `PipeWire` node of the captured monitor, which absolute pointer
    /// motion is relative to.
    node: u32,
    /// The stream's logical size, when the portal said it.
    logical: Option<(u32, u32)>,
    capture: Capture,
    /// How the latest screenshot's pixels map to the stream.
    mapping: Option<Mapping>,
    /// When input last went in, which the next screenshot waits on.
    last_input: Option<Instant>,
}

/// Starts a session. The compositor shows its consent dialog, which asks
/// every time: nothing is persisted, and no restore token is kept.
pub(crate) async fn start() -> Result<PortalSession, BackendError> {
    let connection = connection().await.map_err(BackendError::Unavailable)?;
    let remote = RemoteDesktop::with_connection(connection.clone())
        .await
        .map_err(|error| unavailable("Remote Desktop", &error))?;
    let cast = Screencast::with_connection(connection)
        .await
        .map_err(|error| unavailable("Screen Cast", &error))?;
    let session = remote
        .create_session(CreateSessionOptions::default())
        .await
        .map_err(|error| failed(&error))?;
    match negotiate(&remote, &cast, &session).await {
        Ok((node, logical, capture)) => Ok(PortalSession {
            remote,
            session,
            node,
            logical,
            capture,
            mapping: None,
            last_input: None,
        }),
        Err(error) => {
            let _closed = session.close().await;
            Err(error)
        }
    }
}

/// Picks the devices and the screen, starts the session and the capture.
///
/// The pointer drawn into the picture, where the portal can, so Claude sees
/// where it is.
///
/// Asks `remote` for the keyboard and pointer and `cast` for one monitor, both
/// on `session`. Returns the stream's PipeWire node, its size in the desktop's
/// logical units where the portal says, and the capture reading it.
///
/// # Errors
///
/// The portal refuses or the user declines, its dialog goes unanswered, it
/// withholds the keyboard or pointer or shares no screen, or the capture can't
/// start.
async fn negotiate(
    remote: &RemoteDesktop,
    cast: &Screencast,
    session: &Session<RemoteDesktop>,
) -> Result<(u32, Option<(u32, u32)>, Capture), BackendError> {
    let wanted = DeviceType::Keyboard | DeviceType::Pointer;
    remote
        .select_devices(
            session,
            SelectDevicesOptions::default()
                .set_devices(wanted)
                .set_persist_mode(PersistMode::DoNot),
        )
        .await
        .and_then(|request| request.response())
        .map_err(|error| failed(&error))?;
    let cursor = cast
        .available_cursor_modes()
        .await
        .unwrap_or_default()
        .contains(CursorMode::Embedded);
    let sources = SelectSourcesOptions::default()
        .set_sources(BitFlags::from(SourceType::Monitor))
        .set_multiple(false)
        .set_persist_mode(PersistMode::DoNot)
        .set_cursor_mode(cursor.then_some(CursorMode::Embedded));
    cast.select_sources(session, sources)
        .await
        .and_then(|request| request.response())
        .map_err(|error| failed(&error))?;
    let started = timeout(
        PORTAL_PATIENCE,
        remote.start(session, None, StartOptions::default()),
    )
    .await
    .map_err(|_| {
        BackendError::Failed("The desktop's screen sharing dialog wasn't answered.".to_owned())
    })?
    .and_then(|request| request.response())
    .map_err(|error| failed(&error))?;
    if !started.devices().contains(wanted) {
        return Err(BackendError::Failed(
            "The desktop didn't allow control of both the keyboard and the pointer.".to_owned(),
        ));
    }
    let stream = started
        .streams()
        .first()
        .ok_or_else(|| BackendError::Failed("The desktop shared no screen.".to_owned()))?;
    let node = stream.pipe_wire_node_id();
    let logical = stream.size().and_then(|(width, height)| {
        Some((u32::try_from(width).ok()?, u32::try_from(height).ok()?))
    });
    let fd = cast
        .open_pipe_wire_remote(session, OpenPipeWireRemoteOptions::default())
        .await
        .map_err(|error| failed(&error))?;
    let capture = Capture::start(fd, node).await?;
    Ok((node, logical, capture))
}

/// A portal that isn't there.
fn unavailable(portal: &str, error: &ashpd::Error) -> BackendError {
    BackendError::Unavailable(format!(
        "Your desktop's portal doesn't offer {portal} ({error})."
    ))
}

/// A portal call that failed, or the user's cancel.
fn failed(error: &ashpd::Error) -> BackendError {
    match error {
        ashpd::Error::Response(ResponseError::Cancelled) => BackendError::Failed(
            "You declined the desktop's screen sharing dialog, so Computer use didn't start."
                .to_owned(),
        ),
        error => BackendError::Failed(format!("The desktop portal refused: {error}.")),
    }
}

/// An input call that failed.
fn input_failed(error: &ashpd::Error) -> BackendError {
    BackendError::Failed(format!("The desktop didn't take the input: {error}."))
}

impl PortalSession {
    /// Notes that input just went in.
    fn touched(&mut self) {
        self.last_input = Some(Instant::now());
    }
}

impl BackendSession for PortalSession {
    fn capture(&mut self) -> BoxFuture<'_, Result<Screenshot, BackendError>> {
        Box::pin(async move {
            if let Some(last_input) = self.last_input {
                sleep_until(last_input + SETTLE).await;
            }
            let raw = self.capture.take().await?;
            let frame_size = (raw.width, raw.height);
            let screenshot = tokio::task::spawn_blocking(move || frame::screenshot(&raw))
                .await
                .map_err(|error| {
                    BackendError::Failed(format!("Couldn't make the screenshot: {error}"))
                })??;
            let logical = self.logical.unwrap_or(frame_size);
            self.mapping = Some(Mapping::new((screenshot.width, screenshot.height), logical));
            Ok(screenshot)
        })
    }

    fn pointer_move(&mut self, x: u32, y: u32) -> BoxFuture<'_, Result<(), BackendError>> {
        Box::pin(async move {
            let mapping = self.mapping.ok_or_else(|| {
                BackendError::Failed(
                    "Take a screenshot first, so the point has a screen to be on.".to_owned(),
                )
            })?;
            let (x, y) = mapping.to_stream(x, y);
            self.remote
                .notify_pointer_motion_absolute(
                    &self.session,
                    self.node,
                    x,
                    y,
                    NotifyPointerMotionAbsoluteOptions::default(),
                )
                .await
                .map_err(|error| input_failed(&error))?;
            self.touched();
            Ok(())
        })
    }

    fn button(&mut self, button: Button, pressed: bool) -> BoxFuture<'_, Result<(), BackendError>> {
        Box::pin(async move {
            self.remote
                .notify_pointer_button(
                    &self.session,
                    button_code(button),
                    key_state(pressed),
                    NotifyPointerButtonOptions::default(),
                )
                .await
                .map_err(|error| input_failed(&error))?;
            self.touched();
            Ok(())
        })
    }

    fn key(&mut self, keysym: u32, pressed: bool) -> BoxFuture<'_, Result<(), BackendError>> {
        Box::pin(async move {
            let keysym = i32::try_from(keysym).map_err(|_| {
                BackendError::Untypable(format!("0x{keysym:x} isn't a key the desktop knows."))
            })?;
            self.remote
                .notify_keyboard_keysym(
                    &self.session,
                    keysym,
                    key_state(pressed),
                    NotifyKeyboardKeysymOptions::default(),
                )
                .await
                .map_err(|error| input_failed(&error))?;
            self.touched();
            Ok(())
        })
    }

    fn close(self: Box<Self>) -> BoxFuture<'static, ()> {
        Box::pin(async move {
            let Self {
                session, capture, ..
            } = *self;
            drop(capture);
            if let Err(error) = session.close().await {
                tracing::debug!(%error, "the Computer use portal session was already closed");
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::button_code;
    use crate::tool::Button;

    #[test]
    fn buttons_are_their_evdev_codes() {
        assert_eq!(button_code(Button::Left), 272);
        assert_eq!(button_code(Button::Right), 273);
        assert_eq!(button_code(Button::Middle), 274);
    }
}
