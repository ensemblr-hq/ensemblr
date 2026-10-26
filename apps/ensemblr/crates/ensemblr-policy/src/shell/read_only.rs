//! The read-only bash classifier (the plan's §1.1.1): a strict lex, then
//! every segment against `RULES`, an allowlist that denies by default.
//! Interpreters and exec wrappers are refused at the head; plain readers
//! take any arguments; guarded commands deny their writing flags in every
//! spelling (`--flag=value`, abbreviated long names, single-dash clusters
//! scanned up to a value letter); `git`, `gh`, `just` and `sed` allow only
//! their reading forms. Every denial names its cause and ends with the
//! escape hatch ([`crate::reason`]).

use super::Denial;

/// Whether `command` only reads.
///
/// # Errors
///
/// The [`Denial`] of the first segment that doesn't.
#[expect(
    clippy::unimplemented,
    reason = "phase 11 step 0: Builder A implements"
)]
pub fn read_only(command: &str) -> Result<(), Denial> {
    let _ = command;
    unimplemented!("phase 11, Builder A")
}
