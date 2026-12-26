//! The microphone, through `PipeWire`'s own API: a thread of its own runs a
//! `PipeWire` loop with one capture stream on the default source, and keeps
//! what it hears in memory.
//!
//! The stream asks for mono 32-bit float at 16 kHz, so `PipeWire`'s adapter
//! converts and resamples on the server side. Should a server ever
//! negotiate something else, the capture mixes down to mono as it goes and
//! [`Capture::finish`] resamples.

use std::fmt;
use std::io::Cursor;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use pipewire as pw;
use pw::spa;
use pw::spa::param::ParamType;
use pw::spa::param::audio::{AudioFormat, AudioInfoRaw};
use pw::spa::param::format::{MediaSubtype, MediaType};
use pw::spa::pod::serialize::PodSerializer;
use pw::spa::pod::{Object, Pod, Value};
use pw::spa::utils::{Direction, SpaTypes};
use pw::stream::{StreamFlags, StreamRc, StreamState};

use crate::DictationError;
use crate::engine::audio::{WHISPER_RATE, append_mono, note_failure, resample};
use crate::engine::level::Meter;

/// How long [`Capture::start`] waits for audio to flow. A stream with no
/// source to link to never starts, which is how a missing microphone shows.
const START: Duration = Duration::from_secs(3);

/// What the capture thread is asked.
enum Command {
    /// Stop the loop and disconnect.
    Stop,
}

/// What the recording holds so far, shared between the capture thread and
/// the [`Capture`] the UI holds.
#[derive(Debug)]
struct Recorded {
    /// Mono samples at `rate`.
    samples: Vec<f32>,
    /// The negotiated rate, 0 until there is one.
    rate: u32,
    /// The negotiated channel count.
    channels: usize,
    /// The most samples kept: `rate` times the limit.
    limit: Duration,
    /// Whether samples were dropped at the limit.
    full: bool,
    /// Why capture stopped on its own, if it did.
    failed: Option<String>,
    /// Whether the recording was asked to stop. Tearing the stream down
    /// changes its state on purpose, and none of that is a failure.
    stopping: bool,
    meter: Meter,
    /// One buffer's mono samples, kept so PipeWire's real-time `process`
    /// callback doesn't allocate on every buffer.
    scratch: Vec<f32>,
}

impl Recorded {
    fn new(limit: Duration) -> Self {
        Self {
            samples: Vec::new(),
            rate: 0,
            channels: 1,
            limit,
            full: false,
            failed: None,
            stopping: false,
            meter: Meter::default(),
            scratch: Vec::new(),
        }
    }

    /// The most samples kept at the negotiated rate.
    fn capacity(&self) -> usize {
        let samples = u128::from(self.rate) * self.limit.as_millis() / 1000;
        usize::try_from(samples).unwrap_or(usize::MAX)
    }

    /// Takes in one buffer of interleaved little-endian floats, and returns
    /// the meter's new reading. Before the format is known, buffers are
    /// dropped.
    fn take_in(&mut self, bytes: &[u8]) -> Option<f32> {
        if self.rate == 0 {
            return None;
        }
        let mut mono = std::mem::take(&mut self.scratch);
        mono.clear();
        append_mono(bytes, self.channels, &mut mono);
        let level = self.meter.update(&mono);
        let room = self.capacity().saturating_sub(self.samples.len());
        if mono.len() > room {
            self.full = true;
        }
        self.samples.extend(mono.iter().take(room));
        self.scratch = mono;
        Some(level)
    }

    /// Takes the negotiated format. A new rate mid-recording would mix
    /// two rates into one buffer, so the recording ends there.
    fn negotiated(&mut self, rate: u32, channels: u32) {
        if self.rate != 0 && rate != self.rate {
            self.fail("the microphone's sample rate changed".to_owned());
        }
        self.rate = rate;
        self.channels = usize::try_from(channels).unwrap_or(1).max(1);
    }

    /// Marks the recording as asked to stop: from here on the stream going
    /// away is expected.
    fn stop(&mut self) {
        self.stopping = true;
    }

    /// The stream left the server. Unless a stop was asked for, that is the
    /// microphone going away.
    fn disconnected(&mut self) {
        if !self.stopping {
            self.fail("the microphone was disconnected".to_owned());
        }
    }

    fn fail(&mut self, reason: String) {
        note_failure(&mut self.failed, &mut self.full, reason);
        self.limit = Duration::ZERO;
    }

    fn elapsed(&self) -> Duration {
        if self.rate == 0 {
            return Duration::ZERO;
        }
        let micros = u128::try_from(self.samples.len()).unwrap_or(u128::MAX) * 1_000_000
            / u128::from(self.rate);
        Duration::from_micros(u64::try_from(micros).unwrap_or(u64::MAX))
    }
}

/// What both sides of the capture share.
#[derive(Debug)]
struct Shared {
    recorded: Mutex<Recorded>,
    /// The meter's reading as `f32` bits, so polling it never waits on the
    /// lock the capture thread takes.
    level: AtomicU32,
}

impl Shared {
    fn recorded(&self) -> MutexGuard<'_, Recorded> {
        self.recorded.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A recording from the default microphone. Dropping it stops the capture
/// thread without waiting for it.
pub(crate) struct Capture {
    commands: pw::channel::Sender<Command>,
    thread: Option<JoinHandle<()>>,
    shared: Arc<Shared>,
}

impl fmt::Debug for Capture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Capture")
            .field("shared", &self.shared)
            .finish_non_exhaustive()
    }
}

impl Capture {
    /// Starts recording, keeping at most `limit` of audio, and returns once
    /// audio flows. `app` names the stream to `PipeWire`.
    ///
    /// Once the thread runs, dropping the capture stops it, so every early
    /// return does.
    ///
    /// # Errors
    ///
    /// [`DictationError::AudioServer`] when `PipeWire` can't be reached or the
    /// thread can't start, [`DictationError::NoMicrophone`] when the stream
    /// doesn't start within [`START`].
    pub(crate) fn start(app: &'static str, limit: Duration) -> Result<Self, DictationError> {
        let shared = Arc::new(Shared {
            recorded: Mutex::new(Recorded::new(limit)),
            level: AtomicU32::new(0),
        });
        let (commands, receiver) = pw::channel::channel();
        let (ready, started) = mpsc::sync_channel(1);
        let for_thread = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("dictation-capture".to_owned())
            .spawn(move || run(&for_thread, app, receiver, &ready))
            .map_err(|error| DictationError::AudioServer(error.to_string()))?;
        let capture = Self {
            commands,
            thread: Some(thread),
            shared,
        };
        match started.recv_timeout(START) {
            Ok(Ok(())) => Ok(capture),
            Ok(Err(error)) => Err(error),
            Err(RecvTimeoutError::Timeout) => Err(DictationError::NoMicrophone),
            Err(RecvTimeoutError::Disconnected) => Err(DictationError::AudioServer(
                "the capture thread stopped".to_owned(),
            )),
        }
    }

    pub(crate) fn level(&self) -> f32 {
        f32::from_bits(self.shared.level.load(Ordering::Relaxed))
    }

    pub(crate) fn elapsed(&self) -> Duration {
        self.shared.recorded().elapsed()
    }

    pub(crate) fn reached_limit(&self) -> bool {
        self.shared.recorded().full
    }

    /// Stops recording and returns what it heard, mono at 16 kHz.
    ///
    /// # Errors
    ///
    /// [`DictationError::Capture`] when capture stopped on its own.
    pub(crate) fn finish(mut self) -> Result<Vec<f32>, DictationError> {
        let _gone = self.commands.send(Command::Stop);
        if let Some(thread) = self.thread.take() {
            // The loop quits within one iteration; every buffer it took in
            // is in `recorded` once it has.
            let _ = thread.join();
        }
        let mut recorded = self.shared.recorded();
        if let Some(reason) = recorded.failed.take() {
            return Err(DictationError::Capture(reason));
        }
        let samples = std::mem::take(&mut recorded.samples);
        Ok(resample(&samples, recorded.rate, WHISPER_RATE))
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        let _gone = self.commands.send(Command::Stop);
        drop(self.thread.take());
    }
}

/// What the capture thread tells [`Capture::start`]: audio flows, or why
/// it won't.
type Ready = SyncSender<Result<(), DictationError>>;

/// The thread's body: connects a stream named for `app` that records into
/// `shared`, tells `ready` how that went, then runs the loop until `receiver`
/// brings [`Command::Stop`].
///
/// The stop is recorded before the stream disconnects, whose state change it
/// expects.
fn run(shared: &Arc<Shared>, app: &str, receiver: pw::channel::Receiver<Command>, ready: &Ready) {
    pw::init();
    let connected = pw::main_loop::MainLoopRc::new(None).and_then(|main_loop| {
        let context = pw::context::ContextRc::new(&main_loop, None)?;
        let core = context.connect_rc(None)?;
        Ok((main_loop, context, core))
    });
    let (main_loop, _context, core) = match connected {
        Ok(connected) => connected,
        Err(error) => {
            let _ = ready.try_send(Err(DictationError::AudioServer(error.to_string())));
            return;
        }
    };
    let stream = match connect(&core, app, shared, ready.clone()) {
        Ok(stream) => stream,
        Err(error) => {
            let _ = ready.try_send(Err(DictationError::AudioServer(error)));
            return;
        }
    };
    let quit = main_loop.downgrade();
    let on_stop = Arc::clone(shared);
    let _commands = receiver.attach(main_loop.loop_(), move |command| match command {
        Command::Stop => {
            on_stop.recorded().stop();
            if let Some(main_loop) = quit.upgrade() {
                main_loop.quit();
            }
        }
    });
    main_loop.run();
    let _disconnected = stream.stream.disconnect();
}

/// The stream, and the listener that has to live as long as it.
struct Connected {
    stream: StreamRc,
    _listener: pw::stream::StreamListener<()>,
}

/// What the desktop's mixer and microphone indicator call a recording for
/// `app`: the app's name, and a node name of its own.
fn stream_properties(app: &str) -> pw::properties::PropertiesBox {
    pw::properties::properties! {
        *pw::keys::MEDIA_TYPE => "Audio",
        *pw::keys::MEDIA_CATEGORY => "Capture",
        *pw::keys::MEDIA_ROLE => "Communication",
        *pw::keys::APP_NAME => app,
        *pw::keys::NODE_NAME => format!("{}-dictation", app.to_ascii_lowercase()),
    }
}

/// Connects a capture stream on `core`, named for `app`, to the default
/// source. It keeps what it hears in `shared` and tells `ready` once it
/// streams.
///
/// Winding the stream down on a stop reports `Unconnected` (and may report an
/// error) from inside `disconnect`, so state changes after a stop are ignored.
///
/// # Errors
///
/// The reason `PipeWire` gave when the stream can't be made or connected.
fn connect(
    core: &pw::core::CoreRc,
    app: &str,
    shared: &Arc<Shared>,
    ready: Ready,
) -> Result<Connected, String> {
    let stream = StreamRc::new(core.clone(), "Dictation", stream_properties(app))
        .map_err(|error| error.to_string())?;
    let on_state = Arc::clone(shared);
    let on_format = Arc::clone(shared);
    let on_audio = Arc::clone(shared);
    let mut ready = Some(ready);
    let listener = stream
        .add_local_listener_with_user_data(())
        .state_changed(move |_, (), _, new| match new {
            _ if on_state.recorded().stopping => {}
            StreamState::Streaming => {
                if let Some(ready) = ready.take() {
                    let _ = ready.try_send(Ok(()));
                }
            }
            StreamState::Error(error) => {
                let reason = format!("PipeWire reported an error: {error}");
                if let Some(ready) = ready.take() {
                    let _ = ready.try_send(Err(DictationError::AudioServer(error)));
                }
                on_state.recorded().fail(reason);
            }
            StreamState::Unconnected => on_state.recorded().disconnected(),
            StreamState::Connecting | StreamState::Paused => {}
        })
        .param_changed(move |_, (), id, param| {
            if id != ParamType::Format.as_raw() {
                return;
            }
            let Some(param) = param else {
                return;
            };
            match negotiated(param) {
                Ok((rate, channels)) => on_format.recorded().negotiated(rate, channels),
                Err(reason) => on_format.recorded().fail(reason),
            }
        })
        .process(move |stream, ()| {
            let Some(mut buffer) = stream.dequeue_buffer() else {
                return;
            };
            let Some(data) = buffer.datas_mut().first_mut() else {
                return;
            };
            let chunk = data.chunk();
            let (Ok(offset), Ok(size)) = (
                usize::try_from(chunk.offset()),
                usize::try_from(chunk.size()),
            ) else {
                return;
            };
            let Some(bytes) = data
                .data()
                .and_then(|bytes| bytes.get(offset..offset.checked_add(size)?))
            else {
                return;
            };
            if let Some(level) = on_audio.recorded().take_in(bytes) {
                on_audio.level.store(level.to_bits(), Ordering::Relaxed);
            }
        })
        .register()
        .map_err(|error| error.to_string())?;

    let format = format_pod()?;
    let mut params = [Pod::from_bytes(&format)
        .ok_or_else(|| "couldn't describe the recording format".to_owned())?];
    stream
        .connect(
            Direction::Input,
            None,
            StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS,
            &mut params,
        )
        .map_err(|error| error.to_string())?;
    Ok(Connected {
        stream,
        _listener: listener,
    })
}

/// The rate and channel count the stream settled on.
fn negotiated(param: &Pod) -> Result<(u32, u32), String> {
    let (media_type, media_subtype) = spa::param::format_utils::parse_format(param)
        .map_err(|error| format!("the microphone sent a format Concierge can't read: {error}"))?;
    if media_type != MediaType::Audio || media_subtype != MediaSubtype::Raw {
        return Err("the microphone doesn't send raw audio".to_owned());
    }
    let mut info = AudioInfoRaw::new();
    info.parse(param)
        .map_err(|error| format!("the microphone sent a format Concierge can't read: {error}"))?;
    if info.format() != AudioFormat::F32LE {
        return Err(format!(
            "the microphone sends {:?}, which Concierge can't read",
            info.format()
        ));
    }
    if info.rate() == 0 {
        return Err("the microphone didn't say its sample rate".to_owned());
    }
    Ok((info.rate(), info.channels()))
}

/// The `EnumFormat` the stream offers, serialized: mono 32-bit float at
/// Whisper's rate, which `PipeWire` converts any microphone to.
fn format_pod() -> Result<Vec<u8>, String> {
    let mut info = AudioInfoRaw::new();
    info.set_format(AudioFormat::F32LE);
    info.set_rate(WHISPER_RATE);
    info.set_channels(1);
    let object = Object {
        type_: SpaTypes::ObjectParamFormat.as_raw(),
        id: ParamType::EnumFormat.as_raw(),
        properties: info.into(),
    };
    PodSerializer::serialize(Cursor::new(Vec::new()), &Value::Object(object))
        .map(|(bytes, _)| bytes.into_inner())
        .map_err(|error| format!("couldn't describe the recording format: {error:?}"))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use pipewire::spa::pod::Pod;

    use super::{Recorded, format_pod, negotiated, pw, stream_properties};

    fn bytes(samples: &[f32]) -> Vec<u8> {
        samples
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect()
    }

    #[test]
    fn audio_before_the_format_is_dropped() {
        let mut recorded = Recorded::new(Duration::from_secs(1));
        assert_eq!(recorded.take_in(&bytes(&[0.5])), None);
        assert_eq!(recorded.samples, Vec::<f32>::new());
    }

    #[test]
    fn audio_is_kept_mono_and_the_meter_moves() {
        let mut recorded = Recorded::new(Duration::from_secs(1));
        recorded.negotiated(16_000, 2);
        let level = recorded.take_in(&bytes(&[0.5, 0.5, -0.5, -0.5])).unwrap();
        assert_eq!(recorded.samples, [0.5, -0.5]);
        assert!(level > 0.8, "{level}");
    }

    #[test]
    fn the_recording_stops_growing_at_its_limit() {
        let mut recorded = Recorded::new(Duration::from_millis(1));
        recorded.negotiated(16_000, 1);
        recorded.take_in(&bytes(&[0.1; 10]));
        assert_eq!(recorded.samples.len(), 10);
        assert!(!recorded.full);

        recorded.take_in(&bytes(&[0.1; 10]));
        assert_eq!(recorded.samples.len(), 16, "1 ms at 16 kHz");
        assert!(recorded.full);
        assert_eq!(recorded.elapsed(), Duration::from_millis(1));
    }

    #[test]
    fn elapsed_time_follows_the_audio_kept() {
        let mut recorded = Recorded::new(Duration::from_secs(1));
        assert_eq!(recorded.elapsed(), Duration::ZERO);
        recorded.negotiated(16_000, 1);
        recorded.take_in(&bytes(&vec![0.0; 8_000]));
        assert_eq!(recorded.elapsed(), Duration::from_millis(500));
    }

    #[test]
    fn a_rate_change_mid_recording_fails_it() {
        let mut recorded = Recorded::new(Duration::from_secs(1));
        recorded.negotiated(16_000, 1);
        recorded.take_in(&bytes(&[0.1; 4]));
        recorded.negotiated(48_000, 1);
        assert!(recorded.failed.is_some());
        recorded.take_in(&bytes(&[0.1; 4]));
        assert_eq!(recorded.samples.len(), 4, "nothing kept after the failure");
    }

    #[test]
    fn the_stream_going_away_fails_the_recording() {
        let mut recorded = Recorded::new(Duration::from_secs(1));
        recorded.disconnected();
        assert_eq!(
            recorded.failed.as_deref(),
            Some("the microphone was disconnected")
        );
    }

    #[test]
    fn the_stream_going_away_after_a_stop_is_not_a_failure() {
        let mut recorded = Recorded::new(Duration::from_secs(1));
        recorded.stop();
        recorded.disconnected();
        assert_eq!(recorded.failed, None);
    }

    #[test]
    fn the_offered_format_is_mono_float_at_whispers_rate() {
        let bytes = format_pod().unwrap();
        let pod = Pod::from_bytes(&bytes).unwrap();
        // The offer parses as a format: the same shape the server answers.
        assert_eq!(negotiated(pod), Ok((16_000, 1)));
    }

    #[test]
    fn the_stream_is_named_after_the_app_that_records() {
        let properties = stream_properties("Ensemblr");
        assert_eq!(properties.get(*pw::keys::APP_NAME), Some("Ensemblr"));
        assert_eq!(
            properties.get(*pw::keys::NODE_NAME),
            Some("ensemblr-dictation")
        );
    }
}
