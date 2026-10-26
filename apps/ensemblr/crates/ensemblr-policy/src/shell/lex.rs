//! A quote-aware lexer that follows bash (the plan's §1.1.1 "Lexing"):
//! single quotes make everything literal; double quotes suppress operators
//! but still expand `$(`, backticks and `$NAME`; a backslash outside quotes
//! escapes the next character and `\`+newline joins lines; `#` at the start
//! of a word starts a comment; an unterminated quote is a violation.
//!
//! Builder A writes it and may add fields and variants: only this crate
//! reads its output.

/// How strict the lexer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LexMode {
    /// The read-only classifier's: command and process substitution,
    /// ANSI-C quoting (`$'…'`), heredocs, subshells and groups, a
    /// background `&` and an assignment in head position are violations,
    /// each with its own reason.
    Strict,
    /// The deny lists' and the heavy classifier's: it reads what it can
    /// and never fails on what Strict refuses.
    Tolerant,
}

/// One command between separators.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Segment {
    /// Its words, quotes removed, redirections kept as words.
    pub words: Vec<Word>,
}

/// One word of a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    /// Its text, quotes removed.
    pub text: String,
    /// Its first unquoted character is a glob (`*`, `?`, `[`), an
    /// expansion (`$…`) or a brace expansion (`{a,b}`): it can expand into
    /// a flag, so a guarded command denies it (Q15).
    pub opaque: bool,
}

/// What the strict lexer refuses, and why: the sentence the model reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// The sentence.
    pub message: String,
}

/// `command`'s segments, in order.
///
/// # Errors
///
/// A [`Violation`]: an unterminated quote in either mode, and in
/// [`LexMode::Strict`] anything the read-only classifier can't vouch for.
#[expect(
    clippy::unimplemented,
    reason = "phase 11 step 0: Builder A implements"
)]
pub fn lex(command: &str, mode: LexMode) -> Result<Vec<Segment>, Violation> {
    let _ = (command, mode);
    unimplemented!("phase 11, Builder A")
}
