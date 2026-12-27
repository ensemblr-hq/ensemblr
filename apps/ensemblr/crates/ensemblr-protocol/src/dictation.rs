//! Dictation (ADR 0142, 0289): the app records the microphone and the
//! daemon keeps the speech models, downloads them and transcribes what the
//! app recorded with the one the dictation began on, on this Machine. Rides [`crate::Request::Dictation`]
//! (`{"type":"dictation","dictation":"status"}`), answered with
//! [`crate::Response::Dictation`] or [`crate::Response::Transcribed`].

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};

pub use ensemblr_base::SpeechModelId;

/// The rate of the audio [`DictationRequest::Transcribe`] carries, the one
/// both speech models read.
pub const AUDIO_RATE: u32 = 16_000;

/// A request about dictation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "dictation", rename_all = "snake_case")]
pub enum DictationRequest {
    /// Where the speech models are → `Dictation`.
    Status,
    /// Starts downloading `model`, or resumes a download of it that
    /// stopped, unless one of it runs → `Dictation`.
    Download {
        /// The model to download.
        model: SpeechModelId,
    },
    /// Stops the download of `model`; what arrived is kept for the next →
    /// `Dictation`.
    CancelDownload {
        /// The model whose download stops.
        model: SpeechModelId,
    },
    /// Deletes `model` from this Machine → `Dictation`.
    Remove {
        /// The model to delete.
        model: SpeechModelId,
    },
    /// Loads `model` into memory ahead of a transcription, as a recording
    /// starts → `Done`. A failure shows when it transcribes.
    Prepare {
        /// The model the dictation began on.
        model: SpeechModelId,
    },
    /// What `audio` says, as `model` hears it → `Transcribed`.
    Transcribe {
        /// The model the dictation began on, which the setting may no longer
        /// name.
        model: SpeechModelId,
        /// One recording, mono at [`AUDIO_RATE`], as [`encode_audio`]
        /// writes it.
        audio: String,
    },
}

/// Where dictation stands on this Machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DictationStatus {
    /// The model `app.dictation.speechModel` names, which a new dictation
    /// begins on.
    pub selected: SpeechModelId,
    /// Every model, in [`SpeechModelId::ALL`]'s order.
    pub models: [ModelStatus; SpeechModelId::ALL.len()],
}

impl DictationStatus {
    /// Where `model` stands.
    #[must_use]
    pub fn of(&self, model: SpeechModelId) -> ModelStatus {
        let [first, second] = self.models;
        if first.id == model { first } else { second }
    }

    /// Where the selected model stands.
    #[must_use]
    pub fn selected(&self) -> ModelStatus {
        self.of(self.selected)
    }
}

/// Where one speech model stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelStatus {
    /// Which model.
    pub id: SpeechModelId,
    /// Where it is, written beside `id` as `state` and its fields.
    #[serde(flatten)]
    pub state: SpeechModel,
    /// Its whole size, in bytes.
    pub size: u64,
}

/// Where the speech model is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SpeechModel {
    /// Dictation can't run on this Machine.
    Unavailable {
        /// Why.
        why: DictationProblem,
    },
    /// Not downloaded.
    Missing,
    /// A download stopped part way; the next resumes it.
    Partial {
        /// Bytes kept.
        downloaded: u64,
    },
    /// Downloading now.
    Downloading {
        /// Bytes on disk.
        downloaded: u64,
    },
    /// The last download failed; the next resumes from `downloaded`.
    Failed {
        /// Why.
        problem: DictationProblem,
        /// Bytes kept.
        downloaded: u64,
    },
    /// On disk and checked: dictation can transcribe.
    Ready,
}

/// What went wrong with dictation, as a code (ADR 0115).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
pub enum DictationProblem {
    /// Dictation runs on Linux and macOS only.
    #[error("dictation isn't available on this platform")]
    Unsupported,
    /// The processor lacks AVX2, FMA or F16C.
    #[error("dictation needs a processor with AVX2")]
    UnsupportedProcessor,
    /// The speech model isn't downloaded.
    #[error("the speech model isn't downloaded")]
    ModelMissing,
    /// The speech model is on disk but can't be loaded.
    #[error("the speech model couldn't be loaded")]
    ModelUnreadable,
    /// The download failed on the way; the part is kept.
    #[error("the speech model couldn't be downloaded")]
    Network,
    /// What arrived isn't the pinned model, and was deleted.
    #[error("the downloaded speech model was damaged")]
    Damaged,
    /// The model's folder couldn't be read or written.
    #[error("the speech model's folder couldn't be used")]
    Storage,
    /// transcribe.cpp failed on the recording.
    #[error("the recording couldn't be transcribed")]
    Transcription,
    /// The recording was silent, or held no words.
    #[error("nothing was heard")]
    NothingHeard,
    /// The recording sent isn't audio [`decode_audio`] reads.
    #[error("the recording is malformed")]
    BadAudio,
}

/// `samples`, mono at [`AUDIO_RATE`], for [`DictationRequest::Transcribe`]:
/// 16-bit little-endian PCM in base64, so five minutes stay under the
/// frame limit.
#[must_use]
pub fn encode_audio(samples: &[f32]) -> String {
    let bytes: Vec<u8> = samples
        .iter()
        .flat_map(|sample| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "clamped to i16's range first"
            )]
            let pcm = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16;
            pcm.to_le_bytes()
        })
        .collect();
    STANDARD.encode(bytes)
}

/// The samples [`encode_audio`] wrote; `None` for anything else.
#[must_use]
pub fn decode_audio(audio: &str) -> Option<Vec<f32>> {
    let bytes = STANDARD.decode(audio).ok()?;
    let (pairs, rest) = bytes.as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    Some(
        pairs
            .iter()
            .map(|pair| f32::from(i16::from_le_bytes(*pair)) / f32::from(i16::MAX))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        DictationProblem, DictationRequest, DictationStatus, ModelStatus, SpeechModel,
        SpeechModelId, decode_audio, encode_audio,
    };
    use crate::{Failure, Request, Response};

    #[test]
    fn dictation_requests_and_answers_are_written_as_words() {
        let request: Request =
            serde_json::from_value(json!({ "type": "dictation", "dictation": "status" })).unwrap();
        assert_eq!(request, Request::Dictation(DictationRequest::Status));
        let request: Request = serde_json::from_value(
            json!({ "type": "dictation", "dictation": "download", "model": "whisper-base-en" }),
        )
        .unwrap();
        assert_eq!(
            request,
            Request::Dictation(DictationRequest::Download {
                model: SpeechModelId::WhisperBaseEn
            })
        );
        let status = Response::Dictation {
            status: DictationStatus {
                selected: SpeechModelId::CohereTranscribe2Nano,
                models: [
                    ModelStatus {
                        id: SpeechModelId::CohereTranscribe2Nano,
                        state: SpeechModel::Failed {
                            problem: DictationProblem::Network,
                            downloaded: 12,
                        },
                        size: 81,
                    },
                    ModelStatus {
                        id: SpeechModelId::WhisperBaseEn,
                        state: SpeechModel::Ready,
                        size: 7,
                    },
                ],
            },
        };
        let written = serde_json::to_value(&status).unwrap();
        assert_eq!(
            written,
            json!({ "type": "dictation", "status": {
                "selected": "cohere-transcribe-2-nano",
                "models": [
                    { "id": "cohere-transcribe-2-nano", "state": "failed",
                      "problem": "network", "downloaded": 12, "size": 81 },
                    { "id": "whisper-base-en", "state": "ready", "size": 7 },
                ],
            } })
        );
        assert_eq!(serde_json::from_value::<Response>(written).unwrap(), status);
        let failure = Failure::Dictation {
            problem: DictationProblem::NothingHeard,
        };
        let written = serde_json::to_string(&failure).unwrap();
        assert_eq!(serde_json::from_str::<Failure>(&written).unwrap(), failure);
    }

    #[test]
    fn audio_survives_the_wire_within_a_sixteen_bit_step() {
        let samples = [0.0, 0.5, -0.5, 1.0, -1.0, 2.0];
        let decoded = decode_audio(&encode_audio(&samples)).unwrap();
        let expected = [0.0, 0.5, -0.5, 1.0, -1.0, 1.0];
        for (got, want) in decoded.iter().zip(expected) {
            assert!((got - want).abs() < 1.0 / 16_000.0, "{got} vs {want}");
        }
        assert_eq!(decoded.len(), samples.len());
    }

    #[test]
    fn five_minutes_of_audio_fit_in_one_frame() {
        let five_minutes = vec![0.25; 16_000 * 300];
        let request = Request::Dictation(DictationRequest::Transcribe {
            model: SpeechModelId::CohereTranscribe2Nano,
            audio: encode_audio(&five_minutes),
        });
        let length = serde_json::to_vec(&request).unwrap().len();
        assert!(length < crate::frame::MAX_FRAME as usize, "{length}");
    }

    #[test]
    fn anything_but_encoded_audio_is_refused() {
        assert_eq!(decode_audio("not base64!"), None);
        assert_eq!(decode_audio("AA=="), None, "an odd byte count");
    }
}
