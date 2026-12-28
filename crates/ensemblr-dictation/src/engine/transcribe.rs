//! Speech to text with transcribe.cpp, on the CPU. The model loads once, on
//! first use, and every transcription after reuses it.

use std::fmt;
use std::fs::File;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Once, PoisonError};
use std::thread;

use ensemblr_base::SpeechModelId;
use transcribe_cpp::{
    Backend, Error, ModelOptions, RunOptions, SessionOptions, TimestampKind, Transcript,
    TranscriptStyle,
};

use super::audio::{WHISPER_RATE, is_silent};
use super::download::hashes_to;
use crate::{DictationError, Model};

/// The language the Whisper model is trained on.
const WHISPER_LANGUAGE: &str = "en";

/// Whisper's one-second floor: shorter recordings are padded with silence to
/// a little more than that, for either model.
const MIN_SAMPLES: usize = WHISPER_RATE as usize * 105 / 100;

/// The most threads a transcription takes. More adds little for either
/// model and leaves the UI's own threads less room.
const MAX_THREADS: usize = 8;

/// The model at `path`, loaded on first use.
pub(crate) struct Transcriber {
    path: PathBuf,
    /// The pinned model the file should hold.
    model: Model,
    loaded: Mutex<Option<Arc<transcribe_cpp::Model>>>,
}

impl fmt::Debug for Transcriber {
    /// Writes the model's path to `f`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Transcriber")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl Transcriber {
    /// A transcriber for the file at `path`, which should hold `model`.
    pub(crate) fn new(path: PathBuf, model: Model) -> Self {
        Self {
            path,
            model,
            loaded: Mutex::new(None),
        }
    }

    /// Loads the model, if it isn't yet.
    ///
    /// # Errors
    ///
    /// [`Self::loaded`]'s.
    pub(crate) fn load(&self) -> Result<(), DictationError> {
        self.loaded().map(drop)
    }

    /// Forgets the loaded model; the next use loads it again.
    pub(crate) fn unload(&self) {
        *self.loaded.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// The loaded model, loading it first if need be. Holds the lock while
    /// it loads, so two callers never load it twice.
    ///
    /// # Errors
    ///
    /// [`DictationError::ModelMissing`] without the file, and
    /// [`DictationError::ModelUnreadable`] when it isn't the pinned model or
    /// transcribe.cpp refuses it.
    fn loaded(&self) -> Result<Arc<transcribe_cpp::Model>, DictationError> {
        let mut loaded = self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(model) = loaded.as_ref() {
            return Ok(Arc::clone(model));
        }
        if !self.path.is_file() {
            return Err(DictationError::ModelMissing);
        }
        // shortcut: the whole file is hashed before every load, about a
        // second for the 503 MB model; cache by mtime if that shows.
        self.check_intact()?;
        silence_logging();
        let options = ModelOptions {
            backend: Backend::Cpu,
            ..ModelOptions::default()
        };
        let model = transcribe_cpp::Model::load_with(&self.path, &options).map_err(|_| {
            DictationError::ModelUnreadable {
                path: self.path.clone(),
            }
        })?;
        let model = Arc::new(model);
        *loaded = Some(Arc::clone(&model));
        Ok(model)
    }

    /// [`DictationError::ModelUnreadable`] unless the file at `path` has
    /// the model's checksum.
    fn check_intact(&self) -> Result<(), DictationError> {
        let intact = File::open(&self.path)
            .and_then(|mut file| hashes_to(&mut file, self.model.sha256))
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
    ///
    /// # Errors
    ///
    /// [`DictationError::NothingHeard`] for silence,
    /// [`DictationError::Transcription`], and [`Self::loaded`]'s.
    pub(crate) fn transcribe(&self, audio: &[f32]) -> Result<String, DictationError> {
        if is_silent(audio, WHISPER_RATE) {
            return Err(DictationError::NothingHeard);
        }
        let model = self.loaded()?;
        let failed = |error: Error| DictationError::Transcription(error.to_string());
        let session_options = SessionOptions {
            n_threads: threads(),
            ..SessionOptions::default()
        };
        let mut session = model.session_with(&session_options).map_err(failed)?;
        let padded;
        let audio = if audio.len() < MIN_SAMPLES {
            padded = pad(audio);
            &padded
        } else {
            audio
        };
        let transcript = session
            .run(audio, &run_options(self.model.id))
            .or_else(|error| cut_off(&error).ok_or_else(|| failed(error)))?;
        let text = words(&transcript);
        if text.is_empty() {
            return Err(DictationError::NothingHeard);
        }
        Ok(text)
    }
}

/// Sends transcribe.cpp's and GGML's own logging nowhere, instead of stderr,
/// once for the process.
fn silence_logging() {
    static SILENCED: Once = Once::new();
    SILENCED.call_once(transcribe_cpp::disable_logging);
}

/// What a decode that stopped early had written by then, from its `error`:
/// output that was truncated or began to repeat. `None` for any other error.
fn cut_off(error: &Error) -> Option<Transcript> {
    match error {
        Error::OutputTruncated { .. } | Error::OutputRepetition { .. } => error.partial().cloned(),
        _ => None,
    }
}

/// How to run the model `id` names: Whisper in English with segment
/// timestamps, Cohere detecting the language, leaving out fillers and false
/// starts, without timestamps.
///
/// Whisper needs them for anything past its 30-second window: transcribe.cpp
/// moves to the next window at the last segment it timed, and without
/// timestamps moves a whole window on from wherever the decode stopped,
/// losing most of a long recording.
fn run_options(id: SpeechModelId) -> RunOptions {
    let (language, transcript_style, timestamps) = match id {
        SpeechModelId::CohereTranscribe2Nano => (None, TranscriptStyle::Clean, TimestampKind::None),
        SpeechModelId::WhisperBaseEn => (
            Some(WHISPER_LANGUAGE.to_owned()),
            TranscriptStyle::default(),
            TimestampKind::Segment,
        ),
    };
    RunOptions {
        language,
        transcript_style,
        timestamps,
        ..RunOptions::default()
    }
}

/// The text of `transcript`, cleaned segment by segment, or as a whole when
/// it has no segments.
fn words(transcript: &Transcript) -> String {
    if transcript.segments.is_empty() {
        clean([transcript.text.as_str()].into_iter())
    } else {
        clean(
            transcript
                .segments
                .iter()
                .map(|segment| segment.text.as_str()),
        )
    }
}

/// `audio` with silence after it, up to [`MIN_SAMPLES`].
fn pad(audio: &[f32]) -> Vec<f32> {
    let mut padded = audio.to_vec();
    padded.resize(MIN_SAMPLES, 0.0);
    padded
}

/// How many threads to transcribe on: the machine's, up to
/// [`MAX_THREADS`].
fn threads() -> i32 {
    let threads = thread::available_parallelism().map_or(4, usize::from);
    i32::try_from(threads.min(MAX_THREADS)).unwrap_or(4)
}

/// The model's segments as one line of text: each trimmed, joined by single
/// spaces, without the annotations Whisper writes for what isn't speech, such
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
///
/// With timestamps off a segment can be the whole text, so speech between two
/// annotations must not count: the closing mark may appear only at the end.
fn is_annotation(segment: &str) -> bool {
    [('[', ']'), ('(', ')'), ('*', '*')]
        .iter()
        .any(|&(open, close)| {
            segment
                .strip_prefix(open)
                .and_then(|rest| rest.strip_suffix(close))
                .is_some_and(|inside| !inside.contains(close))
        })
}

#[cfg(test)]
mod tests {
    use ensemblr_base::SpeechModelId;
    use transcribe_cpp::{TimestampKind, TranscriptStyle};

    use super::{MIN_SAMPLES, Transcriber, clean, pad, run_options, threads};
    use crate::{DictationError, Model};

    /// A checksum no test file has.
    const ANY_SHA: &str = "0000000000000000000000000000000000000000000000000000000000000000";
    const NOT_A_MODEL: &[u8] = b"not a ggml model";
    const NOT_A_MODEL_SHA: &str =
        "42d8e0bba51cb96afc95b321ab02844a1c4ee140c4bff13ce50c7d1d9cc450f3";

    /// A transcriber for `path` expecting a file with the checksum `sha256`.
    fn transcriber(path: std::path::PathBuf, sha256: &'static str) -> Transcriber {
        let model = Model {
            sha256,
            ..Model::of(SpeechModelId::default())
        };
        Transcriber::new(path, model)
    }

    #[test]
    fn cohere_detects_the_language_and_whisper_is_told_english() {
        let cohere = run_options(SpeechModelId::CohereTranscribe2Nano);
        assert_eq!(cohere.language, None);
        assert_eq!(cohere.transcript_style, TranscriptStyle::Clean);
        assert_eq!(cohere.timestamps, TimestampKind::None);
        let whisper = run_options(SpeechModelId::WhisperBaseEn);
        assert_eq!(whisper.language.as_deref(), Some("en"));
        assert_eq!(
            whisper.timestamps,
            TimestampKind::Segment,
            "long recordings are lost without them"
        );
    }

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
    fn speech_between_two_annotations_is_kept() {
        for said in [
            "[music] send the report [music]",
            "(today) or (tomorrow)",
            "*one* more *time*",
        ] {
            assert_eq!(clean([said].into_iter()), said);
        }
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
        let refused = transcriber("/nonexistent/model.bin".into(), ANY_SHA);
        assert!(matches!(
            refused.transcribe(&vec![0.0; 16_000]),
            Err(DictationError::NothingHeard)
        ));
    }

    #[test]
    fn speech_without_a_model_asks_for_the_model() {
        let refused = transcriber("/nonexistent/model.bin".into(), ANY_SHA);
        assert!(matches!(
            refused.transcribe(&vec![0.3; 16_000]),
            Err(DictationError::ModelMissing)
        ));
    }

    #[test]
    fn a_file_that_is_not_a_model_is_unreadable() {
        // The checksum matches, so transcribe.cpp itself refuses the file.
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("model.bin");
        std::fs::write(&path, NOT_A_MODEL).unwrap();
        let refused = transcriber(path, NOT_A_MODEL_SHA);
        assert!(refused.check_intact().is_ok());
        assert!(matches!(
            refused.load(),
            Err(DictationError::ModelUnreadable { .. })
        ));
    }

    #[test]
    fn a_model_with_the_wrong_checksum_is_unreadable_before_it_loads() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("model.bin");
        std::fs::write(&path, NOT_A_MODEL).unwrap();
        let refused = transcriber(path, ANY_SHA);
        assert!(matches!(
            refused.check_intact(),
            Err(DictationError::ModelUnreadable { .. })
        ));
        assert!(matches!(
            refused.load(),
            Err(DictationError::ModelUnreadable { .. })
        ));
    }
}
