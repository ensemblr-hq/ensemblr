//! Speech to text with whisper.cpp, on the CPU. The model loads once, on
//! first use, and every transcription after reuses it.

use std::fmt;
use std::fs::File;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use super::audio::{WHISPER_RATE, is_silent};
use super::download::hashes_to;
use crate::DictationError;

/// The language the model is trained on.
const LANGUAGE: &str = "en";

/// whisper.cpp ignores input shorter than a second, so shorter recordings
/// are padded with silence to a little more than that.
const MIN_SAMPLES: usize = WHISPER_RATE as usize * 105 / 100;

/// The most threads a transcription takes. More adds little for the base
/// model and leaves the UI's own threads less room.
const MAX_THREADS: usize = 8;

/// The model at `path`, loaded on first use.
pub(crate) struct Transcriber {
    path: PathBuf,
    /// The model's SHA-256, lowercase hex, checked before every load.
    sha256: &'static str,
    context: Mutex<Option<Arc<WhisperContext>>>,
}

impl fmt::Debug for Transcriber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Transcriber")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl Transcriber {
    pub(crate) fn new(path: PathBuf, sha256: &'static str) -> Self {
        Self {
            path,
            sha256,
            context: Mutex::new(None),
        }
    }

    /// Loads the model, if it isn't yet.
    pub(crate) fn load(&self) -> Result<(), DictationError> {
        self.context().map(drop)
    }

    /// Forgets the loaded model; the next use loads it again.
    pub(crate) fn unload(&self) {
        *self.context.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// The loaded model, loading it first if need be. Holds the lock while
    /// it loads, so two callers never load it twice.
    fn context(&self) -> Result<Arc<WhisperContext>, DictationError> {
        let mut context = self.context.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(loaded) = context.as_ref() {
            return Ok(Arc::clone(loaded));
        }
        if !self.path.is_file() {
            return Err(DictationError::ModelMissing);
        }
        // The size alone makes a model Ready; a file of that size with
        // other bytes would reach whisper.cpp's C++ parser unchecked.
        self.check_intact()?;
        // Sends whisper.cpp's and GGML's own logging nowhere, instead of
        // stderr. Only the first call does anything.
        whisper_rs::install_logging_hooks();
        let parameters = WhisperContextParameters {
            use_gpu: false,
            ..WhisperContextParameters::default()
        };
        let loaded = WhisperContext::new_with_params(&self.path, parameters).map_err(|_| {
            DictationError::ModelUnreadable {
                path: self.path.clone(),
            }
        })?;
        let loaded = Arc::new(loaded);
        *context = Some(Arc::clone(&loaded));
        Ok(loaded)
    }

    /// [`DictationError::ModelUnreadable`] unless the file at `path` has
    /// the model's checksum.
    fn check_intact(&self) -> Result<(), DictationError> {
        let intact = File::open(&self.path)
            .and_then(|mut file| hashes_to(&mut file, self.sha256))
            .unwrap_or(false);
        if intact {
            Ok(())
        } else {
            Err(DictationError::ModelUnreadable {
                path: self.path.clone(),
            })
        }
    }

    /// The words in `audio`, mono at 16 kHz.
    pub(crate) fn transcribe(&self, audio: &[f32]) -> Result<String, DictationError> {
        if is_silent(audio, WHISPER_RATE) {
            return Err(DictationError::NothingHeard);
        }
        let context = self.context()?;
        let mut state = context
            .create_state()
            .map_err(|error| DictationError::Transcription(error.to_string()))?;
        let padded;
        let audio = if audio.len() < MIN_SAMPLES {
            padded = pad(audio);
            &padded
        } else {
            audio
        };
        state
            .full(params(), audio)
            .map_err(|error| DictationError::Transcription(error.to_string()))?;
        let mut segments = Vec::new();
        for segment in state.as_iter() {
            let text = segment
                .to_str_lossy()
                .map_err(|error| DictationError::Transcription(error.to_string()))?;
            segments.push(text.into_owned());
        }
        let text = clean(segments.iter().map(String::as_str));
        if text.is_empty() {
            return Err(DictationError::NothingHeard);
        }
        Ok(text)
    }
}

/// `audio` with silence after it, up to [`MIN_SAMPLES`].
fn pad(audio: &[f32]) -> Vec<f32> {
    let mut padded = audio.to_vec();
    padded.resize(MIN_SAMPLES, 0.0);
    padded
}

/// Greedy decoding in English, with no timestamps and nothing printed.
fn params() -> FullParams<'static, 'static> {
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some(LANGUAGE));
    params.set_n_threads(threads());
    params.set_no_context(true);
    params.set_no_timestamps(true);
    params.set_suppress_blank(true);
    params.set_suppress_nst(true);
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    params
}

/// How many threads to transcribe on: the machine's, up to
/// [`MAX_THREADS`].
fn threads() -> i32 {
    let threads = thread::available_parallelism().map_or(4, usize::from);
    i32::try_from(threads.min(MAX_THREADS)).unwrap_or(4)
}

/// Whisper's segments as one line of text: each trimmed, joined by single
/// spaces, without the annotations it writes for what isn't speech, such
/// as `[BLANK_AUDIO]`, `(music)` or `*laughs*`.
fn clean<'a>(segments: impl Iterator<Item = &'a str>) -> String {
    segments
        .map(str::trim)
        .filter(|segment| !segment.is_empty() && !is_annotation(segment))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether `segment` is wholly one annotation in brackets, parentheses or
/// asterisks.
fn is_annotation(segment: &str) -> bool {
    [('[', ']'), ('(', ')'), ('*', '*')]
        .iter()
        .any(|(open, close)| {
            segment.len() >= 2 && segment.starts_with(*open) && segment.ends_with(*close)
        })
}

#[cfg(test)]
mod tests {
    use super::{MIN_SAMPLES, Transcriber, clean, pad, threads};
    use crate::DictationError;

    /// A checksum no test file has.
    const ANY_SHA: &str = "0000000000000000000000000000000000000000000000000000000000000000";
    const NOT_A_MODEL: &[u8] = b"not a ggml model";
    const NOT_A_MODEL_SHA: &str =
        "42d8e0bba51cb96afc95b321ab02844a1c4ee140c4bff13ce50c7d1d9cc450f3";

    #[test]
    fn segments_are_trimmed_and_joined_by_single_spaces() {
        let text = clean([" Hello there.", "  How are you? ", ""].into_iter());
        assert_eq!(text, "Hello there. How are you?");
    }

    #[test]
    fn annotations_for_what_is_not_speech_are_dropped() {
        let text = clean(
            [
                "[BLANK_AUDIO]",
                " (music)",
                "*laughs*",
                " Send it (today) please.",
            ]
            .into_iter(),
        );
        assert_eq!(text, "Send it (today) please.");
        assert_eq!(clean(["[BLANK_AUDIO]"].into_iter()), "");
    }

    #[test]
    fn short_audio_is_padded_with_silence_to_over_a_second() {
        let padded = pad(&[0.5; 100]);
        assert_eq!(padded.len(), MIN_SAMPLES);
        assert!(
            padded[..100]
                .iter()
                .all(|sample| (sample - 0.5).abs() < f32::EPSILON)
        );
        assert!(
            padded[100..]
                .iter()
                .all(|sample| sample.abs() < f32::EPSILON)
        );
    }

    #[test]
    fn a_transcription_takes_at_least_one_thread_and_at_most_eight() {
        assert!((1..=8).contains(&threads()));
    }

    #[test]
    fn silence_is_not_sent_to_the_model() {
        // The model doesn't exist; silence is caught before it's needed.
        let transcriber = Transcriber::new("/nonexistent/model.bin".into(), ANY_SHA);
        assert!(matches!(
            transcriber.transcribe(&vec![0.0; 16_000]),
            Err(DictationError::NothingHeard)
        ));
    }

    #[test]
    fn speech_without_a_model_asks_for_the_model() {
        let transcriber = Transcriber::new("/nonexistent/model.bin".into(), ANY_SHA);
        assert!(matches!(
            transcriber.transcribe(&vec![0.3; 16_000]),
            Err(DictationError::ModelMissing)
        ));
    }

    #[test]
    fn a_file_that_is_not_a_model_is_unreadable() {
        // The checksum matches, so whisper.cpp itself refuses the file.
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("model.bin");
        std::fs::write(&path, NOT_A_MODEL).unwrap();
        let transcriber = Transcriber::new(path, NOT_A_MODEL_SHA);
        assert!(transcriber.check_intact().is_ok());
        assert!(matches!(
            transcriber.load(),
            Err(DictationError::ModelUnreadable { .. })
        ));
    }

    #[test]
    fn a_model_with_the_wrong_checksum_is_unreadable_before_it_loads() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("model.bin");
        std::fs::write(&path, NOT_A_MODEL).unwrap();
        let transcriber = Transcriber::new(path, ANY_SHA);
        assert!(matches!(
            transcriber.check_intact(),
            Err(DictationError::ModelUnreadable { .. })
        ));
        assert!(matches!(
            transcriber.load(),
            Err(DictationError::ModelUnreadable { .. })
        ));
    }
}
