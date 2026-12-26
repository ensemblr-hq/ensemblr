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
use super::words::{dispatch, is_data, words};

/// The CLI's program names: `ensemblr`, and `ensemblr-cli`, which the macOS
/// bundle ships it as (`packaging/macos/ensemblr-sign.sh`).
const PROGRAMS: &[&str] = &["ensemblr", "ensemblr-cli"];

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

/// `within` as `dispatch` reads a script: `Some` when it runs `ensemblr`.
fn nested(script: &str, depth: u8) -> Option<()> {
    within(script, depth).then_some(())
}

/// Whether `command`, whose shell nesting is `depth` deep, runs `ensemblr`.
fn within(command: &str, depth: u8) -> bool {
    lex(command, LexMode::Tolerant).is_ok_and(|segments| {
        segments.iter().any(|segment| {
            !is_data(segment) && dispatch(&words(segment), depth, nested, program, named).is_some()
        })
    })
}

/// Whether the program `name` is the CLI.
fn program(name: &str, _args: &[&str]) -> Option<()> {
    PROGRAMS.contains(&name).then_some(())
}

/// Whether `text`, a string `env -S` splits by rules of its own, names the
/// CLI: how it runs it can't be read.
fn named(text: &str) -> Option<()> {
    text.contains("ensemblr").then_some(())
}

#[cfg(test)]
mod tests {
    use super::runs_ensemblr;

    #[test]
    fn the_cli_is_found_behind_wrappers_and_inside_shells() {
        for command in [
            "ensemblr integrations export infisical",
            "/Applications/Ensemblr.app/Contents/MacOS/ensemblr-cli status",
            "/usr/local/bin/ensemblr session approve s1 r1",
            "env FOO=1 ensemblr status",
            "timeout 5 ensemblr status",
            "timeout -s KILL 5 ensemblr status",
            "flock /tmp/l -c 'ensemblr status'",
            "flock /tmp/l -c 'ensemblr;true'",
            "flock /tmp/l -c'ensemblr;true'",
            "flock /tmp/l --command='true;ensemblr'",
            "flock /tmp/l --command 'ensemblr&'",
            "flock /tmp/l -c ensemblr",
            "env '/opt/My Tools/ensemblr' status",
            "nohup /opt/a=b/ensemblr status",
            "env -S '-u X ensemblr status'",
            "env -S 'ensemblr status'",
            r"env -S 'ensemblr-cli\_status'",
            "env -S 'ensemblr #' status",
            r#"env -S '"ensemblr"' status"#,
            r#"env -S'"ensemblr"' status"#,
            r#"env --split-string='"ensemblr"' status"#,
            r#"env -S 'ens"emblr" #' status"#,
            "timeout -k 5 60 ensemblr status",
            "flock -n /tmp/l ensemblr status",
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
            "ensemblr-cli-docs --help",
            "echo ensemblr",
            "ls ~/Ensemblr",
            "ensemblr-daemon --help",
            "git log --grep ensemblr",
            r"env -S 'echo\_hi'",
            r#"env -S '"echo" #' hi"#,
            "flock /tmp/l -c 'true;echo'",
            "flock /tmp/ensemblr cat README.md",
            "flock -w 5 /tmp/ensemblr cat README.md",
            "flock --new /tmp/ensemblr cat README.md",
            "timeout --foreground 60 cat ensemblr",
            "sudo -u ensemblr ls",
            "sudo --user=ensemblr ls",
            "env --unset ensemblr ls",
        ] {
            assert!(!runs_ensemblr(command), "{command}");
        }
    }
}
