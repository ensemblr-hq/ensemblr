//! What a message does while Claude's goal Clear has the Session: while the
//! Clear stops the turn before it, and while its own turn is open.

use std::fs;
use std::path::Path;
use std::time::Duration;

use ensemblr_core::SessionId;
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::PromptId;
use ensemblr_core::timeline::EntryKind;
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{Failure, Request, Response};

use super::{
    CLAUDE, PATIENCE, clear_over, entries, marked, running, send_as, shell_run, turn_stopped,
};

/// A prompt id of its own.
fn fresh() -> PromptId {
    PromptId::from_uuid(uuid::Uuid::now_v7())
}

/// The answer to a message that was sent, as `disposition` says.
const fn sent(disposition: Disposition) -> Response {
    Response::Sent { disposition }
}

/// Every prompt `session`'s timeline has, oldest first: its text and whether it
/// was sent while the agent worked.
async fn prompts(daemon: &InProcess, session: SessionId) -> Vec<(String, bool)> {
    entries(daemon, session)
        .await
        .into_iter()
        .filter_map(|entry| match entry.kind {
            EntryKind::UserPrompt { text, steered, .. } => Some((text, steered)),
            _ => None,
        })
        .collect()
}

/// Waits until `session`'s timeline has the prompts `texts` after its first
/// one, in that order, none of them sent while the agent worked.
async fn took_own_turns(daemon: &InProcess, session: SessionId, texts: &[&str]) {
    let wanted: Vec<_> = std::iter::once("work")
        .chain(texts.iter().copied())
        .map(|text| (text.to_owned(), false))
        .collect();
    let arrived = tokio::time::timeout(PATIENCE, async {
        while prompts(daemon, session).await.len() < wanted.len() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert_eq!(prompts(daemon, session).await, wanted, "{arrived:?}");
}

/// Sends a Clear while the first turn runs, does `meanwhile` while that turn is
/// still being interrupted, then lets it stop and waits for the Clear to be
/// sent. The fixture in `bin` must hold `hold-clear`.
async fn clear_interrupting(
    daemon: &InProcess,
    session: SessionId,
    bin: &Path,
    meanwhile: impl Future<Output = ()>,
) {
    let clear = send_as(daemon, session, ("/goal clear", SendHow::Auto), fresh());
    let mut clear = std::pin::pin!(clear);
    let interrupts = bin.join("interrupts");
    tokio::select! {
        () = marked(&interrupts) => {},
        result = &mut clear => panic!("the clear answered before its turn stopped: {result:?}"),
    }
    meanwhile.await;
    fs::write(bin.join("release-interrupt"), "").unwrap();
    assert_eq!(clear.await, Ok(sent(Disposition::Start)));
    marked(&bin.join("cleared")).await;
}

/// Messages sent while the Clear interrupts the turn before it, and while its
/// own turn is open, wait in the queue. Each then starts a turn of its own,
/// behind the Clear and behind what was queued before.
#[tokio::test]
async fn claude_messages_during_a_clear_start_turns_of_their_own() {
    let (_fixture, daemon, bin, session) = running(CLAUDE, &["hold-clear"]).await;
    shell_run(&daemon, session, "Shell").await;
    fs::write(bin.join("end-turns"), "").unwrap();
    let send = async |text, how| send_as(&daemon, session, (text, how), fresh()).await;
    let queued = Ok(sent(Disposition::Queue));
    assert_eq!(send("earlier", SendHow::Queue).await, queued);

    Box::pin(clear_interrupting(&daemon, session, &bin, async {
        assert_eq!(send("interrupting", SendHow::Auto).await, queued);
    }))
    .await;
    assert_eq!(send("held", SendHow::Steer).await, queued);
    assert_eq!(prompts(&daemon, session).await.len(), 2);

    fs::write(bin.join("release-clear"), "").unwrap();
    let texts = ["/goal clear", "earlier", "interrupting", "held"];
    took_own_turns(&daemon, session, &texts).await;
    daemon.close();
}

/// Send Now on a queued message waits for the Clear too, while it interrupts
/// and while its turn is open, and the message then starts a turn of its own.
#[tokio::test]
async fn claude_send_now_during_a_clear_waits_for_its_turn_to_end() {
    let (_fixture, daemon, bin, session) = running(CLAUDE, &["hold-clear"]).await;
    shell_run(&daemon, session, "Shell").await;
    fs::write(bin.join("end-turns"), "").unwrap();
    let id = fresh();
    let queued = Ok(sent(Disposition::Queue));
    assert_eq!(
        send_as(&daemon, session, ("now", SendHow::Queue), id).await,
        queued
    );
    let send_now = async || {
        daemon
            .request(Request::SendQueued {
                session,
                prompt_id: id,
            })
            .await
    };

    Box::pin(clear_interrupting(&daemon, session, &bin, async {
        assert_eq!(send_now().await, queued);
    }))
    .await;
    assert_eq!(send_now().await, queued);
    assert_eq!(prompts(&daemon, session).await.len(), 2);

    fs::write(bin.join("release-clear"), "").unwrap();
    took_own_turns(&daemon, session, &["/goal clear", "now"]).await;
    daemon.close();
}

/// A message sent during a Clear that fails stays in the queue.
#[tokio::test]
async fn claude_a_message_sent_during_a_failed_clear_stays_queued() {
    let markers = ["hold-clear", "fail-clear", "release-interrupt"];
    let (_fixture, daemon, bin, session) = running(CLAUDE, &markers).await;
    shell_run(&daemon, session, "Shell").await;
    let clear = send_as(&daemon, session, ("/goal clear", SendHow::Auto), fresh()).await;
    assert_eq!(clear, Ok(sent(Disposition::Start)));
    marked(&bin.join("cleared")).await;
    let after = send_as(&daemon, session, ("after", SendHow::Auto), fresh()).await;
    assert_eq!(after, Ok(sent(Disposition::Queue)));

    fs::write(bin.join("release-clear"), "").unwrap();
    clear_over(&daemon, session).await;

    let reopened = daemon.request(Request::ReopenSession { session }).await;
    let Ok(Response::Session { summary }) = reopened else {
        panic!("{reopened:?}");
    };
    assert_eq!(summary.queued, 1);
    assert_eq!(prompts(&daemon, session).await.len(), 2);
    daemon.close();
}

/// A message sent with Send Now during a Clear that then can't be sent stays
/// queued with the rest, and is not sent once the interrupted turn ends.
#[tokio::test]
async fn claude_send_now_before_a_clear_that_cant_be_sent_stays_queued() {
    let (_fixture, daemon, bin, session) = running(CLAUDE, &["forget-goal"]).await;
    shell_run(&daemon, session, "Shell").await;
    let id = fresh();
    let queued = Ok(sent(Disposition::Queue));
    assert_eq!(
        send_as(&daemon, session, ("now", SendHow::Queue), id).await,
        queued
    );
    let send = ("/goal clear", SendHow::Auto);
    let mut clear = Box::pin(send_as(&daemon, session, send, fresh()));
    let interrupts = bin.join("interrupts");
    tokio::select! {
        () = marked(&interrupts) => {},
        result = &mut clear => panic!("the clear answered before its turn stopped: {result:?}"),
    }
    let send_now = daemon
        .request(Request::SendQueued {
            session,
            prompt_id: id,
        })
        .await;
    assert_eq!(send_now, queued);

    fs::write(bin.join("release-interrupt"), "").unwrap();
    assert_eq!(clear.await, Err(Failure::Unsupported));
    turn_stopped(&daemon, session).await;
    daemon.request(Request::MarkRead { session }).await.unwrap();

    let reopened = daemon.request(Request::ReopenSession { session }).await;
    let Ok(Response::Session { summary }) = reopened else {
        panic!("{reopened:?}");
    };
    assert_eq!(summary.queued, 1);
    assert!(
        !prompts(&daemon, session)
            .await
            .iter()
            .any(|(text, _)| text == "now")
    );
    daemon.close();
}
