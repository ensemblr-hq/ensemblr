//! Smoke tests against the real model and this machine's microphone.
//!
//! They download the default model (503 MB, once, into the same directory the
//! app uses) and record five seconds from the default microphone, so they're
//! skipped unless `CONCIERGE_LIVE_DICTATION=1` and CI never runs them:
//! `just test-live-dictation` does. Speak while it records.
//!
//! One more test needs neither: it transcribes the 16-bit mono 16 kHz WAV
//! file `ENSEMBLR_DICTATION_WAV` names with each model found in the directory
//! `ENSEMBLR_DICTATION_MODELS`, and is skipped without the two.

use std::ops::ControlFlow;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use ensemblr_base::SpeechModelId;
use ensemblr_dictation::{Dictation, DictationError, ModelState};

/// How long the test records.
const RECORD: Duration = Duration::from_secs(5);

/// How much longer than [`RECORD`] the recording may take before the test
/// gives up on audio that stopped flowing.
const RECORD_GRACE: Duration = Duration::from_secs(10);

/// How long a test waits for another test's download of the model.
const DOWNLOAD_WAIT: Duration = Duration::from_mins(15);

fn enabled() -> bool {
    let enabled = std::env::var("CONCIERGE_LIVE_DICTATION").is_ok_and(|value| value == "1");
    if !enabled {
        eprintln!("skipped: set CONCIERGE_LIVE_DICTATION=1 or run `just test-live-dictation`");
    }
    enabled
}

/// Dictation with the default model downloaded and loaded.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, which fail on any error"
)]
fn ready() -> Dictation {
    Dictation::check_support().expect("dictation runs on this machine");
    let dictation = Dictation::from_env(SpeechModelId::default()).expect("a data directory");
    if dictation.model_state() != ModelState::Ready {
        download(&dictation).expect("the model downloads and its checksum matches");
    }
    assert_eq!(dictation.model_state(), ModelState::Ready);
    let loading = Instant::now();
    dictation
        .load_model()
        .expect("transcribe.cpp loads the model");
    eprintln!("model loaded in {:?}", loading.elapsed());
    dictation
}

/// Downloads the model. nextest runs each test in a process of its own, so
/// on a first run both tests start the download; the one that finds it
/// running waits for it, then checks what it left.
fn download(dictation: &Dictation) -> Result<(), DictationError> {
    eprintln!("downloading {}", dictation.model_path().display());
    let deadline = Instant::now() + DOWNLOAD_WAIT;
    let mut shown = 0;
    loop {
        let downloaded = dictation.download_model(|have, total| {
            let percent = have * 100 / total.max(1);
            if percent >= shown + 10 {
                shown = percent;
                eprintln!("  {percent}%");
            }
            ControlFlow::Continue(())
        });
        match downloaded {
            Err(DictationError::AlreadyDownloading) if Instant::now() < deadline => {
                thread::sleep(Duration::from_secs(1));
            }
            other => return other,
        }
    }
}

#[test]
fn the_pinned_model_downloads_and_loads() {
    if enabled() {
        ready();
    }
}

/// Records from the real microphone and transcribes it. A capture that failed
/// says why when it finishes, so the recording is finished before its length
/// is checked.
#[test]
fn records_the_microphone_and_transcribes_it_on_this_machine() {
    if !enabled() {
        return;
    }
    let dictation = ready();
    let recording = dictation
        .start("Concierge")
        .expect("the microphone records");
    eprintln!("speak now, for {} seconds", RECORD.as_secs());
    let deadline = Instant::now() + RECORD + RECORD_GRACE;
    let mut loudest: f32 = 0.0;
    while recording.elapsed() < RECORD && !recording.reached_limit() && Instant::now() < deadline {
        loudest = loudest.max(recording.level());
        thread::sleep(Duration::from_millis(50));
    }
    eprintln!("loudest input level: {loudest:.2}");
    let recorded = recording.elapsed();

    let transcribing = Instant::now();
    let text = recording.finish().expect("the recording transcribes");
    eprintln!("transcribed in {:?}: {text:?}", transcribing.elapsed());
    assert!(
        recorded >= RECORD,
        "audio stopped flowing after {recorded:?}"
    );
    assert_ne!(text, "");
    assert_eq!(text, text.trim());
}

/// The samples of the 16-bit mono WAV file at `path`, as floats.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, which fail on any error"
)]
fn wav(path: &PathBuf) -> Vec<f32> {
    let bytes = std::fs::read(path).expect("the WAV file reads");
    let data = bytes
        .windows(4)
        .position(|window| window == b"data")
        .expect("a data chunk")
        + 8;
    bytes[data..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| f32::from(i16::from_le_bytes(*pair)) / 32768.0)
        .collect()
}

#[test]
fn each_model_on_disk_transcribes_a_recording() {
    let (Some(models), Some(recording)) = (
        std::env::var_os("ENSEMBLR_DICTATION_MODELS"),
        std::env::var_os("ENSEMBLR_DICTATION_WAV"),
    ) else {
        eprintln!("skipped: set ENSEMBLR_DICTATION_MODELS and ENSEMBLR_DICTATION_WAV");
        return;
    };
    let audio = wav(&PathBuf::from(recording));
    for id in SpeechModelId::ALL {
        let dictation = Dictation::new(&models, id);
        assert_eq!(dictation.model_state(), ModelState::Ready, "{}", id.word());
        let loading = Instant::now();
        dictation
            .load_model()
            .expect("transcribe.cpp loads the model");
        let loaded = loading.elapsed();
        let started = Instant::now();
        let text = dictation.transcribe(&audio).expect("the model transcribes");
        eprintln!(
            "{} loaded in {loaded:?}, transcribed in {:?}: {text}",
            id.word(),
            started.elapsed()
        );
        assert_ne!(text, "");
    }
}
