//! The screen capture: a thread of its own that runs a `PipeWire` loop on the
//! fd the `ScreenCast` portal opened, and copies a frame when a screenshot
//! asks for one.
//!
//! The compositor sends a frame when the screen changes. A frame nobody
//! waits for isn't copied; it only marks the copy kept as behind. A
//! screenshot gets the copy at once when no frame came since, and
//! otherwise the next frame, after nudging the compositor for it by
//! pausing and resuming the stream. A compositor that sends nothing on the
//! nudge leaves it the copy kept after [`FRESH_FRAME`]. The stream asks
//! for at most [`MAX_FRAMERATE`] frames a second, and falls back to
//! whatever rate the compositor offers if it can't limit it. Shared memory
//! only: the stream never offers DMA-BUF modifiers, so the compositor sends
//! frames the CPU can read.

use std::cell::RefCell;
use std::fmt;
use std::io::Cursor;
use std::os::fd::OwnedFd;
use std::rc::Rc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use pipewire as pw;
use pw::spa;
use pw::spa::param::ParamType;
use pw::spa::param::format::{FormatProperties, MediaSubtype, MediaType};
use pw::spa::param::video::{VideoFormat, VideoInfoRaw};
use pw::spa::pod::serialize::PodSerializer;
use pw::spa::pod::{Object, Pod, Value};
use pw::spa::utils::{Direction, Fraction, Rectangle, SpaTypes};
use pw::stream::{StreamFlags, StreamRc, StreamState};
use tokio::sync::oneshot;
use tokio::time::timeout;

use super::frame::{PixelFormat, RawFrame};
use crate::backend::BackendError;

/// The most frames a second the stream asks for.
const MAX_FRAMERATE: u32 = 10;

/// How long a capture waits for the stream's first frame.
const FIRST_FRAME: Duration = Duration::from_secs(5);

/// How long a capture waits for a fresh frame before it settles for the
/// copy kept.
const FRESH_FRAME: Duration = Duration::from_millis(500);

/// What a capture is told once the stream is gone.
const STOPPED: &str = "The screen capture stopped.";

/// What the capture thread answers a request with.
type Reply = oneshot::Sender<Result<RawFrame, String>>;

/// What the capture thread is asked.
enum Command {
    /// Send the screen as it is: the copy kept, if no frame came since, or
    /// else the next frame.
    Take(Reply),
    /// Answer every waiting request with the copy kept, if there is one.
    Latest,
    /// Stop the loop and disconnect.
    Stop,
}

/// The capture thread, which stops when this is dropped.
pub(crate) struct Capture {
    commands: pw::channel::Sender<Command>,
    thread: Option<JoinHandle<()>>,
}

impl fmt::Debug for Capture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Capture").finish_non_exhaustive()
    }
}

impl Capture {
    /// Starts capturing `PipeWire` node `node` over `fd`, the remote the
    /// portal opened.
    ///
    /// # Errors
    ///
    /// [`BackendError::Failed`] when the thread or the stream can't start.
    pub(crate) async fn start(fd: OwnedFd, node: u32) -> Result<Self, BackendError> {
        let (commands, receiver) = pw::channel::channel();
        let (ready, started) = oneshot::channel();
        let thread = thread::Builder::new()
            .name("computer-use-capture".to_owned())
            .spawn(move || run(fd, node, receiver, ready))
            .map_err(|error| {
                BackendError::Failed(format!("Couldn't start the screen capture: {error}"))
            })?;
        // From here on dropping it stops the thread, whether this returns an
        // error or is dropped while it waits.
        let capture = Self {
            commands,
            thread: Some(thread),
        };
        match started.await {
            Ok(Ok(())) => Ok(capture),
            Ok(Err(reason)) => Err(BackendError::Failed(format!(
                "Couldn't start the screen capture: {reason}"
            ))),
            Err(_) => Err(BackendError::Failed(STOPPED.to_owned())),
        }
    }

    /// The latest frame.
    ///
    /// # Errors
    ///
    /// [`BackendError::Failed`] when the stream stopped or sent nothing in
    /// [`FIRST_FRAME`].
    pub(crate) async fn take(&self) -> Result<RawFrame, BackendError> {
        let (reply, mut frame) = oneshot::channel();
        if self.commands.send(Command::Take(reply)).is_err() {
            return Err(BackendError::Failed(STOPPED.to_owned()));
        }
        // A frame the thread didn't copy came since the last copy. If no
        // new one follows the nudge, the screen settled after a change the
        // copy may not show; the copy is still the best there is.
        if let Ok(answered) = timeout(FRESH_FRAME, &mut frame).await {
            return answer(answered);
        }
        if self.commands.send(Command::Latest).is_err() {
            return Err(BackendError::Failed(STOPPED.to_owned()));
        }
        match timeout(FIRST_FRAME, frame).await {
            Ok(answered) => answer(answered),
            Err(_) => Err(BackendError::Failed(format!(
                "The screen cast sent no picture in {} seconds.",
                FIRST_FRAME.as_secs()
            ))),
        }
    }
}

/// What the thread's answer to a request comes to.
fn answer(
    answered: Result<Result<RawFrame, String>, oneshot::error::RecvError>,
) -> Result<RawFrame, BackendError> {
    match answered {
        Ok(Ok(frame)) => Ok(frame),
        Ok(Err(reason)) => Err(BackendError::Failed(reason)),
        Err(_) => Err(BackendError::Failed(STOPPED.to_owned())),
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        // The thread quits within one loop iteration; it isn't joined, so
        // dropping never blocks the runtime.
        let _gone = self.commands.send(Command::Stop);
        drop(self.thread.take());
    }
}

/// What the loop knows, shared by its callbacks.
#[derive(Debug, Default)]
struct State {
    /// The negotiated format and size, once there is one.
    format: Option<(PixelFormat, u32, u32)>,
    /// The last frame copied.
    latest: Option<RawFrame>,
    /// Whether a frame came that wasn't copied, so `latest` may be behind
    /// the screen.
    dirty: bool,
    /// Requests waiting for the next frame.
    waiting: Vec<Reply>,
    /// Why the stream stopped, once it has.
    failed: Option<String>,
}

impl State {
    /// Answers `reply` with the copy kept when it is the screen as it is,
    /// or keeps `reply` for the next frame. Returns whether it waits, so
    /// the loop can nudge the compositor for a frame.
    fn take(&mut self, reply: Reply) -> bool {
        if let Some(reason) = &self.failed {
            let _gone = reply.send(Err(reason.clone()));
            return false;
        }
        match &self.latest {
            Some(frame) if !self.dirty => {
                let _gone = reply.send(Ok(frame.clone()));
                false
            }
            _ => {
                // A request that timed out has gone: without pruning, a blank
                // stream would keep one per call and copy the first frame to
                // each.
                self.waiting.retain(|waiting| !waiting.is_closed());
                self.waiting.push(reply);
                true
            }
        }
    }

    /// Answers every waiting request with the copy kept, if there is one.
    fn latest(&mut self) {
        if let Some(frame) = &self.latest {
            for reply in self.waiting.drain(..) {
                let _gone = reply.send(Ok(frame.clone()));
            }
        }
    }

    /// Whether the frame that just came has to be copied: only when a
    /// request waits for it. Otherwise it only marks the copy as behind.
    fn wants_frame(&mut self) -> bool {
        self.waiting.retain(|waiting| !waiting.is_closed());
        if self.waiting.is_empty() {
            self.dirty = true;
            return false;
        }
        true
    }

    /// Keeps a copy of a frame of the negotiated format, reusing the last
    /// one's allocation, and answers every waiting request with it.
    fn store(&mut self, stride: usize, bytes: &[u8]) {
        let Some((format, width, height)) = self.format else {
            return;
        };
        self.dirty = false;
        let mut frame = self.latest.take().unwrap_or_else(|| RawFrame {
            format,
            width,
            height,
            stride,
            bytes: Vec::new(),
        });
        frame.format = format;
        frame.width = width;
        frame.height = height;
        frame.stride = stride;
        frame.bytes.clear();
        frame.bytes.extend_from_slice(bytes);
        for reply in self.waiting.drain(..) {
            let _gone = reply.send(Ok(frame.clone()));
        }
        self.latest = Some(frame);
    }

    /// Fails every request from now on with `reason`.
    fn fail(&mut self, reason: String) {
        for reply in self.waiting.drain(..) {
            let _gone = reply.send(Err(reason.clone()));
        }
        self.failed.get_or_insert(reason);
    }
}

/// The thread's body: tells `ready` whether the stream connected, then runs
/// the loop until [`Command::Stop`].
fn run(
    fd: OwnedFd,
    node: u32,
    receiver: pw::channel::Receiver<Command>,
    ready: oneshot::Sender<Result<(), String>>,
) {
    pw::init();
    let (main_loop, _context, core) = match open(fd) {
        Ok(connected) => connected,
        Err(error) => {
            let _gone = ready.send(Err(error.to_string()));
            return;
        }
    };
    let state = Rc::new(RefCell::new(State::default()));
    let stream = match connect(&core, node, &state) {
        Ok(stream) => stream,
        Err(error) => {
            let _gone = ready.send(Err(error));
            return;
        }
    };
    let quit = main_loop.downgrade();
    let requests = Rc::clone(&state);
    let nudged = stream.stream.clone();
    let _commands = receiver.attach(main_loop.loop_(), move |command| match command {
        Command::Take(reply) => {
            let waits = requests.borrow_mut().take(reply);
            if waits {
                nudge(&nudged);
            }
        }
        Command::Latest => requests.borrow_mut().latest(),
        Command::Stop => {
            if let Some(main_loop) = quit.upgrade() {
                main_loop.quit();
            }
        }
    });
    let _gone = ready.send(Ok(()));
    main_loop.run();
    let _disconnected = stream.stream.disconnect();
    state.borrow_mut().fail(STOPPED.to_owned());
}

/// Pauses and resumes the stream, which makes compositors that send frames
/// only when the screen changes send the current one. A compositor that
/// doesn't leaves the request to [`Command::Latest`].
fn nudge(stream: &StreamRc) {
    let resumed = stream
        .set_active(false)
        .and_then(|()| stream.set_active(true));
    if let Err(error) = resumed {
        tracing::debug!(%error, "couldn't nudge the screen cast for a frame");
    }
}

/// A loop, its context and the core connected over `fd`.
fn open(
    fd: OwnedFd,
) -> Result<
    (
        pw::main_loop::MainLoopRc,
        pw::context::ContextRc,
        pw::core::CoreRc,
    ),
    pw::Error,
> {
    let main_loop = pw::main_loop::MainLoopRc::new(None)?;
    let context = pw::context::ContextRc::new(&main_loop, None)?;
    let core = context.connect_fd_rc(fd, None)?;
    Ok((main_loop, context, core))
}

/// The stream, and the listener that has to live as long as it.
struct Connected {
    stream: StreamRc,
    _listener: pw::stream::StreamListener<()>,
}

/// Connects a stream to `node` that keeps the latest frame in `state`.
fn connect(
    core: &pw::core::CoreRc,
    node: u32,
    state: &Rc<RefCell<State>>,
) -> Result<Connected, String> {
    let stream = StreamRc::new(
        core.clone(),
        "concierge-computer-use",
        pw::properties::properties! {
            *pw::keys::MEDIA_TYPE => "Video",
            *pw::keys::MEDIA_CATEGORY => "Capture",
            *pw::keys::MEDIA_ROLE => "Screen",
        },
    )
    .map_err(|error| error.to_string())?;
    let on_state = Rc::clone(state);
    let on_format = Rc::clone(state);
    let on_frame = Rc::clone(state);
    let listener = stream
        .add_local_listener_with_user_data(())
        .state_changed(move |_, (), _, new| match new {
            StreamState::Error(error) => on_state
                .borrow_mut()
                .fail(format!("The screen cast failed: {error}")),
            StreamState::Unconnected => on_state
                .borrow_mut()
                .fail("The screen cast ended.".to_owned()),
            StreamState::Connecting | StreamState::Paused | StreamState::Streaming => {}
        })
        .param_changed(move |_, (), id, param| {
            if id != ParamType::Format.as_raw() {
                return;
            }
            let Some(param) = param else {
                return;
            };
            match negotiated(param) {
                Ok(format) => on_format.borrow_mut().format = Some(format),
                Err(reason) => on_format.borrow_mut().fail(reason),
            }
        })
        .process(move |stream, ()| {
            let Some(mut buffer) = stream.dequeue_buffer() else {
                return;
            };
            if !on_frame.borrow_mut().wants_frame() {
                return;
            }
            let Some(data) = buffer.datas_mut().first_mut() else {
                return;
            };
            // Frames the CPU can't read, and the empty buffers some
            // compositors send when only the cursor moved, are skipped.
            if data.type_() == spa::buffer::DataType::DmaBuf {
                return;
            }
            let chunk = data.chunk();
            if chunk.flags().contains(spa::buffer::ChunkFlags::CORRUPTED) || chunk.size() == 0 {
                return;
            }
            let (Ok(offset), Ok(size)) = (
                usize::try_from(chunk.offset()),
                usize::try_from(chunk.size()),
            ) else {
                return;
            };
            // A negative stride, a bottom-up frame, is read as packed rows.
            let stride = usize::try_from(chunk.stride()).unwrap_or(0);
            let Some(bytes) = data
                .data()
                .and_then(|bytes| bytes.get(offset..offset.checked_add(size)?))
            else {
                return;
            };
            on_frame.borrow_mut().store(stride, bytes);
        })
        .register()
        .map_err(|error| error.to_string())?;

    // Limited to MAX_FRAMERATE first, then whatever rate the compositor
    // wants, for one that can't limit it.
    let limited = format_pod(true)?;
    let unlimited = format_pod(false)?;
    let mut params = [pod(&limited)?, pod(&unlimited)?];
    stream
        .connect(
            Direction::Input,
            Some(node),
            StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS,
            &mut params,
        )
        .map_err(|error| error.to_string())?;
    Ok(Connected {
        stream,
        _listener: listener,
    })
}

/// The pixel format and size the stream settled on.
fn negotiated(param: &Pod) -> Result<(PixelFormat, u32, u32), String> {
    let (media_type, media_subtype) = spa::param::format_utils::parse_format(param)
        .map_err(|error| format!("The screen cast sent a format it can't describe: {error}"))?;
    if media_type != MediaType::Video || media_subtype != MediaSubtype::Raw {
        return Err("The screen cast doesn't send raw video.".to_owned());
    }
    let mut info = VideoInfoRaw::new();
    info.parse(param)
        .map_err(|error| format!("The screen cast sent a format it can't describe: {error}"))?;
    let format = pixel_format(info.format()).ok_or_else(|| {
        format!(
            "The screen cast sends pixels as {:?}, which Concierge can't read.",
            info.format()
        )
    })?;
    let size = info.size();
    Ok((format, size.width, size.height))
}

/// The SPA formats the capture reads, most likely first.
const FORMATS: [(VideoFormat, PixelFormat); 10] = [
    (VideoFormat::BGRx, PixelFormat::Bgrx),
    (VideoFormat::BGRA, PixelFormat::Bgra),
    (VideoFormat::RGBx, PixelFormat::Rgbx),
    (VideoFormat::RGBA, PixelFormat::Rgba),
    (VideoFormat::xRGB, PixelFormat::Xrgb),
    (VideoFormat::xBGR, PixelFormat::Xbgr),
    (VideoFormat::ARGB, PixelFormat::Argb),
    (VideoFormat::ABGR, PixelFormat::Abgr),
    (VideoFormat::RGB, PixelFormat::Rgb),
    (VideoFormat::BGR, PixelFormat::Bgr),
];

/// The capture's name for an SPA video format, if it reads it.
fn pixel_format(format: VideoFormat) -> Option<PixelFormat> {
    FORMATS
        .iter()
        .find(|(known, _)| *known == format)
        .map(|(_, pixel)| *pixel)
}

/// The `EnumFormat` the stream offers, serialized: raw video in any of
/// [`FORMATS`], any size, and, when `limited`, at most [`MAX_FRAMERATE`]
/// frames a second.
fn format_pod(limited: bool) -> Result<Vec<u8>, String> {
    let video_format = spa::pod::property!(
        FormatProperties::VideoFormat,
        Choice,
        Enum,
        Id,
        FORMATS[0].0,
        FORMATS[0].0,
        FORMATS[1].0,
        FORMATS[2].0,
        FORMATS[3].0,
        FORMATS[4].0,
        FORMATS[5].0,
        FORMATS[6].0,
        FORMATS[7].0,
        FORMATS[8].0,
        FORMATS[9].0,
    );
    let mut object: Object = spa::pod::object!(
        SpaTypes::ObjectParamFormat,
        ParamType::EnumFormat,
        spa::pod::property!(FormatProperties::MediaType, Id, MediaType::Video),
        spa::pod::property!(FormatProperties::MediaSubtype, Id, MediaSubtype::Raw),
        video_format,
        spa::pod::property!(
            FormatProperties::VideoSize,
            Choice,
            Range,
            Rectangle,
            Rectangle {
                width: 1920,
                height: 1080
            },
            Rectangle {
                width: 1,
                height: 1
            },
            Rectangle {
                width: 16_384,
                height: 16_384
            }
        ),
        spa::pod::property!(
            FormatProperties::VideoFramerate,
            Choice,
            Range,
            Fraction,
            Fraction { num: 0, denom: 1 },
            Fraction { num: 0, denom: 1 },
            Fraction {
                num: 1000,
                denom: 1
            }
        ),
    );
    if limited {
        object.properties.push(spa::pod::property!(
            FormatProperties::VideoMaxFramerate,
            Choice,
            Range,
            Fraction,
            Fraction {
                num: MAX_FRAMERATE,
                denom: 1
            },
            Fraction { num: 1, denom: 1 },
            Fraction {
                num: MAX_FRAMERATE,
                denom: 1
            }
        ));
    }
    PodSerializer::serialize(Cursor::new(Vec::new()), &Value::Object(object))
        .map(|(bytes, _)| bytes.into_inner())
        .map_err(|error| format!("Couldn't describe the screen cast's format: {error:?}"))
}

/// `bytes` as a pod.
fn pod(bytes: &[u8]) -> Result<&Pod, String> {
    Pod::from_bytes(bytes).ok_or_else(|| "Couldn't describe the screen cast's format.".to_owned())
}

#[cfg(test)]
mod tests {
    use tokio::sync::oneshot;

    use super::{FORMATS, State, format_pod, pixel_format, pod};
    use crate::linux::frame::PixelFormat;

    #[test]
    fn a_request_before_the_first_frame_gets_that_frame() {
        let mut state = State {
            format: Some((PixelFormat::Bgrx, 1, 1)),
            ..State::default()
        };
        let (reply, mut frame) = oneshot::channel();

        state.take(reply);
        assert!(frame.try_recv().is_err());
        state.store(4, &[1, 2, 3, 0]);

        let frame = frame.try_recv().unwrap().unwrap();
        assert_eq!(frame.bytes, [1, 2, 3, 0]);
        assert_eq!((frame.width, frame.height, frame.stride), (1, 1, 4));
    }

    #[test]
    fn a_request_gets_the_latest_frame_at_once() {
        let mut state = State {
            format: Some((PixelFormat::Rgbx, 1, 1)),
            ..State::default()
        };
        state.store(4, &[1, 1, 1, 1]);
        state.store(4, &[2, 2, 2, 2]);
        let (reply, mut frame) = oneshot::channel();

        state.take(reply);

        assert_eq!(frame.try_recv().unwrap().unwrap().bytes, [2, 2, 2, 2]);
    }

    #[test]
    fn a_frame_nobody_waits_for_is_not_copied_and_the_next_request_waits() {
        let mut state = State {
            format: Some((PixelFormat::Rgbx, 1, 1)),
            ..State::default()
        };
        let (first, mut answered) = oneshot::channel();
        assert!(state.take(first));
        assert!(state.wants_frame());
        state.store(4, &[1, 1, 1, 1]);
        assert_eq!(answered.try_recv().unwrap().unwrap().bytes, [1, 1, 1, 1]);

        // A frame arrives with nobody waiting: not copied.
        assert!(!state.wants_frame());

        let (second, mut waiting) = oneshot::channel();
        assert!(state.take(second), "the copy is behind, so it waits");
        assert!(waiting.try_recv().is_err());

        // Nothing came after the nudge: it settles for the copy kept.
        state.latest();
        assert_eq!(waiting.try_recv().unwrap().unwrap().bytes, [1, 1, 1, 1]);
    }

    #[test]
    fn with_no_frame_since_the_copy_a_request_gets_it_at_once() {
        let mut state = State {
            format: Some((PixelFormat::Rgbx, 1, 1)),
            ..State::default()
        };
        let (first, _answered) = oneshot::channel();
        state.take(first);
        state.store(4, &[7, 7, 7, 7]);

        let (second, mut answered) = oneshot::channel();
        assert!(!state.take(second));
        assert_eq!(answered.try_recv().unwrap().unwrap().bytes, [7, 7, 7, 7]);
    }

    #[test]
    fn asking_for_the_latest_with_no_copy_keeps_waiting() {
        let mut state = State::default();
        let (reply, mut answered) = oneshot::channel();
        state.take(reply);

        state.latest();

        assert!(answered.try_recv().is_err());
        assert_eq!(state.waiting.len(), 1);
    }

    #[test]
    fn a_request_that_has_gone_is_neither_kept_nor_copied_to() {
        let mut state = State {
            format: Some((PixelFormat::Rgbx, 1, 1)),
            ..State::default()
        };
        for _ in 0..3 {
            let (gone, _) = oneshot::channel();
            state.take(gone);
        }
        assert_eq!(state.waiting.len(), 1, "only the latest, until it goes");
        assert!(!state.wants_frame(), "nobody waits any more");
        let (reply, _answered) = oneshot::channel();
        state.take(reply);
        assert_eq!(state.waiting.len(), 1);
    }

    #[test]
    fn a_frame_before_the_format_is_dropped() {
        let mut state = State::default();
        state.store(4, &[1, 2, 3, 4]);
        assert!(state.latest.is_none());
    }

    #[test]
    fn a_failed_stream_answers_every_request_with_why() {
        let mut state = State::default();
        let (waiting, mut early) = oneshot::channel();
        state.take(waiting);

        state.fail("The screen cast ended.".to_owned());
        let (late, mut after) = oneshot::channel();
        state.take(late);

        assert_eq!(
            early.try_recv().unwrap().unwrap_err(),
            "The screen cast ended."
        );
        assert_eq!(
            after.try_recv().unwrap().unwrap_err(),
            "The screen cast ended."
        );
    }

    #[test]
    fn every_offered_format_is_one_the_capture_reads() {
        for (format, pixel) in FORMATS {
            assert_eq!(pixel_format(format), Some(pixel));
        }
        assert_eq!(
            pixel_format(pipewire::spa::param::video::VideoFormat::I420),
            None
        );
    }

    #[test]
    fn both_format_offers_serialize_to_pods() {
        for limited in [true, false] {
            let bytes = format_pod(limited).unwrap();
            assert!(pod(&bytes).is_ok());
        }
        assert!(format_pod(true).unwrap().len() > format_pod(false).unwrap().len());
    }
}
