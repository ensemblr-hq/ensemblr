#![cfg(feature = "fake")]
use ensemblr_kaneo::{Credential, Token, client, fake::FakeKaneo};
use std::sync::Mutex;
/// Captures HTTP diagnostics without writing to a console.
struct Capture(Mutex<Vec<String>>);
impl log::Log for Capture {
    /// Accepts every diagnostic's metadata for this test.
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }
    /// Appends the supplied record's formatted message to the capture.
    fn log(&self, record: &log::Record<'_>) {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(record.args().to_string());
    }
    /// Has no buffered external output to flush.
    fn flush(&self) {}
}
static CAPTURE: Capture = Capture(Mutex::new(Vec::new()));
/// Proves neither API-key nor session bearer appears even in trace HTTP diagnostics.
#[tokio::test]
async fn credentials_never_reach_captured_logs() {
    log::set_logger(&CAPTURE).unwrap();
    log::set_max_level(log::LevelFilter::Trace);
    let fake = FakeKaneo::start().await.unwrap();
    fake.sign_in_to(serde_json::json!({"id":"user"}));
    for credential in [
        Credential::ApiKey(Token::new("private-api-bearer".into())),
        Credential::Session(Token::new("private-session-bearer".into())),
    ] {
        client::get::<serde_json::Value>(&fake.endpoints, &credential, "/user/me", None)
            .await
            .unwrap();
    }
    let output = CAPTURE.0.lock().unwrap().join("\n");
    assert!(!output.contains("private-api-bearer"));
    assert!(!output.contains("private-session-bearer"));
}
