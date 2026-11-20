//! The program `ssh` runs to ask for a password or a passphrase
//! (`SSH_ASKPASS`, phase 19 §8.2): this app's own executable, started with
//! the channel's askpass variable set. It asks the running app over a Unix
//! socket and prints the answer for `ssh`. Standard library only: no GPUI,
//! no runtime, and nothing on stdout but the answer.

use std::io::{self, BufRead as _, BufReader, Read as _, Write as _};
use std::os::unix::net::UnixStream;
use std::process::ExitCode;
use std::time::Duration;

use ensemblr_core::product::{Channel, Product};
use serde::{Deserialize, Serialize};

/// How long the user has to answer before `ssh` gives up.
const ANSWER_WAIT: Duration = Duration::from_secs(300);

/// The longest line either side reads.
pub(crate) const LINE_MAX: u64 = 64 * 1024;

/// What `ssh`'s askpass asks the app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Request {
    /// The one-time token the app handed this dial.
    pub(crate) token: String,
    /// `ssh`'s prompt, as the program's first argument.
    pub(crate) prompt: String,
    /// `$SSH_ASKPASS_PROMPT`: `confirm`, `none` or empty.
    pub(crate) kind: Option<String>,
    /// The asking `ssh`'s pid. `ssh` re-asks a wrong password in-process, so
    /// the same pid asking again means a refusal; a new pid is a fresh login.
    /// `None` from an older askpass.
    #[serde(default)]
    pub(crate) ssh: Option<u32>,
}

/// The app's answer: `None` is a refusal or a cancel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Reply {
    /// What `ssh` is told.
    pub(crate) answer: Option<String>,
}

/// The variable a channel's askpass reads. A Dev app never answers a
/// Release `ssh`, and the other way round.
pub(crate) const fn variable(channel: Channel) -> &'static str {
    match channel {
        Channel::Release => "ENSEMBLR_ASKPASS",
        Channel::Dev => "ENSEMBLR_NEXT_ASKPASS",
    }
}

/// `ssh` started this program as its askpass, so it answers and exits
/// instead of opening a window.
pub(crate) fn wanted() -> bool {
    std::env::var_os(variable(Product::built().channel)).is_some()
}

/// Asks the app at `target` (`<socket>\t<token>`) and returns its answer.
///
/// # Errors
///
/// When the socket can't be reached or the app's answer can't be read.
pub(crate) fn ask(target: &str, prompt: &str, kind: Option<String>) -> io::Result<Option<String>> {
    let (socket, token) = target
        .split_once('\t')
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "malformed askpass variable"))?;
    let stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(ANSWER_WAIT))?;
    let request = Request {
        token: token.to_owned(),
        prompt: prompt.to_owned(),
        kind,
        // askpass is `ssh`'s child.
        ssh: Some(std::os::unix::process::parent_id()),
    };
    let mut line = serde_json::to_string(&request).map_err(io::Error::other)?;
    line.push('\n');
    (&stream).write_all(line.as_bytes())?;
    let mut reply = String::new();
    BufReader::new(stream.take(LINE_MAX)).read_line(&mut reply)?;
    let reply: Reply = serde_json::from_str(&reply).map_err(io::Error::other)?;
    Ok(reply.answer)
}

/// The askpass program: prints the answer and exits 0, or exits 1 so `ssh`
/// fails the login.
pub(crate) fn run() -> ExitCode {
    let Ok(target) = std::env::var(variable(Product::built().channel)) else {
        return ExitCode::FAILURE;
    };
    let prompt = std::env::args().nth(1).unwrap_or_default();
    let kind = std::env::var("SSH_ASKPASS_PROMPT").ok();
    match ask(&target, &prompt, kind) {
        Ok(Some(answer)) => {
            let mut out = io::stdout().lock();
            if writeln!(out, "{answer}").is_ok() && out.flush().is_ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Ok(None) | Err(_) => ExitCode::FAILURE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_channel_reads_its_own_variable() {
        assert_ne!(variable(Channel::Release), variable(Channel::Dev));
        assert!(variable(Channel::Dev).contains("NEXT"));
    }

    #[test]
    fn a_malformed_variable_is_an_error_not_a_hang() {
        assert!(ask("no-tab-here", "Password:", None).is_err());
    }
}
