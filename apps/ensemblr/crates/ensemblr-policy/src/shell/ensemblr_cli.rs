//! The `ensemblr` CLI on a line an agent types into a Dock shell (ADR 0237).
//! The daemon turns away a process an agent started, but a Root may type into
//! a shell the user opened, which carries no agent mark; so `write_terminal`
//! refuses a line that runs `ensemblr`. Matched by the program's basename,
//! behind the wrappers `env`, `timeout`, `sudo` and the rest, and inside
//! `bash -c`, `sh -c` and `nix develop -c`.
//!
//! A guard against the model's habits, not a boundary: a script that dials
//! the socket itself passes, and so does a line the lexer can't read.

use super::lex::{LexMode, lex};
use super::words::{Inner, MAX_DEPTH, basename, inner, is_data, unwrap, words};

/// The CLI's program name.
const PROGRAM: &str = "ensemblr";

/// Whether `command` runs the `ensemblr` CLI.
///
/// # Arguments
///
/// * `command` - A shell command line, as `write_terminal` would type it.
///
/// # Returns
///
/// `true` when a segment of it runs `ensemblr`; `false` otherwise, and when
/// the line nests too deep to read.
#[must_use]
pub fn runs_ensemblr(command: &str) -> bool {
    within(command, 0)
}

/// Whether `command`, whose shell nesting is `depth` deep, runs `ensemblr`.
fn within(command: &str, depth: u8) -> bool {
    lex(command, LexMode::Tolerant).is_ok_and(|segments| {
        segments
            .iter()
            .any(|segment| !is_data(segment) && run(&words(segment), depth))
    })
}

/// Whether `words`, one segment's words, run `ensemblr` directly or inside a
/// shell or dev shell.
fn run(words: &[&str], depth: u8) -> bool {
    let words = unwrap(words);
    if depth < MAX_DEPTH {
        match inner(words) {
            Some(Inner::Script(script)) => return within(script, depth + 1),
            Some(Inner::Words(words)) => return run(words, depth + 1),
            None => {}
        }
    }
    words.first().is_some_and(|&head| basename(head) == PROGRAM)
}

#[cfg(test)]
mod tests {
    use super::runs_ensemblr;

    #[test]
    fn the_cli_is_found_behind_wrappers_and_inside_shells() {
        for command in [
            "ensemblr integrations export infisical",
            "/usr/local/bin/ensemblr session approve s1 r1",
            "env FOO=1 ensemblr status",
            "timeout 5 ensemblr status",
            "bash -c 'ensemblr status'",
            "nix develop -c ensemblr status",
            "echo hi && ensemblr status",
            "cat x | ensemblr session send s1 -",
        ] {
            assert!(runs_ensemblr(command), "{command}");
        }
    }

    #[test]
    fn other_programs_and_mentions_pass() {
        for command in [
            "just ensemblr status",
            "cargo run -p ensemblr-cli -- status",
            "echo ensemblr",
            "ls ~/Ensemblr",
            "ensemblr-daemon --help",
            "git log --grep ensemblr",
        ] {
            assert!(!runs_ensemblr(command), "{command}");
        }
    }
}
