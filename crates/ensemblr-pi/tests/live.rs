//! A smoke test against the `pi` the user has installed and given a
//! provider.
//!
//! It talks to the real API on the user's own account, so it's skipped
//! unless `CONCIERGE_LIVE_PI=1` and CI never runs it: `just test-live-pi`
//! does. `CONCIERGE_LIVE_PI_MODEL` picks the model, as `<provider>/<id>`;
//! `openai-codex/gpt-6-luna` otherwise, at the lowest thinking level.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside the #[test] function fail the test when pi misbehaves"
)]

use std::path::PathBuf;
use std::time::Duration;

use ensemblr_base::{SessionId, ThinkingLevel};
use ensemblr_harness::{
    Backend, ContentBlock, Event, PermissionDecision, Reply, Session, SessionStart, SpawnSettings,
    StartError, TurnResult,
};
use ensemblr_pi::{
    EXTENSION, EXTENSION_FILE, HomeWatch, Pi, PiBackend, PiSession, TESTED_VERSIONS, session_file,
    session_not_found,
};
use tokio::sync::mpsc;
use tokio::time::timeout;

/// How long one turn may take before the test gives up on it.
const TURN_TIMEOUT: Duration = Duration::from_secs(300);

fn enabled() -> bool {
    std::env::var("CONCIERGE_LIVE_PI").is_ok_and(|value| value == "1")
}

/// The `<provider>/<id>` the test runs on.
fn model() -> String {
    ensemblr_pi::live_test_model(std::env::var("CONCIERGE_LIVE_PI_MODEL").ok())
}

/// What one turn came to.
#[derive(Default)]
struct Turn {
    asked: Vec<String>,
    questions: usize,
    replayed: Vec<String>,
    inits: usize,
    used: Option<u64>,
    result: Option<TurnResult>,
}

/// Reads events to the end of the turn, allowing every call and picking
/// each Question's first option.
async fn finish_turn(session: &mut PiSession) -> Turn {
    let mut turn = Turn::default();
    loop {
        let event = timeout(TURN_TIMEOUT, session.next_event())
            .await
            .expect("pi answers in time")
            .expect("pi is still running");
        match event {
            Event::Init(_) => turn.inits += 1,
            Event::PermissionRequest(request) => {
                turn.asked.push(request.tool_name.clone());
                session
                    .answer_permission(&request.id, PermissionDecision::allow())
                    .await
                    .unwrap();
            }
            Event::Question(request) => {
                turn.questions += 1;
                let replies: Vec<Reply> = request
                    .questions
                    .iter()
                    .map(|question| Reply {
                        picked: vec![question.options[0].label.clone()],
                        ..Reply::default()
                    })
                    .collect();
                let answers = request.answer(&replies).unwrap();
                session
                    .answer_permission(&request.id, answers.decision)
                    .await
                    .unwrap();
            }
            Event::User(message) if message.is_replay() => {
                for block in message.message.content {
                    if let ContentBlock::Text { text, .. } = block {
                        turn.replayed.push(text);
                    }
                }
            }
            Event::Assistant(message) => {
                turn.used = message.context_window_used().or(turn.used);
            }
            Event::Result(result) => {
                turn.result = Some(result);
                return turn;
            }
            _ => {}
        }
    }
}

/// The sessions go to a throwaway home's directory; Pi's own home still holds
/// the providers. A session to resume that has no file fails the way a
/// missing Claude Code session does, so the daemon starts a new one instead.
/// The last part resumes the first session from its file in a new process.
#[tokio::test(flavor = "multi_thread")]
async fn a_live_session_asks_before_a_command_asks_a_question_and_resumes_by_file() {
    if !enabled() {
        eprintln!("skipped: set CONCIERGE_LIVE_PI=1 to run against the installed pi");
        return;
    }
    let pi = Pi::locate().await.expect("pi is installed");
    let version = pi.check_version().await.unwrap();
    assert!(
        TESTED_VERSIONS.contains(&version),
        "Pi {version} is outside {TESTED_VERSIONS:?}"
    );
    let user_home = PathBuf::from(std::env::var_os("HOME").expect("HOME is set"));
    let sessions = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let extension = data.path().join(EXTENSION_FILE);
    std::fs::write(&extension, EXTENSION).unwrap();
    assert!(pi.home_directory(&user_home).is_absolute());
    let backend = PiBackend::new(pi, extension, sessions.path().to_owned());
    let directory = tempfile::tempdir().unwrap();
    let settings = SpawnSettings {
        model: Some(model()),
        effort: Some(ThinkingLevel::Low),
        append_system_prompt: Some("You run inside Concierge. Keep every answer short.".to_owned()),
        ..SpawnSettings::new(directory.path())
    };

    let missing: SessionId = "00000000-0000-7000-8000-000000000001".parse().unwrap();
    let error = backend
        .start(&settings, SessionStart::Resume(missing))
        .await
        .expect_err("no such session");
    assert!(
        matches!(error, StartError::Exited { .. }) && session_not_found(&error),
        "{error:?}"
    );

    let mut session = backend
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();
    let id = session.session_id();
    assert_ne!(session.options().models, []);
    assert!(
        session
            .options()
            .models
            .iter()
            .all(|model| !model.value.starts_with("anthropic/")),
        "{:?}",
        session.options().models
    );

    let first = "Run exactly this shell command with the bash tool and nothing else: \
                 printf hello > note.txt \
                 Then use the AskUserQuestion tool once to ask me whether I prefer red or blue, \
                 with the options Red and Blue. Then reply with exactly the colour I picked.";
    session.send_user_message(first).await.unwrap();
    let turn = finish_turn(&mut session).await;
    let result = turn.result.unwrap();
    assert!(!result.is_error, "{result:?}");
    assert_eq!(turn.inits, 1);
    assert_eq!(turn.replayed, [first]);
    assert_eq!(turn.asked, ["Bash"]);
    assert_eq!(turn.questions, 1);
    let note = std::fs::read_to_string(directory.path().join("note.txt")).unwrap();
    assert_eq!(note.trim(), "hello");
    assert!(turn.used.is_some_and(|used| used > 0));
    assert!(
        result
            .result
            .as_deref()
            .is_some_and(|text| text.contains("Red")),
        "{result:?}"
    );
    session.stop().await.unwrap();
    assert!(session_file(sessions.path(), id).await.is_some());

    let mut session = backend
        .start(&settings, SessionStart::Resume(id))
        .await
        .unwrap();
    assert_eq!(session.session_id(), id);
    let second = "Which file did you create earlier? Reply with only its name, using no tools.";
    session.send_user_message(second).await.unwrap();
    let turn = finish_turn(&mut session).await;
    let result = turn.result.unwrap();
    assert!(!result.is_error, "{result:?}");
    assert!(
        result
            .result
            .as_deref()
            .is_some_and(|text| text.contains("note.txt")),
        "{result:?}"
    );
    session.stop().await.unwrap();
}

/// A made-up key is enough, since Pi lists a provider's models without asking
/// the provider, so this uses no account. The home is a throwaway one that
/// `PI_CODING_AGENT_DIR` names. A listing that set off another would come
/// before the one for `models.json`, without its model.
#[tokio::test(flavor = "multi_thread")]
async fn a_live_sign_in_is_listed_once_and_a_listing_sets_off_no_other() {
    if !enabled() {
        eprintln!("skipped: set CONCIERGE_LIVE_PI=1 to run against the installed pi");
        return;
    }
    let pi = Pi::locate().await.expect("pi is installed");
    let home = tempfile::tempdir().unwrap();
    let directory = tempfile::tempdir().unwrap();
    let backend = PiBackend::new(pi, PathBuf::new(), home.path().to_owned());
    let settings = SpawnSettings {
        environment: vec![(
            "PI_CODING_AGENT_DIR".into(),
            Some(home.path().as_os_str().to_owned()),
        )],
        ..SpawnSettings::new(directory.path())
    };
    let watch = HomeWatch::start(home.path()).unwrap();
    let _no_provider = backend.offered_with(&settings).await;
    let (listed, mut listings) = mpsc::unbounded_channel();
    tokio::spawn(watch.follow(move || {
        let (backend, settings, listed) = (backend.clone(), settings.clone(), listed.clone());
        async move {
            let offer = backend.offered_with(&settings).await.unwrap();
            let models: Vec<String> = offer.models.into_iter().map(|model| model.value).collect();
            let _test_over = listed.send(models);
        }
    }));

    std::fs::write(
        home.path().join("auth.json"),
        r#"{"mistral":{"type":"api_key","key":"made-up"}}"#,
    )
    .unwrap();
    let signed_in = timeout(TURN_TIMEOUT, listings.recv())
        .await
        .unwrap()
        .unwrap();
    assert!(
        signed_in.iter().any(|model| model.starts_with("mistral/")),
        "{signed_in:?}"
    );
    std::fs::write(
        home.path().join("models.json"),
        r#"{"providers":{"local":{"baseUrl":"http://127.0.0.1:9/v1","api":"openai-completions","apiKey":"made-up","models":[{"id":"tiny"}]}}}"#,
    )
    .unwrap();
    let added = timeout(TURN_TIMEOUT, listings.recv())
        .await
        .unwrap()
        .unwrap();

    assert!(added.iter().any(|model| model == "local/tiny"), "{added:?}");
    assert!(listings.try_recv().is_err());
}

/// Pi refuses a model it didn't find as it started, and finds it once it reads
/// its models again (ADR 0327). The keys are made up and no message is sent, so
/// this uses no account.
#[tokio::test(flavor = "multi_thread")]
async fn a_live_session_moves_to_a_provider_added_since_it_started() {
    if !enabled() {
        eprintln!("skipped: set CONCIERGE_LIVE_PI=1 to run against the installed pi");
        return;
    }
    let pi = Pi::locate().await.expect("pi is installed");
    let home = tempfile::tempdir().unwrap();
    let directory = tempfile::tempdir().unwrap();
    let extension = directory.path().join(EXTENSION_FILE);
    std::fs::write(&extension, EXTENSION).unwrap();
    std::fs::write(
        home.path().join("auth.json"),
        r#"{"mistral":{"type":"api_key","key":"made-up"}}"#,
    )
    .unwrap();
    let settings = SpawnSettings {
        environment: vec![(
            "PI_CODING_AGENT_DIR".into(),
            Some(home.path().as_os_str().to_owned()),
        )],
        ..SpawnSettings::new(directory.path())
    };
    let id: SessionId = "28a5b85d-1e6e-45f4-a642-61ac2d4563c8".parse().unwrap();
    let backend = PiBackend::new(pi, extension, home.path().to_owned());
    let mut session = backend
        .start(&settings, SessionStart::New(id))
        .await
        .unwrap();
    std::fs::write(
        home.path().join("auth.json"),
        r#"{"mistral":{"type":"api_key","key":"made-up"},"deepseek":{"type":"api_key","key":"made-up"}}"#,
    )
    .unwrap();
    std::fs::write(
        home.path().join("models.json"),
        r#"{"providers":{"local":{"baseUrl":"http://127.0.0.1:9/v1","api":"openai-completions","apiKey":"made-up","models":[{"id":"tiny"}]}}}"#,
    )
    .unwrap();

    let offer = backend.offered_with(&settings).await.unwrap();
    let signed_in = offer
        .models
        .iter()
        .find(|model| model.value.starts_with("deepseek/"))
        .unwrap();
    let to_signed_in = session.set_model(Some(&signed_in.value)).await;
    let moved = session.set_model(Some("local/tiny")).await;
    let never = session.set_model(Some("local/none")).await;

    assert!(to_signed_in.is_ok(), "{to_signed_in:?}");
    assert!(moved.is_ok(), "{moved:?}");
    assert!(never.is_err());
    assert!(
        session
            .options()
            .commands
            .iter()
            .all(|command| !command.name.starts_with("concierge")),
        "the user is shown Concierge's own command"
    );
    session.stop().await.unwrap();
}
