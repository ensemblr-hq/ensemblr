//! The speech model dictation transcribes with (ADR 0289).

/// Which speech model turns dictation into text. With the `serde` feature it
/// is written as its [`SpeechModelId::word`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum SpeechModelId {
    /// Cohere Transcribe 2 Nano: fourteen languages, detected from the audio.
    #[default]
    #[cfg_attr(feature = "serde", serde(rename = "cohere-transcribe-2-nano"))]
    CohereTranscribe2Nano,
    /// Whisper base, English only.
    #[cfg_attr(feature = "serde", serde(rename = "whisper-base-en"))]
    WhisperBaseEn,
}

impl SpeechModelId {
    /// Every model, the default first.
    pub const ALL: [Self; 2] = [Self::CohereTranscribe2Nano, Self::WhisperBaseEn];

    /// The word config and the wire use: `cohere-transcribe-2-nano` or
    /// `whisper-base-en`.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::CohereTranscribe2Nano => "cohere-transcribe-2-nano",
            Self::WhisperBaseEn => "whisper-base-en",
        }
    }

    /// The model `word` names, or `None` for a word that names none.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|model| model.word() == word)
    }
}

#[cfg(test)]
mod tests {
    use super::SpeechModelId;

    #[test]
    fn a_speech_model_reads_back_from_its_word() {
        for model in SpeechModelId::ALL {
            assert_eq!(SpeechModelId::from_word(model.word()), Some(model));
        }
        assert_eq!(SpeechModelId::from_word("base.en"), None);
        assert_eq!(SpeechModelId::default(), SpeechModelId::ALL[0]);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn serde_writes_the_same_word() {
        for model in SpeechModelId::ALL {
            let written = serde_json::to_string(&model).unwrap();
            assert_eq!(written, format!("\"{}\"", model.word()));
        }
    }
}
