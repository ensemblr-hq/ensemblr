//! The microphone on macOS, through Core Audio with `cpal` (ADR 0142): a
//! thread of its own holds one input stream on the default input device,
//! which `cpal` doesn't let leave the thread that built it, and keeps what
//! it hears in memory.
//!
//! Core Audio delivers the device's own rate and channels, usually 48 kHz.
//! The capture mixes down to mono as it goes and [`Capture::finish`]
//! resamples to the 16 kHz Whisper reads.

use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use cpal::traits::{DeviceTrait as _, HostTrait as _, StreamTrait as _};
use cpal::{ErrorKind, SampleFormat, StreamConfig};

use crate::DictationError;
use crate::engine::audio::{WHISPER_RATE, append_mono_samples, note_failure, resample};
use crate::engine::level::Meter;

/// How long [`Capture::start`] waits for the first audio. A device that
/// sends none means there is no microphone to record from.
const START: Duration = Duration::from_secs(3);

/// What the recording holds so far, shared with the stream's callback.
#[derive(Debug)]
struct Recorded {
    /// Mono samples at `rate`.
    samples: Vec<f32>,
    rate: u32,
    channels: usize,
    /// The most samples kept.
    capacity: usize,
    /// Whether samples were dropped at the limit.
    full: bool,
    /// Why capture stopped on its own, if it did.
    failed: Option<String>,
    meter: Meter,
    /// Whether any audio arrived yet.
    heard: bool,
}

impl Recorded {
    fn new(rate: u32, channels: usize, limit: Duration) -> Self {
        let capacity = u128::from(rate) * limit.as_millis() / 1000;
        Self {
            samples: Vec::new(),
            rate,
            channels: channels.max(1),
            capacity: usize::try_from(capacity).unwrap_or(usize::MAX),
            full: false,
            failed: None,
            meter: Meter::default(),
            heard: false,
        }
    }

    /// Takes in one buffer of interleaved samples and returns the meter's
    /// new reading.
    fn take_in(&mut self, interleaved: &[f32]) -> f32 {
        self.heard = true;
        let mut mono = Vec::new();
        append_mono_samples(interleaved, self.channels, &mut mono);
        let level = self.meter.update(&mono);
        let room = self.capacity.saturating_sub(self.samples.len());
        if mono.len() > room {
            self.full = true;
        }
        self.samples.extend(mono.iter().take(room));
        level
    }

    /// Takes in what `cpal` reported about the running stream, through its
    /// error callback.
    ///
    /// An overload, a move to another default device and refused real-time
    /// scheduling leave the stream running, so the take goes on. Anything
    /// else ends it.
    fn stream_error(&mut self, error: &cpal::Error) {
        if !matches!(
            error.kind(),
            ErrorKind::Xrun | ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied
        ) {
            self.fail(error.to_string());
        }
    }

    fn fail(&mut self, reason: String) {
        note_failure(&mut self.failed, &mut self.full, reason);
        self.capacity = 0;
    }

    fn elapsed(&self) -> Duration {
        let micros = u128::try_from(self.samples.len()).unwrap_or(u128::MAX) * 1_000_000
            / u128::from(self.rate.max(1));
        Duration::from_micros(u64::try_from(micros).unwrap_or(u64::MAX))
    }
}

/// What both sides of the capture share.
#[derive(Debug)]
struct Shared {
    recorded: Mutex<Option<Recorded>>,
    /// The meter's reading as `f32` bits, so polling it never waits on the
    /// lock the callback takes.
    level: AtomicU32,
}

impl Shared {
    fn recorded(&self) -> MutexGuard<'_, Option<Recorded>> {
        self.recorded.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A recording from the default input device. Dropping it stops the
/// stream's thread without waiting for it.
pub(crate) struct Capture {
    stop: Option<SyncSender<()>>,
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
    /// audio flows. `_app` is unused: macOS names a recorder by its process.
    ///
    /// # Errors
    ///
    /// [`DictationError::NoMicrophone`] when there is no input device or it
    /// sends nothing within [`START`], [`DictationError::Capture`] when the
    /// stream can't be opened.
    pub(crate) fn start(_app: &'static str, limit: Duration) -> Result<Self, DictationError> {
        let shared = Arc::new(Shared {
            recorded: Mutex::new(None),
            level: AtomicU32::new(0),
        });
        let (stop, stopped) = mpsc::sync_channel(1);
        let (ready, opened) = mpsc::sync_channel(1);
        let for_thread = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("dictation-capture".to_owned())
            .spawn(move || run(&for_thread, limit, &ready, &stopped))
            .map_err(|error| DictationError::Capture(error.to_string()))?;
        let capture = Self {
            stop: Some(stop),
            thread: Some(thread),
            shared,
        };
        match opened.recv_timeout(START) {
            Ok(Ok(())) => {}
            Ok(Err(error)) => return Err(error),
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                return Err(DictationError::NoMicrophone);
            }
        }
        capture.wait_for_audio()?;
        Ok(capture)
    }

    /// Waits up to [`START`] for the first buffer.
    fn wait_for_audio(&self) -> Result<(), DictationError> {
        let step = Duration::from_millis(10);
        let mut waited = Duration::ZERO;
        while waited < START {
            if let Some(recorded) = self.shared.recorded().as_ref() {
                if let Some(reason) = &recorded.failed {
                    return Err(DictationError::Capture(reason.clone()));
                }
                if recorded.heard {
                    return Ok(());
                }
            }
            thread::sleep(step);
            waited += step;
        }
        Err(DictationError::NoMicrophone)
    }

    pub(crate) fn level(&self) -> f32 {
        f32::from_bits(self.shared.level.load(Ordering::Relaxed))
    }

    pub(crate) fn elapsed(&self) -> Duration {
        self.shared
            .recorded()
            .as_ref()
            .map_or(Duration::ZERO, Recorded::elapsed)
    }

    pub(crate) fn reached_limit(&self) -> bool {
        self.shared.recorded().as_ref().is_some_and(|r| r.full)
    }

    /// Stops recording and returns what it heard, mono at 16 kHz.
    ///
    /// # Errors
    ///
    /// [`DictationError::Capture`] when capture stopped on its own.
    pub(crate) fn finish(mut self) -> Result<Vec<f32>, DictationError> {
        self.halt();
        let Some(recorded) = self.shared.recorded().take() else {
            return Ok(Vec::new());
        };
        if let Some(reason) = recorded.failed {
            return Err(DictationError::Capture(reason));
        }
        Ok(resample(&recorded.samples, recorded.rate, WHISPER_RATE))
    }

    /// Stops the stream and waits for its thread.
    fn halt(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _gone = stop.try_send(());
        }
        if let Some(thread) = self.thread.take() {
            let _ended = thread.join();
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        // Stop without waiting: the thread drops the stream on its own.
        if let Some(stop) = self.stop.take() {
            let _gone = stop.try_send(());
        }
    }
}

/// The capture thread: opens the stream, says whether it did, and keeps it
/// until it's told to stop or [`Capture`] goes away.
fn run(
    shared: &Arc<Shared>,
    limit: Duration,
    ready: &SyncSender<Result<(), DictationError>>,
    stopped: &Receiver<()>,
) {
    match open(shared, limit) {
        Ok(stream) => {
            let _told = ready.send(Ok(()));
            // Either a stop or the sender's drop ends the wait.
            let _stop = stopped.recv();
            drop(stream);
        }
        Err(error) => {
            let _told = ready.send(Err(error));
        }
    }
}

/// The default input device's stream, playing, feeding `shared` and keeping
/// at most `limit` of audio.
///
/// # Errors
///
/// [`DictationError::NoMicrophone`] without a usable input device,
/// [`DictationError::Capture`] when the stream can't be opened or started.
fn open(shared: &Arc<Shared>, limit: Duration) -> Result<cpal::Stream, DictationError> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or(DictationError::NoMicrophone)?;
    let supported = device
        .default_input_config()
        .map_err(|_| DictationError::NoMicrophone)?;
    if supported.sample_format() != SampleFormat::F32 {
        return Err(DictationError::Capture(format!(
            "the microphone sends {} samples, not 32-bit float",
            supported.sample_format()
        )));
    }
    let config: StreamConfig = supported.config();
    *shared.recorded() = Some(Recorded::new(
        config.sample_rate,
        usize::from(config.channels),
        limit,
    ));
    let for_data = Arc::clone(shared);
    let for_error = Arc::clone(shared);
    let stream = device
        .build_input_stream::<f32, _, _>(
            config,
            move |data: &[f32], _| {
                if let Some(recorded) = for_data.recorded().as_mut() {
                    let level = recorded.take_in(data);
                    for_data.level.store(level.to_bits(), Ordering::Relaxed);
                }
            },
            move |error| {
                if let Some(recorded) = for_error.recorded().as_mut() {
                    recorded.stream_error(&error);
                }
            },
            None,
        )
        .map_err(|error| DictationError::Capture(error.to_string()))?;
    stream
        .play()
        .map_err(|error| DictationError::Capture(error.to_string()))?;
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use cpal::ErrorKind;

    use super::Recorded;

    #[test]
    fn a_recording_mixes_down_and_stops_keeping_at_its_limit() {
        let mut recorded = Recorded::new(4, 2, Duration::from_secs(1));
        recorded.take_in(&[0.5, 0.5, 1.0, 0.0, 0.0, 0.0]);
        assert_eq!(recorded.samples, [0.5, 0.5, 0.0]);
        assert!(!recorded.full);
        recorded.take_in(&[1.0, 1.0, 1.0, 1.0]);
        assert_eq!(recorded.samples.len(), 4);
        assert!(recorded.full);
        assert_eq!(recorded.elapsed(), Duration::from_secs(1));
    }

    #[test]
    fn a_glitch_or_a_change_of_device_keeps_the_take_going() {
        let mut recorded = Recorded::new(16_000, 1, Duration::from_secs(1));
        for kind in [
            ErrorKind::Xrun,
            ErrorKind::DeviceChanged,
            ErrorKind::RealtimeDenied,
        ] {
            recorded.stream_error(&kind.into());
        }
        recorded.take_in(&[0.5; 10]);
        assert_eq!(recorded.failed, None);
        assert_eq!(recorded.samples.len(), 10);

        recorded.stream_error(&ErrorKind::DeviceNotAvailable.into());
        assert!(recorded.failed.is_some());
    }

    #[test]
    fn a_failed_stream_keeps_nothing_more() {
        let mut recorded = Recorded::new(16_000, 1, Duration::from_secs(1));
        recorded.fail("unplugged".to_owned());
        recorded.take_in(&[0.5; 10]);
        assert_eq!(recorded.samples, [] as [f32; 0]);
        assert_eq!(recorded.failed.as_deref(), Some("unplugged"));
    }
}
