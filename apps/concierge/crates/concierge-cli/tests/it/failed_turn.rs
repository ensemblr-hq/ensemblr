//! How `concierge chat` says a turn failed: once, as the daemon recorded
//! it, against an in-process daemon running the fake `claude`.

use crate::support::{HANDSHAKE, Harness, text};

#[tokio::test(flavor = "multi_thread")]
async fn chat_says_a_failed_turn_once_and_fails() {
    let harness = Harness::start(&format!("{HANDSHAKE}<\nstderr boom\nexit 3\n"));

    let output = harness.concierge(&["chat", "hello"]).await;

    let stderr = text(&output.stderr);
    assert!(!output.status.success(), "{output:?}");
    let failure = "Claude stopped. Send a message to start it again. (exit code 3: boom)";
    assert_eq!(stderr.matches(failure).count(), 1, "{stderr:?}");
    assert!(
        stderr.contains(&format!("(The turn failed: {failure})")),
        "{stderr:?}"
    );
    harness.stop().await;
}
