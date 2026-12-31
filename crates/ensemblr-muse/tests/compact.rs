//! `/compact` through the driver, with the installed `muse` against a fake
//! model on loopback, on a scratch machine. `muse` 1.5.5 refuses it before the
//! first turn, and compacts again when it is sent twice in a row. Each one
//! ends, and the next message goes out. `MUSE_CLI_TESTS=1` runs it.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the #[test] functions fail the test when muse misbehaves"
)]

use std::time::Duration;

use ensemblr_harness::{Backend, Event, Session, SessionStart, SpawnSettings};
use ensemblr_muse::{Muse, MuseBackend, MuseSession};
use tokio::time::timeout;

#[expect(dead_code, reason = "each test binary uses its own part")]
#[path = "support/fake_model.rs"]
mod fake_model;
#[expect(dead_code, reason = "each test binary uses its own part")]
#[path = "support/scratch.rs"]
mod scratch;

use fake_model::{FakeModel, PROMPT};
use scratch::{Scratch, cli_tests, muse_program};

/// Guards against a hang; no message waits this long when it works.
const PATIENCE: Duration = Duration::from_secs(30);

/// Sends `text` to `session` and reads up to its Result.
///
/// Returns whether that Result is a success, and whether an answer came.
async fn settled(session: &mut MuseSession, text: &str) -> (bool, bool) {
    session.send_user_message(text).await.expect("it is taken");
    let mut events = Vec::new();
    loop {
        let event = timeout(PATIENCE, session.next_event())
            .await
            .unwrap_or_else(|_| panic!("{text} never ended: {events:#?}"))
            .expect("muse is running");
        if let Event::Result(result) = &event {
            let answered = events
                .iter()
                .any(|event| matches!(event, Event::Assistant(_)));
            return (!result.is_error, answered);
        }
        events.push(event);
    }
}

#[tokio::test]
async fn every_compact_ends_and_the_next_message_goes_out() {
    if !cli_tests() {
        return;
    }
    let model = FakeModel::start().unwrap();
    let scratch = Scratch::new(&model.base_url());
    let mut settings = SpawnSettings::new(scratch.repo());
    settings.environment = scratch.environment();
    settings.state_directory = Some(scratch.private_data());
    let mut session = MuseBackend::new(Muse::new(muse_program()), scratch.private_data())
        .start(&settings, SessionStart::new_session())
        .await
        .expect("the driver starts a session");

    assert_eq!(settled(&mut session, "/compact").await, (false, false));
    assert_eq!(model.requests(), 0, "there was nothing to compact");
    assert_eq!(settled(&mut session, PROMPT).await, (true, true));
    assert_eq!(settled(&mut session, "/compact").await, (true, false));
    assert_eq!(settled(&mut session, "/compact").await, (true, false));
    assert_eq!(settled(&mut session, PROMPT).await, (true, true));
    session.stop().await.unwrap();
}
