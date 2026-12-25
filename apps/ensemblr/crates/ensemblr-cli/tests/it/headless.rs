//! A daemon with no display and no Secret Service (phase 19 part B3): the
//! way a server with no desktop session runs it. `ensemblr
//! secrets use-file-store --yes` accepts the weaker file store, and a secret
//! then goes in and comes back by its name, through the CLI alone.
//! Linux only: macOS has no headless mode (its Keychain may prompt).
#![cfg(target_os = "linux")]
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// What a desktop session sets and a headless one doesn't.
const DESKTOP: [&str; 5] = [
    "DISPLAY",
    "WAYLAND_DISPLAY",
    "DBUS_SESSION_BUS_ADDRESS",
    "XDG_RUNTIME_DIR",
    "XDG_SESSION_TYPE",
];

/// `ensemblr <arguments>` against places under `home`, with `input` on
/// stdin and none of the desktop's variables.
fn ensemblr(home: &Path, arguments: &[&str], input: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ensemblr"));
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
            command.env_remove(name);
        }
    }
    for name in DESKTOP {
        command.env_remove(name);
    }
    let mut child = command
        .env("HOME", home)
        .env("ENSEMBLR_DIRS", home.join("dirs"))
        .env("ENSEMBLR_KEYRING_SERVICE", home.file_name().unwrap())
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn succeeds(output: &Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn a_headless_daemon_keeps_a_secret_in_the_file_store() {
    // The CLI starts the daemon beside itself; without it built, skip.
    let cli = Path::new(env!("CARGO_BIN_EXE_ensemblr"));
    if !cli.with_file_name("ensemblr-daemon").is_file() {
        assert!(
            std::env::var_os("ENSEMBLR_REQUIRE_SSHD").is_none(),
            "ensemblr-daemon isn't built beside the CLI"
        );
        eprintln!("skipping: ensemblr-daemon isn't built beside the CLI");
        return;
    }
    let home = tempfile::Builder::new()
        .prefix("ens-hl-")
        .tempdir_in("/tmp")
        .unwrap();

    let accepted = succeeds(&ensemblr(
        home.path(),
        &["secrets", "use-file-store", "--yes"],
        "",
    ));
    succeeds(&ensemblr(
        home.path(),
        &["secrets", "set", "API_KEY"],
        "hunter2\n",
    ));
    let listed = succeeds(&ensemblr(home.path(), &["secrets", "list"], ""));
    let _ = ensemblr(home.path(), &["daemon", "stop"], "");

    assert!(accepted.contains("file store"), "{accepted}");
    assert!(listed.contains("API_KEY  7 bytes"), "{listed}");
    assert!(!listed.contains("hunter2"));
}
