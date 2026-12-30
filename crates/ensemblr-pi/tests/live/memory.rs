//! Pi with the index of memories passed as a file, as Shared memory launches
//! it. Pi has no memory of its own to switch off.

use std::ffi::OsString;

use ensemblr_base::ThinkingLevel;
use ensemblr_harness::{Backend, Event, Session, SessionStart, SpawnSettings};
use ensemblr_pi::{EXTENSION, EXTENSION_FILE, Pi, PiBackend, PiSession};
use tokio::time::timeout;

use super::{TURN_TIMEOUT, enabled, model};

/// An extension that appends the body of each provider request to the file
/// `PI_REQUEST_LOG` names, so the test reads what the model was sent rather
/// than what it says.
const REQUEST_LOG: &str = r#"
import { appendFileSync } from "node:fs";
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";

/** Logs every provider request's body. */
export default function (pi: ExtensionAPI) {
  pi.on("before_provider_request", (event) => {
    appendFileSync(process.env.PI_REQUEST_LOG!, `${JSON.stringify(event.payload)}\n`);
  });
}
"#;

/// Runs one short turn to its end.
async fn turn(session: &mut PiSession) {
    session
        .send_user_message("Reply with exactly: ready")
        .await
        .unwrap();
    loop {
        let event = timeout(TURN_TIMEOUT, session.next_event())
            .await
            .expect("pi answers in time")
            .expect("pi is still running");
        if let Event::Result(result) = event {
            assert!(!result.is_error, "{result:?}");
            return;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_resume_sends_the_new_index_file_and_says_when_it_is_gone() {
    if !enabled() {
        eprintln!("skipped: set CONCIERGE_LIVE_PI=1 to run against the installed pi");
        return;
    }
    let pi = Pi::locate().await.expect("pi is installed");
    let data = tempfile::tempdir().unwrap();
    let sessions = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let extension = data.path().join(EXTENSION_FILE);
    std::fs::write(&extension, EXTENSION).unwrap();
    let request_log = data.path().join("request-log.ts");
    std::fs::write(&request_log, REQUEST_LOG).unwrap();
    let requests = data.path().join("requests.jsonl");
    let backend = PiBackend::new(pi, extension, sessions.path().to_owned());
    let steps = [
        (Some("saffron-otter"), "saffron-otter"),
        (Some("cobalt-walrus"), "cobalt-walrus"),
        (None, "Removed system prompt section"),
    ];
    let mut id = None;
    for (codeword, sent) in steps {
        let index = codeword.map(|codeword| {
            let file = data.path().join(format!("{codeword}.md"));
            let line = format!("The deploy codeword of this project is {codeword}.\n");
            std::fs::write(&file, line).unwrap();
            file.display().to_string()
        });
        let settings = SpawnSettings {
            model: Some(model()),
            effort: Some(ThinkingLevel::Low),
            native_memory: false,
            append_system_prompt: index,
            extensions: vec![request_log.clone()],
            environment: vec![(
                OsString::from("PI_REQUEST_LOG"),
                Some(requests.clone().into_os_string()),
            )],
            ..SpawnSettings::new(work.path())
        };
        let start = id.map_or_else(SessionStart::new_session, SessionStart::Resume);
        let mut session = backend.start(&settings, start).await.unwrap();
        turn(&mut session).await;
        id = Some(session.session_id());
        session.stop().await.unwrap();
        let request = std::fs::read_to_string(&requests).unwrap();
        assert!(request.contains(sent), "{sent} wasn't sent: {request}");
        std::fs::remove_file(&requests).unwrap();
    }
}
