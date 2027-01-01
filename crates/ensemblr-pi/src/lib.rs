//! Drives the user's own `pi` through `pi --mode rpc`, so a Task can run on
//! Pi and reach every model provider Pi does (ADR 0089).
//!
//! One long-lived `pi --mode rpc` child per Task, spoken to in JSON lines
//! over stdio. Nothing outside this crate reads Pi's records: a
//! [`PiSession`] implements [`ensemblr_harness::Session`] and turns Pi's
//! runs, messages and tool executions into the
//! [`ensemblr_harness::Event`]s a Claude Code session sends for the same
//! thing. The daemon's Task actor drives it as it drives the others.
//!
//! - [`Pi`] finds the user's `pi` the way their login shell would, and
//!   reads its version and its home. [`HomeWatch`] notices a sign-in there.
//! - [`PiBackend`] starts a [`PiSession`] through the same
//!   [`Wrapper`](ensemblr_harness::Wrapper), such as the OS sandbox, and
//!   reports its process groups to the same
//!   [`GroupLedger`](ensemblr_harness::GroupLedger) as `claude`'s.
//! - Pi runs tool calls without asking, so every session loads
//!   [`EXTENSION`], Concierge's own Pi extension, with `-e`. It asks before
//!   each call, and asks Questions, through RPC `input` dialogs this crate
//!   answers as permission requests and [`QuestionRequest`]s.
//! - Pi's tools arrive under the names the daemon knows (`read` as `Read`,
//!   `edit` as `MultiEdit`, `bash` as `Bash`…), with paths made absolute,
//!   and MCP tools under [`mcp_tool_prefix`](ensemblr_harness::mcp_tool_prefix).
//! - A Pi session's file lives in a directory of its own under Pi's home
//!   ([`session_directory`]), under the id Concierge picks.
//!
//! Shapes were checked against Pi 1.3.0 in live recordings
//! (`tests/fixtures/`, redacted) and its RPC documentation. Pi 1.7.0
//! passed both apps' live recipes using a scripted local model. Pi 1.11.0
//! and 1.12.0 passed them with the installed sign-in, including a sandboxed
//! Task.
//! [`TESTED_VERSIONS`] is the range the daemon warns outside of. A live
//! smoke test runs against the installed `pi` with `CONCIERGE_LIVE_PI=1`;
//! see `tests/live.rs`. It and every other live Pi test take their model
//! from [`live_test_model`].
//!
//! [`QuestionRequest`]: ensemblr_harness::QuestionRequest

mod config;
pub mod factory;
mod home;
mod options;
mod pi;
mod placement;
mod session;
mod translate;
mod wire;

use std::io;
use std::path::{Path, PathBuf};

use ensemblr_host::files::private_directory;
use ensemblr_host::replace::write_replacing;

pub use config::{session_directory, session_file};
pub use home::HomeWatch;
pub use pi::{OLDEST_SUPPORTED, Pi, TESTED_VERSIONS};
pub use placement::{find_session_file, session_file_name};
pub use session::{PiBackend, PiSession, session_not_found};

/// The model the live Pi tests of both apps run on: one a `ChatGPT` login
/// offers, since Pi's `openai-codex` provider is that login.
const LIVE_TEST_MODEL: &str = "openai-codex/gpt-6-luna";

/// The `<provider>/<id>` a live Pi test runs on: `set`, the value of its
/// `*_LIVE_PI_MODEL` variable, or the default model when that is unset or
/// empty.
#[must_use]
pub fn live_test_model(set: Option<String>) -> String {
    set.filter(|model| !model.is_empty())
        .unwrap_or_else(|| LIVE_TEST_MODEL.to_owned())
}

/// Concierge's Pi extension, which a session loads with `-e`: it makes Pi
/// ask before every tool call, adds the `AskUserQuestion` tool, and adds
/// the Task's own MCP servers. The daemon writes it under its own data
/// directory as [`EXTENSION_FILE`].
pub const EXTENSION: &str = include_str!("../extension/concierge.ts");

/// The name [`EXTENSION`] is written under. Pi loads a `.ts` file as
/// TypeScript.
pub const EXTENSION_FILE: &str = "concierge.ts";

/// Writes [`EXTENSION`] as [`EXTENSION_FILE`] in `directory`, made the user's
/// alone, unless the file holds exactly that already, and returns its path.
/// The extension is the approval gate of every Pi session, so one that changed
/// is replaced before each Pi starts. The new content is renamed into place,
/// so a Pi starting meanwhile never reads half of it.
///
/// # Errors
///
/// What making the directory or writing the file failed with.
pub async fn install_extension(directory: &Path) -> io::Result<PathBuf> {
    let directory = directory.to_owned();
    tokio::task::spawn_blocking(move || write_extension(&directory))
        .await
        .map_err(io::Error::other)?
}

/// [`install_extension`] of `directory`, on a thread that may block. Returns
/// the file's path. A link at the path is replaced, never followed.
fn write_extension(directory: &Path) -> io::Result<PathBuf> {
    private_directory(directory)?;
    let path = directory.join(EXTENSION_FILE);
    let wanted = EXTENSION.as_bytes();
    let is_file = std::fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_file());
    if !is_file || !std::fs::read(&path).is_ok_and(|held| held == wanted) {
        write_replacing(&path, wanted, 0o600)?;
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::live_test_model;

    #[test]
    fn a_live_test_runs_on_the_default_model_unless_one_is_set() {
        assert_eq!(live_test_model(None), "openai-codex/gpt-6-luna");
        assert_eq!(
            live_test_model(Some(String::new())),
            "openai-codex/gpt-6-luna"
        );
        assert_eq!(
            live_test_model(Some("mistral/large".into())),
            "mistral/large"
        );
    }
}
