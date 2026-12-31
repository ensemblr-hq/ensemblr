//! The driver against the installed, signed-in `muse` and the user's own
//! account: `just test-live-muse`, or `CONCIERGE_LIVE_MUSE=1`. It sends no
//! prompt: it reads the version, the sign-in and the models, then starts one
//! session in a scratch folder, which proves both hooks on the real login and
//! reports the usage windows. CI never runs it.
//!
//! `live.rs` beside it holds the gate against a fake model, with no login.

use std::time::Duration;

use ensemblr_harness::{Backend as _, Event, Session as _, SessionStart, SpawnSettings};
use ensemblr_muse::{Muse, MuseBackend, OLDEST_SUPPORTED};
use tokio::time::timeout;

/// How long the start may take to send what it has before the test stops
/// reading.
const QUIET: Duration = Duration::from_secs(5);

#[tokio::test]
async fn the_signed_in_muse_offers_models_and_starts_a_gated_session() {
    if std::env::var_os("CONCIERGE_LIVE_MUSE").is_none_or(|value| value != "1") {
        eprintln!("skipped: set CONCIERGE_LIVE_MUSE=1 to run it against the installed muse");
        return;
    }
    let muse = Muse::locate().await.expect("muse is installed");
    let version = muse.version().await.expect("muse says its version");
    assert!(version >= OLDEST_SUPPORTED, "muse {version} is too old");
    assert!(
        muse.signed_in().await.expect("account/read answers"),
        "muse isn't signed in"
    );
    let folder = tempfile::tempdir().expect("a scratch folder");
    let data = tempfile::tempdir().expect("a data folder");
    let backend = MuseBackend::new(muse, data.path().to_owned());
    let settings = SpawnSettings::new(folder.path());

    let offered = backend
        .offered_with(&settings)
        .await
        .expect("models are listed");
    let models: Vec<_> = offered.models.iter().map(|model| &model.value).collect();
    assert_ne!(models, Vec::<&String>::new());
    eprintln!("muse live: version {version}, models {models:?}");

    let mut session = backend
        .start(&settings, SessionStart::new_session())
        .await
        .expect("both hooks prove themselves and the session starts");
    let mut windows = Vec::new();
    while let Ok(Some(event)) = timeout(QUIET, session.next_event()).await {
        if let Event::RateLimit(report) = event {
            windows.push((report.window, report.status, report.utilization));
        }
    }
    eprintln!("muse live: usage windows {windows:?}");
}
