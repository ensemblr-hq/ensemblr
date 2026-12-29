//! A pickup's Session that will go on by itself once its usage limit resets
//! is still at work (ADR 0275): it keeps its place and its issue until it
//! ends for good.

use std::time::{Duration, Instant};

use ensemblr_core::SessionId;
use ensemblr_core::failure::ContinueBy;
use ensemblr_core::timeline::TurnFailure;
use ensemblr_protocol::{LeftOutReason, SessionState, SessionSummary};

use super::fixture::Fixture;
use super::pickup::{ended, labelled, picking_with, playing, ready, run};
use crate::PATIENCE;
use crate::automation::pickup::{active, holds_an_issue};
use crate::config::Config;
use crate::sessions;

/// The pickup block the tests run, with one place.
const ONE_PLACE: &str = "[automations.build]\nevery = \"1m\"\nissues = \"Ready\"\nprompt = \"/build\"\nmax_active = 1\n";

/// A script whose first turn hits a usage limit that resets in `seconds`, and
/// whose second one works for as long as any test runs.
pub(super) fn limited(seconds: u32) -> String {
    [
        &format!(
            r#"{{"step":"rate_window","status":"rejected","window":"five_hour","resets_in_s":{seconds}}}"#
        ),
        r#"{"step":"failure","kind":"rate_limit"}"#,
        r#"{"step":"end"}"#,
        r#"{"step":"pause","ms":600000000}"#,
    ]
    .join("\n")
}

/// A Project with one place whose Sessions play [`limited`] `seconds`.
async fn picking_limited(seconds: u32) -> Fixture {
    picking_with(ONE_PLACE, |config| Config {
        fake: Some(playing(&limited(seconds))),
        continue_margin: Duration::from_millis(25),
        ..config
    })
    .await
}

/// What the hub shows of `session`.
fn summary(fixture: &Fixture, session: SessionId) -> SessionSummary {
    fixture.shared.live.hub.session(session).unwrap().summary()
}

/// Whether `state` is a usage limit with a known reset.
fn hit_the_limit(state: SessionState) -> bool {
    matches!(
        state,
        SessionState::Failed {
            failure: TurnFailure::RateLimit { resets_at: Some(_) }
        }
    )
}

/// Waits until `reached` holds of `session`, which must count as an active
/// pickup every time it is looked at on the way there.
async fn at_work_until(
    fixture: &Fixture,
    session: SessionId,
    reached: impl Fn(&SessionSummary) -> bool,
) {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let before = summary(fixture, session);
        assert_eq!(
            active(&fixture.shared, fixture.project),
            [session],
            "{before:?}"
        );
        if reached(&before) {
            return;
        }
        assert!(Instant::now() < deadline, "it never got there: {before:?}");
        tokio::task::yield_now().await;
    }
}

/// Waits until `session` has hit its limit and will continue by itself.
pub(super) async fn armed(fixture: &Fixture, session: SessionId) {
    at_work_until(fixture, session, |now| {
        hit_the_limit(now.state) && now.continue_at.is_some()
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_that_waits_for_its_limit_keeps_its_place_until_it_has_continued() {
    let fixture = picking_limited(3).await;
    ready(&fixture, &[(1, "One"), (2, "Two")]);
    let (_, first) = run(&fixture).await;
    let session = first.started[0].session;
    at_work_until(&fixture, session, |now| hit_the_limit(now.state)).await;

    fixture.run_now("build").await.unwrap();
    let (_, second) = ended(&fixture).await;

    assert_eq!(second.started, []);
    assert_eq!(second.left_out.len(), 2);
    assert_eq!(second.left_out[1].reason, LeftOutReason::OverLimit);
    assert!(holds_an_issue(&fixture.shared, None).await);
    at_work_until(&fixture, session, |now| now.state == SessionState::Running).await;
    assert!(holds_an_issue(&fixture.shared, None).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_that_will_not_continue_lets_its_place_go_and_its_issue_once_that_moved_on() {
    let fixture = picking_limited(3600).await;
    ready(&fixture, &[(1, "One"), (2, "Two")]);
    let (_, first) = run(&fixture).await;
    let session = first.started[0].session;
    at_work_until(&fixture, session, |now| hit_the_limit(now.state)).await;
    let armed = summary(&fixture, session).continue_at;
    assert_eq!(armed.map(|armed| armed.by), Some(ContinueBy::Afk));

    sessions::continue_at_reset(&fixture.shared, session, false)
        .await
        .unwrap();

    assert_eq!(active(&fixture.shared, fixture.project), []);
    assert!(
        holds_an_issue(&fixture.shared, None).await,
        "it is still ready"
    );
    labelled(&fixture, 1, &["building"]);
    assert!(!holds_an_issue(&fixture.shared, None).await);
    fixture.run_now("build").await.unwrap();
    let (_, second) = ended(&fixture).await;
    assert_eq!(second.started[0].issue.identifier, "#2");
}
