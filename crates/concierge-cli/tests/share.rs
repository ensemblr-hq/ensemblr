//! `concierge share` and `concierge browser-host` against a fake
//! `concierge-linux` (ADR 0039): what they write on its stdin, and what they
//! make of the line it answers with. No daemon is involved. Sharing works
//! with the Linux app only, so these run on Linux.
#![cfg(target_os = "linux")]
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;
use std::io::Write as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tempfile::TempDir;

/// Records its arguments and the Share on its stdin, then answers as
/// `FAKE_ANSWER` says, or fails with `FAKE_FAIL` on stderr.
const FAKE_APP: &str = r#"#!/bin/sh
printf '%s\n' "$@" > "$FAKE_DIR/arguments"
cat > "$FAKE_DIR/share.json"
if [ -n "$FAKE_FAIL" ]; then
    echo "concierge-linux: $FAKE_FAIL" >&2
    exit 1
fi
echo "$FAKE_ANSWER"
# An app that started keeps running after it answers.
if [ "$FAKE_ANSWER" = opened ]; then
    sleep 30
fi
"#;

struct Fake {
    directory: TempDir,
}

impl Fake {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let program = directory.path().join("concierge-linux");
        fs::write(&program, FAKE_APP).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        Self { directory }
    }

    fn path(&self) -> &Path {
        self.directory.path()
    }

    /// `concierge` with `arguments`, `stdin` piped in, talking to the fake.
    fn concierge(&self, answer: &str, fail: &str, arguments: &[&str], stdin: &[u8]) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_concierge"))
            .args(arguments)
            .current_dir(self.path())
            .env("CONCIERGE_LINUX", self.path().join("concierge-linux"))
            .env("FAKE_DIR", self.path())
            .env("FAKE_ANSWER", answer)
            .env("FAKE_FAIL", fail)
            .env_remove("APPIMAGE")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(stdin).unwrap();
        child.wait_with_output().unwrap()
    }

    /// The Share the fake read.
    fn share(&self) -> Value {
        serde_json::from_slice(&fs::read(self.path().join("share.json")).unwrap()).unwrap()
    }

    fn arguments(&self) -> String {
        fs::read_to_string(self.path().join("arguments")).unwrap()
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn share_hands_files_and_text_to_the_app_on_stdin() {
    let fake = Fake::new();
    fs::write(fake.path().join("notes.md"), "# notes").unwrap();
    let notes = fs::canonicalize(fake.path().join("notes.md")).unwrap();

    let output = fake.concierge(
        "shared",
        "",
        &["share", "--text", "Look at this", "notes.md"],
        b"piped words that are not read\n",
    );

    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(fake.arguments(), "--share\n--json\n");
    assert_eq!(
        fake.share(),
        json!({
            "files": [notes.to_string_lossy()],
            "links": [],
            "text": "Look at this"
        })
    );
    assert!(text(&output.stderr).contains("Share picker"));
    assert_eq!(text(&output.stdout), "");
}

#[test]
fn share_with_nothing_else_shares_what_is_piped_in() {
    let fake = Fake::new();

    let output = fake.concierge("shared", "", &["share"], b"piped words\n");

    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(
        fake.share(),
        json!({ "files": [], "links": [], "text": "piped words" })
    );
}

#[test]
fn share_names_a_new_chat_and_leaves_an_app_it_started_running() {
    let fake = Fake::new();
    let started = Instant::now();

    let output = fake.concierge(
        "opened",
        "",
        &["share", "--new", "https://example.com"],
        b"",
    );

    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(started.elapsed() < Duration::from_secs(20));
    assert_eq!(
        fake.share(),
        json!({ "files": [], "links": ["https://example.com"], "text": "", "new": true })
    );
}

#[test]
fn share_says_why_the_app_didnt_take_it() {
    let fake = Fake::new();

    let output = fake.concierge("", "Concierge is quitting.", &["share", "--text", "x"], b"");

    assert!(!output.status.success());
    assert!(text(&output.stderr).contains("Concierge is quitting."));
}

#[test]
fn share_refuses_a_missing_file_a_folder_and_nothing_before_starting_the_app() {
    let fake = Fake::new();

    for arguments in [
        &["share", "missing.pdf"][..],
        &["share", "."][..],
        &["share"][..],
    ] {
        let output = fake.concierge("shared", "", arguments, b"");

        assert!(!output.status.success(), "{arguments:?}");
        assert!(!fake.path().join("share.json").exists(), "{arguments:?}");
    }
}

#[test]
fn the_browser_host_answers_each_message_in_the_browsers_framing() {
    let fake = Fake::new();
    let message = serde_json::to_vec(&json!({
        "kind": "page", "url": "https://example.com/a", "title": "A page"
    }))
    .unwrap();
    let mut input = u32::try_from(message.len()).unwrap().to_ne_bytes().to_vec();
    input.extend_from_slice(&message);

    let output = fake.concierge(
        "shared",
        "",
        &[
            "browser-host",
            "chrome-extension://jicbjkfnggdimfalaojaaigifckdeaic/",
        ],
        &input,
    );

    assert!(output.status.success(), "{}", text(&output.stderr));
    let (length, body) = output.stdout.split_at(4);
    let length = u32::from_ne_bytes(length.try_into().unwrap());
    assert_eq!(usize::try_from(length).unwrap(), body.len());
    assert_eq!(
        serde_json::from_slice::<Value>(body).unwrap(),
        json!({ "ok": true })
    );
    assert_eq!(
        fake.share(),
        json!({
            "files": [],
            "links": ["https://example.com/a"],
            "text": "",
            "title": "A page"
        })
    );
}

#[test]
fn the_browser_host_reports_a_refusal_to_the_extension() {
    let fake = Fake::new();
    let message = serde_json::to_vec(&json!({ "kind": "selection", "text": "hi" })).unwrap();
    let mut input = u32::try_from(message.len()).unwrap().to_ne_bytes().to_vec();
    input.extend_from_slice(&message);

    let output = fake.concierge("", "no session bus", &["browser-host"], &input);

    assert!(output.status.success());
    let reply: Value = serde_json::from_slice(&output.stdout[4..]).unwrap();
    assert_eq!(reply["ok"], false);
    assert!(reply["error"].as_str().unwrap().contains("no session bus"));
}
