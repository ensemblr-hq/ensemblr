//! A quote-aware lexer that follows bash (the plan's §1.1.1 "Lexing"):
//! single quotes make everything literal; double quotes suppress operators
//! but still expand `$(`, backticks and `$NAME`; a backslash outside quotes
//! escapes the next character and `\`+newline joins lines; `#` at the start
//! of a word starts a comment.
//!
//! [`LexMode::Strict`] refuses, each with its own reason, what the
//! read-only classifier can't vouch for: command and process substitution,
//! arithmetic expansion (`$((…))`, `$[…]`), ANSI-C quoting, zsh's `$~x`
//! switches and `=name` words (see `zsh`), any `${…}` but the plain forms
//! `parameter` allows, a line continuation (bash joins it before it reads
//! any token, so it can hide one), heredocs, subshells and groups, a
//! background `&`, an assignment at a command's head, an unterminated quote
//! and a redirection with no target.
//! [`LexMode::Tolerant`] fails only past `MAX_NESTING`: it reads what it
//! can for the deny lists and the heavy classifier, splitting what Strict
//! refuses into more segments, so `echo $(gh pr merge 1)` and a heredoc's
//! body are read as commands too (a heredoc may feed a shell).

mod parameter;

use super::zsh;

/// How deep substitutions, subshells and nested `${…}` may go, in either
/// mode: the lexer recurses on each, and a stack overflow aborts the daemon.
const MAX_NESTING: u32 = 32;

/// How strict the lexer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LexMode {
    /// The read-only classifier's: refuses what it can't vouch for.
    Strict,
    /// The deny lists' and the heavy classifier's: fails only past
    /// `MAX_NESTING`.
    Tolerant,
}

/// One command between separators.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Segment {
    /// Its words, quotes removed.
    pub words: Vec<Word>,
    /// Its redirections, in order.
    pub redirects: Vec<Redirect>,
    /// For a segment read from a heredoc's body, the command that opened the
    /// heredoc; `None` for every other segment.
    pub heredoc_opener: Option<Box<Segment>>,
    /// It was read inside a `$(…)` or backtick substitution, which the
    /// shell runs even where the text around it is data.
    pub substituted: bool,
}

/// One word of a command.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent facts about a word, each read on its own"
)]
pub struct Word {
    /// Its text, quotes removed; an expansion keeps its `$` spelling.
    pub text: String,
    /// It can expand into a flag, so a guarded command denies it (Q15): an
    /// unquoted expansion anywhere (it splits into words), or an expansion,
    /// glob or brace expansion with no literal text before it, or only a
    /// `-`.
    pub opaque: bool,
    /// It holds an expansion or a glob, wherever: its text isn't what
    /// runs.
    pub expands: bool,
    /// Written without quotes, escapes or expansions.
    pub literal: bool,
    /// `NAME=value` (or `NAME+=value`), its name and `=` unquoted.
    pub assignment: bool,
}

/// A redirection and its target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redirect {
    /// The operator.
    pub op: RedirectOp,
    /// What it names: a file, a descriptor, a herestring's text or a
    /// heredoc's delimiter.
    pub target: Word,
}

/// What a redirection does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RedirectOp {
    /// `>`, `1>`, `&>`, `>&file`: writes its target.
    Write,
    /// `>>`, `&>>`: appends to it.
    Append,
    /// `>|`: writes it past `noclobber`.
    Clobber,
    /// `<>`: opens it to read and write.
    ReadWrite,
    /// `<`: reads it.
    Read,
    /// `>&2`, `2>&1`, `<&3`, `>&-`: duplicates or closes a descriptor.
    Duplicate,
    /// `<<<`: a herestring.
    HereString,
    /// `<<`, `<<-` (Tolerant only): a heredoc, named by its delimiter.
    HereDoc,
}

/// What the strict lexer refuses, and why: the sentence the model reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Violation {
    /// The sentence.
    pub message: &'static str,
}

const COMMAND_SUBSTITUTION: Violation = Violation {
    message: "Command substitution (`$(…)` or backticks) runs another command, which can't be \
              read ahead of time.",
};
const ARITHMETIC: Violation = Violation {
    message: "Arithmetic expansion (`$((…))` or `$[…]`) can run commands through array \
              subscripts.",
};
const PROCESS_SUBSTITUTION: Violation = Violation {
    message: "Process substitution (`<(…)` or `>(…)`) runs another command.",
};
const ANSI_C: Violation = Violation {
    message: "ANSI-C quoting (`$'…'`) can spell any character, a flag included.",
};
const LINE_CONTINUATION: Violation = Violation {
    message: "A backslash at the end of a line is refused; write the command on one line.",
};
const HEREDOC: Violation = Violation {
    message: "A heredoc (`<<`) feeds a command text that can't be read ahead of time; use a \
              herestring (`<<<`) or a file.",
};
const SUBSHELL: Violation = Violation {
    message: "Subshells and groups (`( … )`, `{ …; }`) are refused; run the commands one by one.",
};
const BACKGROUND: Violation = Violation {
    message: "A background job (`&`) is refused; run the command in the foreground.",
};
const ASSIGNMENT: Violation = Violation {
    message: "An assignment (`NAME=value`) at the head of a command is refused, whatever it \
              sets; run the command without it.",
};
const UNTERMINATED: Violation = Violation {
    message: "The command has an unterminated quote or expansion.",
};
const NO_TARGET: Violation = Violation {
    message: "A redirection has no target.",
};
const TOO_DEEP: Violation = Violation {
    message: "The command nests substitutions or groups too deeply to read.",
};

/// `command`'s segments, in order (a nested command's after the one it is
/// in, in Tolerant mode).
///
/// # Errors
///
/// A [`Violation`]: in [`LexMode::Strict`], or nesting past
/// `MAX_NESTING` in either mode.
pub fn lex(command: &str, mode: LexMode) -> Result<Vec<Segment>, Violation> {
    if mode == LexMode::Strict && command.contains("\\\n") {
        return Err(LINE_CONTINUATION);
    }
    let mut lexer = Lexer::new(command.as_bytes(), mode);
    lexer.list(Close::End)?;
    Ok(lexer.out)
}

/// What ends a list of commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Close {
    /// The end of the input.
    End,
    /// A `)`: a command or process substitution, or a subshell.
    Paren,
}

/// A heredoc whose body starts at the next newline.
struct PendingHeredoc {
    /// The delimiter that ends the body.
    delimiter: String,
    /// Leading tabs are stripped from each line (`<<-`).
    tabs: bool,
    /// The delimiter was quoted (`<<'EOF'`), so the body expands nothing.
    quoted: bool,
    /// The command that opened it, known once that command's segment ends.
    opener: Option<Box<Segment>>,
}

struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
    mode: LexMode,
    out: Vec<Segment>,
    /// Heredocs whose bodies start at the next newline.
    heredocs: Vec<PendingHeredoc>,
    /// How many backtick substitutions the lexer is inside.
    backticks: u32,
    /// How many command substitutions the lexer is inside.
    substitutions: u32,
    /// How many lists the lexer is inside, a nested lexer's included.
    depth: u32,
}

impl<'a> Lexer<'a> {
    const fn new(src: &'a [u8], mode: LexMode) -> Self {
        Self {
            src,
            pos: 0,
            mode,
            out: Vec::new(),
            heredocs: Vec::new(),
            backticks: 0,
            substitutions: 0,
            depth: 0,
        }
    }

    const fn strict(&self) -> bool {
        matches!(self.mode, LexMode::Strict)
    }

    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn at(&self, offset: usize) -> Option<u8> {
        self.src.get(self.pos + offset).copied()
    }

    /// The input from the cursor on.
    fn rest(&self) -> &'a [u8] {
        self.slice(self.pos..)
    }

    /// The input over `range`, as far as it reaches.
    fn slice(&self, range: impl std::slice::SliceIndex<[u8], Output = [u8]>) -> &'a [u8] {
        self.src.get(range).unwrap_or_default()
    }

    /// Fails with `violation` in Strict mode.
    const fn refuse(&self, violation: Violation) -> Result<(), Violation> {
        if self.strict() {
            Err(violation)
        } else {
            Ok(())
        }
    }

    /// Reads commands up to `close`, pushing each segment as it ends;
    /// refuses past `MAX_NESTING` lists deep.
    fn list(&mut self, close: Close) -> Result<(), Violation> {
        if self.depth >= MAX_NESTING {
            return Err(TOO_DEEP);
        }
        self.depth += 1;
        let listed = self.commands(close);
        self.depth -= 1;
        listed
    }

    fn commands(&mut self, close: Close) -> Result<(), Violation> {
        let mut segment = Segment::default();
        while let Some(byte) = self.peek() {
            if self.step(byte, close, &mut segment)? {
                return Ok(());
            }
        }
        self.push(&mut segment)
    }

    /// Reads what starts with `byte` into `segment`; `true` once it ended
    /// the list.
    fn step(&mut self, byte: u8, close: Close, segment: &mut Segment) -> Result<bool, Violation> {
        match byte {
            b' ' | b'\t' => self.pos += 1,
            b'\n' | b';' | b'&' | b'|' => self.separator(byte, segment)?,
            b'<' | b'>' => self.redirect(segment)?,
            b'(' | b')' => return self.paren(byte, close, segment),
            b'`' if self.backticks > 0 => {
                self.push(segment)?;
                return Ok(true);
            }
            b'#' => {
                while self.peek().is_some_and(|byte| byte != b'\n') {
                    self.pos += 1;
                }
            }
            _ => self.command_word(segment)?,
        }
        Ok(false)
    }

    /// A separator, or the `&>` that starts a redirection, the cursor on
    /// `byte`.
    fn separator(&mut self, byte: u8, segment: &mut Segment) -> Result<(), Violation> {
        match (byte, self.at(1)) {
            (b'&', Some(b'>')) => return self.redirect(segment),
            (b'&', Some(b'&')) | (b'|', Some(b'|' | b'&')) => self.pos += 2,
            (b'&', _) => {
                self.refuse(BACKGROUND)?;
                self.pos += 1;
            }
            _ => self.pos += 1,
        }
        self.push(segment)?;
        if byte == b'\n' {
            self.bodies()?;
        }
        Ok(())
    }

    /// A `(` or `)`, the cursor on `byte`; `true` when it closes the list.
    fn paren(&mut self, byte: u8, close: Close, segment: &mut Segment) -> Result<bool, Violation> {
        self.pos += 1;
        if byte == b')' && close == Close::Paren {
            self.push(segment)?;
            return Ok(true);
        }
        self.refuse(SUBSHELL)?;
        self.push(segment)?;
        if byte == b'(' {
            self.list(Close::Paren)?;
        }
        Ok(false)
    }

    /// A word of the command, or the descriptor a redirection starts with.
    fn command_word(&mut self, segment: &mut Segment) -> Result<(), Violation> {
        let Some(word) = self.word()? else {
            return Ok(());
        };
        let descriptor = word.literal
            && word.text.bytes().all(|byte| byte.is_ascii_digit())
            && matches!(self.peek(), Some(b'<' | b'>'));
        if descriptor {
            self.redirect(segment)
        } else {
            segment.words.push(word);
            Ok(())
        }
    }

    /// Ends `segment`: pushes it if it has anything, after Strict's checks
    /// on its head.
    fn push(&mut self, segment: &mut Segment) -> Result<(), Violation> {
        let mut segment = std::mem::take(segment);
        segment.substituted = self.substitutions > 0;
        if segment.words.is_empty() && segment.redirects.is_empty() {
            return Ok(());
        }
        if let Some(head) = segment.words.first() {
            if head.assignment {
                self.refuse(ASSIGNMENT)?;
            }
            if head.literal && matches!(head.text.as_str(), "{" | "}") {
                self.refuse(SUBSHELL)?;
            }
        }
        for heredoc in self
            .heredocs
            .iter_mut()
            .filter(|heredoc| heredoc.opener.is_none())
        {
            heredoc.opener = Some(Box::new(segment.clone()));
        }
        self.out.push(segment);
        Ok(())
    }

    /// Reads the bodies of the heredocs the line just ended opened, each
    /// line lexed as commands of its own (Tolerant only: Strict refuses
    /// heredocs).
    fn bodies(&mut self) -> Result<(), Violation> {
        for heredoc in std::mem::take(&mut self.heredocs) {
            let PendingHeredoc {
                delimiter,
                tabs,
                quoted,
                opener,
            } = heredoc;
            while self.pos < self.src.len() {
                let rest = self.rest();
                let line = rest.split(|&byte| byte == b'\n').next().unwrap_or_default();
                self.pos += (line.len() + 1).min(rest.len());
                let content = if tabs {
                    let tabs = line.iter().take_while(|&&byte| byte == b'\t').count();
                    line.get(tabs..).unwrap_or_default()
                } else {
                    line
                };
                if content == delimiter.as_bytes() {
                    break;
                }
                self.nested(line, opener.as_deref(), quoted)?;
            }
        }
        Ok(())
    }

    /// Lexes `src` on its own, tolerantly, adding its segments, each marked
    /// with `opener` when `src` is a heredoc body line, but for the
    /// substitutions of an unquoted body, which the shell runs; it fails only
    /// past `MAX_NESTING`, counting the lists it is inside.
    fn nested(
        &mut self,
        src: &[u8],
        opener: Option<&Segment>,
        quoted: bool,
    ) -> Result<(), Violation> {
        let mut lexer = Lexer::new(src, LexMode::Tolerant);
        lexer.depth = self.depth;
        lexer.list(Close::End)?;
        if let Some(opener) = opener {
            for segment in lexer
                .out
                .iter_mut()
                .filter(|segment| quoted || !segment.substituted)
            {
                segment.heredoc_opener = Some(Box::new(opener.clone()));
            }
        }
        self.out.append(&mut lexer.out);
        Ok(())
    }

    /// Reads one redirection at the cursor, and its target.
    fn redirect(&mut self, segment: &mut Segment) -> Result<(), Violation> {
        let rest = self.rest();
        let operators: [(&[u8], RedirectOp); 11] = [
            (b"&>>", RedirectOp::Append),
            (b"&>", RedirectOp::Write),
            (b"<<<", RedirectOp::HereString),
            (b"<<", RedirectOp::HereDoc),
            (b"<>", RedirectOp::ReadWrite),
            (b"<&", RedirectOp::Duplicate),
            (b">>", RedirectOp::Append),
            (b">|", RedirectOp::Clobber),
            (b">&", RedirectOp::Duplicate),
            (b"<", RedirectOp::Read),
            (b">", RedirectOp::Write),
        ];
        if rest.starts_with(b"<(") || rest.starts_with(b">(") {
            self.refuse(PROCESS_SUBSTITUTION)?;
            self.pos += 2;
            return self.list(Close::Paren);
        }
        let Some((spelled, op)) = operators
            .into_iter()
            .find(|(spelled, _)| rest.starts_with(spelled))
        else {
            self.pos += 1;
            return Ok(());
        };
        self.pos += spelled.len();
        let tabs = op == RedirectOp::HereDoc && self.peek() == Some(b'-');
        if op == RedirectOp::HereDoc {
            self.refuse(HEREDOC)?;
            if tabs {
                self.pos += 1;
            }
        }
        while matches!(self.peek(), Some(b' ' | b'\t')) {
            self.pos += 1;
        }
        let target = match self.peek() {
            None | Some(b'\n' | b';' | b'&' | b'|' | b'<' | b'>' | b'(' | b')') => None,
            Some(_) => self.word()?,
        };
        let Some(target) = target else {
            return self.refuse(NO_TARGET);
        };
        let descriptor = !target.text.is_empty()
            && target
                .text
                .trim_end_matches('-')
                .bytes()
                .all(|byte| byte.is_ascii_digit());
        let op = match op {
            RedirectOp::Duplicate if !descriptor && spelled == b">&" => RedirectOp::Write,
            RedirectOp::Duplicate if !descriptor => RedirectOp::Read,
            RedirectOp::HereDoc => {
                self.heredocs.push(PendingHeredoc {
                    delimiter: target.text.clone(),
                    tabs,
                    quoted: !target.literal,
                    opener: None,
                });
                op
            }
            op => op,
        };
        segment.redirects.push(Redirect { op, target });
        Ok(())
    }

    /// Reads one word at the cursor; `None` when it holds nothing (a line
    /// continuation).
    fn word(&mut self) -> Result<Option<Word>, Violation> {
        let mut word = Build::new();
        while let Some(byte) = self.peek() {
            if !self.word_part(byte, &mut word)? {
                break;
            }
        }
        Ok(word.started.then(|| word.finish()))
    }

    /// Reads what starts with `byte` into `word`; `false` where the word
    /// ends.
    fn word_part(&mut self, byte: u8, word: &mut Build) -> Result<bool, Violation> {
        match byte {
            b' ' | b'\t' | b'\n' | b';' | b'&' | b'|' | b'<' | b'>' | b')' => return Ok(false),
            b'(' => {
                self.refuse(SUBSHELL)?;
                return Ok(false);
            }
            b'`' if self.backticks > 0 => return Ok(false),
            b'`' => self.backtick(word, false)?,
            b'=' if !word.started && zsh::names_command(self.at(1)) => {
                self.refuse(zsh::EQUALS_EXPANSION)?;
                word.plain(byte);
                self.pos += 1;
            }
            b'\\' => self.escape(word),
            b'\'' => self.single(word)?,
            b'"' => self.double(word)?,
            b'$' => self.dollar(word, false)?,
            _ => {
                word.plain(byte);
                self.pos += 1;
            }
        }
        Ok(true)
    }

    /// A backslash outside quotes, the cursor on it: the next character is
    /// literal, and a newline joins the lines.
    fn escape(&mut self, word: &mut Build) {
        self.pos += 1;
        match self.peek() {
            Some(b'\n') => self.pos += 1,
            Some(escaped) => {
                word.quoted(escaped);
                self.pos += 1;
            }
            None => {}
        }
    }

    /// A single-quoted string, the cursor on its opening quote.
    fn single(&mut self, word: &mut Build) -> Result<(), Violation> {
        self.pos += 1;
        word.mark_quoted();
        let rest = self.rest();
        if let Some((text, _)) = rest
            .iter()
            .position(|&byte| byte == b'\'')
            .and_then(|end| rest.split_at_checked(end))
        {
            word.text.extend_from_slice(text);
            self.pos += text.len() + 1;
            Ok(())
        } else {
            self.refuse(UNTERMINATED)?;
            word.text.extend_from_slice(rest);
            self.pos = self.src.len();
            Ok(())
        }
    }

    /// A double-quoted string, the cursor on its opening quote.
    fn double(&mut self, word: &mut Build) -> Result<(), Violation> {
        self.pos += 1;
        word.mark_quoted();
        loop {
            let Some(byte) = self.peek() else {
                return self.refuse(UNTERMINATED);
            };
            match byte {
                b'"' => {
                    self.pos += 1;
                    return Ok(());
                }
                b'\\' => match self.at(1) {
                    Some(b'\n') => self.pos += 2,
                    Some(escaped @ (b'$' | b'`' | b'"' | b'\\')) => {
                        word.quoted(escaped);
                        self.pos += 2;
                    }
                    _ => {
                        word.quoted(byte);
                        self.pos += 1;
                    }
                },
                b'$' => self.dollar(word, true)?,
                b'`' => self.backtick(word, true)?,
                _ => {
                    word.quoted(byte);
                    self.pos += 1;
                }
            }
        }
    }
}

/// The expansions: substitutions, `$` and `${…}`.
impl Lexer<'_> {
    /// A backtick substitution, the cursor on its opening backtick.
    fn backtick(&mut self, word: &mut Build, quoted: bool) -> Result<(), Violation> {
        self.refuse(COMMAND_SUBSTITUTION)?;
        self.pos += 1;
        self.backticks += 1;
        self.substitutions += 1;
        let listed = self.list(Close::End);
        self.substitutions -= 1;
        self.backticks -= 1;
        listed?;
        if self.peek() == Some(b'`') {
            self.pos += 1;
        }
        word.expansion(b"`...`", quoted);
        Ok(())
    }

    /// What follows a `$` into `word`, inside double quotes if `quoted`, the
    /// cursor on it. Tolerant mode reads what is inside `$[…]` as commands,
    /// and `$~x`, `$=x` and `$^x` are plain `$` there.
    fn dollar(&mut self, word: &mut Build, quoted: bool) -> Result<(), Violation> {
        match self.at(1) {
            Some(b'\'') if !quoted => self.ansi_c(word),
            Some(b'"') if !quoted => {
                self.pos += 1;
                self.double(word)
            }
            Some(b'(') if self.at(2) == Some(b'(') => self.arithmetic(word, quoted),
            Some(b'(') => self.substitution(word, quoted),
            Some(b'{') => self.parameter(word, quoted),
            Some(b'[') if self.strict() => Err(ARITHMETIC),
            Some(b'~' | b'=' | b'^') if self.strict() => Err(zsh::PARAMETER_FLAGS),
            _ => {
                self.variable(word, quoted);
                Ok(())
            }
        }
    }

    /// A `$(…)` substitution into `word`, inside double quotes if `quoted`,
    /// the cursor on its `$`.
    fn substitution(&mut self, word: &mut Build, quoted: bool) -> Result<(), Violation> {
        self.refuse(COMMAND_SUBSTITUTION)?;
        self.pos += 2;
        self.substitutions += 1;
        let listed = self.list(Close::Paren);
        self.substitutions -= 1;
        listed?;
        word.expansion(b"$(...)", quoted);
        Ok(())
    }

    /// `$'…'`, the cursor on its `$`. An escape that names a control
    /// character is read as it; a code (`\x41`, `\101`, `\u0041`) stays as
    /// its letters, since Strict mode refuses the quoting whole.
    fn ansi_c(&mut self, word: &mut Build) -> Result<(), Violation> {
        self.refuse(ANSI_C)?;
        self.pos += 2;
        word.mark_quoted();
        while let Some(byte) = self.peek() {
            self.pos += 1;
            match byte {
                b'\'' => break,
                b'\\' => {
                    if let Some(escaped) = self.peek() {
                        word.quoted(unescaped(escaped));
                        self.pos += 1;
                    }
                }
                _ => word.quoted(byte),
            }
        }
        Ok(())
    }

    /// `$((…))` into `word`, inside double quotes if `quoted`, the cursor on
    /// its `$`. One that doesn't close with `))` is what bash takes it for, a
    /// substitution holding a subshell.
    fn arithmetic(&mut self, word: &mut Build, quoted: bool) -> Result<(), Violation> {
        self.refuse(ARITHMETIC)?;
        let open = self.pos + 3;
        let Some(end) = self.arithmetic_end(open) else {
            return self.substitution(word, quoted);
        };
        self.substitutions_in(self.slice(open..end))?;
        self.pos = end + 2;
        word.expansion(b"$((...))", quoted);
        Ok(())
    }

    /// Where the `))` closing a `$((` whose body starts at `open` is; `None`
    /// when the parentheses close apart, or not at all.
    fn arithmetic_end(&self, open: usize) -> Option<usize> {
        let end = self.closing(open, b')', 0)?;
        (self.src.get(end + 1) == Some(&b')')).then_some(end)
    }

    /// Where `close` (`)`, `"` or a backtick) ends what starts at `at`, past
    /// the parentheses, quoted text and substitutions inside it, so a `)` one
    /// of them holds closes nothing. It only looks for the end, in one pass:
    /// lexing here would read each nested level twice.
    ///
    /// # Arguments
    ///
    /// * `at` - Where the body starts.
    /// * `close` - The byte that ends it.
    /// * `depth` - How many quotes and substitutions it is inside.
    ///
    /// # Returns
    ///
    /// Where `close` is, or `None` when the input ends first or nests past
    /// `MAX_NESTING`.
    fn closing(&self, mut at: usize, close: u8, depth: u32) -> Option<usize> {
        if depth > MAX_NESTING {
            return None;
        }
        let quoted = close == b'"';
        let mut parens = 0_u32;
        while let Some(&byte) = self.src.get(at) {
            match byte {
                _ if byte == close && parens == 0 => return Some(at),
                b'\\' => at += 1,
                b'$' if self.src.get(at + 1) == Some(&b'(') => {
                    at = self.closing(at + 2, b')', depth + 1)?;
                }
                b'`' => at = self.closing(at + 1, b'`', depth + 1)?,
                b'"' if !quoted => at = self.closing(at + 1, b'"', depth + 1)?,
                b'\'' if !quoted => {
                    at += 1 + self
                        .slice(at + 1..)
                        .iter()
                        .position(|&next| next == b'\'')?;
                }
                b'(' if !quoted => parens += 1,
                b')' if !quoted => parens = parens.saturating_sub(1),
                _ => {}
            }
            at += 1;
        }
        None
    }

    /// Lexes `inner`, an expansion's body, on its own when it holds a
    /// substitution, so the commands it runs are read.
    fn substitutions_in(&mut self, inner: &[u8]) -> Result<(), Violation> {
        if inner.windows(2).any(|pair| pair == b"$(") || inner.contains(&b'`') {
            self.nested(inner, None, false)?;
        }
        Ok(())
    }

    /// `$NAME`, `$1`, `$@` and the like, the cursor on the `$`; a `$` that
    /// starts none of them is itself.
    fn variable(&mut self, word: &mut Build, quoted: bool) {
        let start = self.pos;
        match self.at(1) {
            Some(byte) if byte == b'_' || byte.is_ascii_alphabetic() => {
                self.pos += 1 + parameter::name_len(self.slice(self.pos + 1..));
            }
            Some(byte) if byte.is_ascii_digit() || b"@*#?$!-".contains(&byte) => self.pos += 2,
            _ => {
                if quoted {
                    word.quoted(b'$');
                } else {
                    word.unquoted(b'$');
                }
                self.pos += 1;
                return;
            }
        }
        word.expansion(self.slice(start..self.pos), quoted);
    }

    /// Where the `}` closing a `${…}` whose body starts at `open` is, if
    /// the input has it.
    fn parameter_end(&self, open: usize) -> Option<usize> {
        let mut depth = 1_u32;
        let mut cursor = open;
        while let Some(&byte) = self.src.get(cursor) {
            match byte {
                b'\\' => cursor += 1,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(cursor);
                    }
                }
                _ => {}
            }
            cursor += 1;
        }
        None
    }

    /// A `${…}` parameter expansion, the cursor on its `$`.
    fn parameter(&mut self, word: &mut Build, quoted: bool) -> Result<(), Violation> {
        let start = self.pos;
        let open = self.pos + 2;
        let Some(end) = self.parameter_end(open) else {
            self.refuse(UNTERMINATED)?;
            self.nested(self.slice(open..), None, false)?;
            word.expansion(self.slice(start..), quoted);
            self.pos = self.src.len();
            return Ok(());
        };
        let inner = self.slice(open..end);
        if !parameter::readable(inner) {
            self.refuse(parameter::UNREADABLE)?;
        }
        self.substitutions_in(inner)?;
        word.expansion(self.slice(start..=end), quoted);
        self.pos = end + 1;
        Ok(())
    }
}

/// The byte that `$'…'` reads `\` and `escaped` as: the control character for a
/// letter that names one, and otherwise `escaped` itself.
const fn unescaped(escaped: u8) -> u8 {
    match escaped {
        b'a' => 0x07,
        b'b' => 0x08,
        b'e' | b'E' => 0x1b,
        b'f' => 0x0c,
        b'n' => b'\n',
        b'r' => b'\r',
        b't' => b'\t',
        b'v' => 0x0b,
        other => other,
    }
}

/// A word as it is read.
struct Build {
    text: Vec<u8>,
    started: bool,
    literal: bool,
    /// An unquoted expansion: the word splits.
    splits: bool,
    /// Where the first expansion or glob is, in `text`.
    expands_at: Option<usize>,
    /// Where an unquoted `[` is: a glob if a `]` follows.
    bracket: Option<usize>,
    /// Where an unquoted `{` is: a brace expansion if `,` or `..` and a `}`
    /// follow.
    brace: Option<usize>,
    name: Name,
}

/// How far the word reads as `NAME=`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Name {
    Start,
    Letters,
    Plus,
    Assigned,
    Not,
}

impl Build {
    const fn new() -> Self {
        Self {
            text: Vec::new(),
            started: false,
            literal: true,
            splits: false,
            expands_at: None,
            bracket: None,
            brace: None,
            name: Name::Start,
        }
    }

    fn unquoted(&mut self, byte: u8) {
        self.started = true;
        self.text.push(byte);
        let name_byte = byte == b'_' || byte.is_ascii_alphanumeric();
        self.name = match (self.name, byte) {
            (Name::Start, _) if byte == b'_' || byte.is_ascii_alphabetic() => Name::Letters,
            (Name::Letters, _) if name_byte => Name::Letters,
            (Name::Letters, b'+') => Name::Plus,
            (Name::Letters | Name::Plus, b'=') | (Name::Assigned, _) => Name::Assigned,
            _ => Name::Not,
        };
    }

    /// A byte outside quotes that isn't an escape or an expansion: a glob's,
    /// a bracket's or a brace's is marked where it is.
    fn plain(&mut self, byte: u8) {
        match byte {
            b'*' | b'?' => self.expands_here(),
            b'[' => {
                self.bracket.get_or_insert(self.text.len());
            }
            b'{' => {
                self.brace.get_or_insert(self.text.len());
            }
            _ => {}
        }
        self.unquoted(byte);
    }

    fn quoted(&mut self, byte: u8) {
        self.mark_quoted();
        self.text.push(byte);
    }

    fn mark_quoted(&mut self) {
        self.started = true;
        self.literal = false;
        if self.name != Name::Assigned {
            self.name = Name::Not;
        }
    }

    fn expands_here(&mut self) {
        self.literal = false;
        self.expands_at.get_or_insert(self.text.len());
    }

    /// An expansion spelled `spelled`; unquoted, the word splits.
    fn expansion(&mut self, spelled: &[u8], quoted: bool) {
        self.mark_quoted();
        self.expands_here();
        self.splits |= !quoted;
        self.text.extend_from_slice(spelled);
    }

    fn finish(self) -> Word {
        let bytes = self.text.as_slice();
        let after = |at: usize| bytes.get(at + 1..).unwrap_or_default();
        let mut at = self.expands_at;
        let mut earliest = |candidate: usize| {
            at = Some(at.map_or(candidate, |at| at.min(candidate)));
        };
        if let Some(bracket) = self.bracket
            && after(bracket).contains(&b']')
        {
            earliest(bracket);
        }
        if let Some(brace) = self.brace
            && let Some(inner) = after(brace).split(|&byte| byte == b'}').next()
            && inner.len() < after(brace).len()
            && (inner.contains(&b',') || inner.windows(2).any(|pair| pair == b".."))
        {
            earliest(brace);
        }
        let opaque = self.splits
            || at.is_some_and(|at| {
                let prefix = bytes.get(..at).unwrap_or_default();
                prefix.is_empty() || prefix.starts_with(b"-")
            });
        Word {
            expands: self.splits || at.is_some(),
            literal: self.literal && at.is_none(),
            assignment: self.name == Name::Assigned,
            opaque,
            text: String::from_utf8_lossy(bytes).into_owned(),
        }
    }
}
#[cfg(test)]
mod tests;
