//! The fake Harness's scripts in `apps/ensemblr/bench/scripts` read, and
//! each plays every one of its turns to the end.

use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_fake_harness::harness::{Backend, Event, Session, SessionStart, SpawnSettings};
use ensemblr_fake_harness::{FakeBackend, FakeConfig, Script, Step, load_dir};

/// Fast enough that the longest turn plays in a few milliseconds.
const RATE: f64 = 1000.0;

fn scripts() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/scripts")
}

#[test]
fn every_script_reads() {
    let scripts = load_dir(&scripts()).unwrap();

    for name in [
        "e2e",
        "crash",
        "permission",
        "rate-limit",
        "mix-a",
        "mix-b",
        "mix-c",
    ] {
        assert!(scripts.contains_key(name), "{name}");
    }
}

#[tokio::test]
async fn every_script_plays_to_its_end() {
    let scripts = load_dir(&scripts()).unwrap();
    let mut config = FakeConfig::new(scripts.clone());
    config.rate = RATE;
    let backend = FakeBackend::new(config);
    let dir = tempfile::tempdir().unwrap();

    for (name, script) in &scripts {
        let played =
            tokio::time::timeout(Duration::from_secs(60), play(&backend, dir.path(), script)).await;
        assert!(played.is_ok(), "{name} never ended");
    }
}

/// Plays every turn of `script`; a script that crashes ends there.
#[expect(clippy::unwrap_used, reason = "a session that refuses fails the test")]
async fn play(backend: &FakeBackend, dir: &Path, script: &Script) {
    let mut settings = SpawnSettings::new(dir);
    settings.model = Some(script.name.clone());
    let mut session = backend
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();
    let crashes = script
        .turns
        .iter()
        .flatten()
        .any(|step| matches!(step, Step::Crash { .. }));

    for _ in &script.turns {
        session.send_user_message("go").await.unwrap();
        loop {
            match session.next_event().await {
                Some(Event::Result(_)) => break,
                Some(_) => {}
                None => {
                    assert!(crashes, "{} exited without a crash step", script.name);
                    assert!(session.has_exited());
                    return;
                }
            }
        }
    }
    assert!(!crashes, "{} never crashed", script.name);
}
