//! Shell command lines, read without running them.
//!
//! - [`lex`] splits a command line the way bash would, quote-aware, into
//!   segments at `;`, `&&`, `||`, `|`, `|&` and newlines, each a list of
//!   words and redirections. [`LexMode::Strict`] refuses what the
//!   read-only classifier can't vouch for (substitutions, heredocs,
//!   subshells, background jobs, an assignment at the head);
//!   [`LexMode::Tolerant`] reads what it can, for the deny lists and the
//!   heavy classifier.
//! - [`read_only`] passes a command only if every segment is a reader the
//!   allowlist knows, in a reading form (the plan's §1.1.1). It denies by
//!   default; each denial names its cause, and the gate adds what to do
//!   instead.
//! - [`afk_denial`]: AFK's history deny list (merge, force-push, amend,
//!   rebase, pull, review-thread replies), recursing into `bash -c`,
//!   `sh -c` and `nix develop -c`. A guard against the model's habits, not
//!   a boundary.
//! - [`heavy`]: whether a command is one the compute queue holds (phase
//!   12's §4 list, `extraPatterns`, `exemptPatterns`; exempt wins).
//! - [`harness_launch`]: a Harness CLI started from a shell (`codex exec`,
//!   `codex review`, `claude -p`, `pi -p`), which the gate refuses in every
//!   mode and role (ADR 0235). A guard against the model's habits, not a
//!   boundary.
//! - [`runs_ensemblr`]: the `ensemblr` CLI on a line typed into a Dock
//!   shell, which `write_terminal` refuses (ADR 0237). The same kind of
//!   guard.
//! - [`dispatch`] reads what one segment's [`words()`] may run, behind
//!   wrappers such as `env` and `sudo` and inside shells, for the tolerant
//!   readers here and the daemon's pull request refresh (ADR 0275).
//!
//! The tests read `tests/fixtures/plan-bash.tsv`, `plan-zsh.tsv`,
//! `afk-bash.tsv`, `heavy.tsv` and `harness.tsv`:
//! `verdict<TAB>command<TAB>why`.

mod afk;
mod ensemblr_cli;
mod glab_words;
mod harness;
mod heavy;
pub mod lex;
mod read_only;
mod words;
mod zsh;

pub use afk::afk_denial;
pub use ensemblr_cli::runs_ensemblr;
pub use harness::{HarnessLaunch, harness_launch};
pub use heavy::{HeavyMatch, heavy};
pub use lex::{LexMode, Redirect, RedirectOp, Segment, Violation, Word, lex};
pub use read_only::read_only;
pub use words::{dispatch, words};

/// Why a command line is refused: the sentence the model reads, which
/// names the cause ("`sort -o` writes a file.").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Denial {
    /// The sentence.
    pub message: String,
}

impl Denial {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}
