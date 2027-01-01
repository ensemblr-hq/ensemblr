//! The live check of a running command's move to the background (ADR 0329).

use std::time::Duration;

use ensemblr_claude::{Cli, CliBackend, CliSession};
use ensemblr_harness::{
    Backend, Background, BackgroundOutcome, BackgroundStarted, ContentBlock, Event, PermissionMode,
    Session, SessionStart, SettingSource, SpawnSettings,
};
use tokio::time::{Instant, timeout};

use super::{enabled, model};

/// How long one event may take before the test gives up.
const EVENT_TIMEOUT: Duration = Duration::from_secs(120);

/// How long the command runs, in seconds: longer than the whole exchange after
/// the move, so a turn that waited for it couldn't pass.
const COMMAND_SECONDS: u32 = 25;

/// The next event of `session`.
async fn next(session: &mut CliSession) -> Event {
    timeout(EVENT_TIMEOUT, session.next_event())
        .await
        .unwrap()
        .unwrap()
}

/// Waits until Claude Code reports a shell of `session` in the foreground.
async fn held(session: &mut CliSession) -> BackgroundStarted {
    loop {
        if let Event::Background(Background::Started(started)) = next(session).await
            && started.is_backgrounded == Some(false)
        {
            return started;
        }
    }
}

/// Reads `session` to the end of a turn. Returns the text it wrote.
async fn said(session: &mut CliSession) -> String {
    let mut words = String::new();
    loop {
        match next(session).await {
            Event::Assistant(message) => {
                for content in &message.message.content {
                    if let ContentBlock::Text { text, .. } = content {
                        words.push_str(text);
                    }
                }
            }
            Event::Result(_) => return words,
            _ => {}
        }
    }
}

/// The move frees the turn while the command runs, a message sent meanwhile
/// reaches the agent without a Stop, and the command's end starts a turn.
#[tokio::test(flavor = "multi_thread")]
async fn a_live_command_moves_to_the_background_and_its_end_starts_a_turn() {
    if !enabled() {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let cli = Cli::locate().await.unwrap();
    let settings = SpawnSettings {
        model: Some(model()),
        permission_mode: Some(PermissionMode::Default),
        settings: Some(r#"{"permissions":{"allow":["Bash"]}}"#.to_owned()),
        setting_sources: Some(vec![SettingSource::Project]),
        ..SpawnSettings::new(directory.path())
    };
    let mut session = CliBackend::new(cli)
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();
    assert!(session.capabilities().move_to_background);

    let prompt = format!(
        "Run exactly this with the Bash tool, in the foreground, and wait for it: \
         `for i in $(seq {COMMAND_SECONDS}); do sleep 1; done`. Then reply with one short sentence."
    );
    session.send_user_message(&prompt).await.unwrap();
    let started = held(&mut session).await;
    let began = Instant::now();
    let call = started.call.unwrap();
    session
        .send_user_message("Reply now with the word PINEAPPLE. Don't wait for the command.")
        .await
        .unwrap();

    assert!(!session.move_to_background("toolu_nobody").await.unwrap());
    assert!(session.move_to_background(&call).await.unwrap());
    assert!(!session.move_to_background(&call).await.unwrap());

    assert!(said(&mut session).await.contains("PINEAPPLE"));
    let answered = began.elapsed();
    assert!(
        answered < Duration::from_secs(COMMAND_SECONDS.into()),
        "{answered:?}"
    );

    loop {
        if let Event::Background(Background::Ended(end)) = next(&mut session).await
            && end.id == started.id
        {
            assert_eq!(end.outcome, BackgroundOutcome::Completed);
            break;
        }
    }
    println!(
        "moved {call}, answered after {answered:?}, then: {}",
        said(&mut session).await
    );
    session.stop().await.unwrap();
}
