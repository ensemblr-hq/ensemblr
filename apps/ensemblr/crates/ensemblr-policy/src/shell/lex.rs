//! A quote-aware lexer that follows bash (the plan's §1.1.1 "Lexing"):
//! single quotes make everything literal; double quotes suppress operators
//! but still expand `$(`, backticks and `$NAME`; a backslash outside quotes
//! escapes the next character and `\`+newline joins lines; `#` at the start
//! of a word starts a comment.
//!
//! [`LexMode::Strict`] refuses, each with its own reason, what the
//! read-only classifier can't vouch for: command and process substitution,
//! arithmetic expansion, ANSI-C quoting, a value transformation, heredocs,
//! subshells and groups, a background `&`, an assignment at a command's
//! head, an unterminated quote and a redirection with no target.
//! [`LexMode::Tolerant`] never fails: it reads what it can for the deny
//! lists and the heavy classifier, splitting what Strict refuses into more
//! segments, so `echo $(gh pr merge 1)` and a heredoc's body are read as
//! commands too (a heredoc may feed a shell).

/// How strict the lexer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LexMode {
    /// The read-only classifier's: refuses what it can't vouch for.
    Strict,
    /// The deny lists' and the heavy classifier's: never fails.
    Tolerant,
}

/// One command between separators.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Segment {
    /// Its words, quotes removed.
    pub words: Vec<Word>,
    /// Its redirections, in order.
    pub redirects: Vec<Redirect>,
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
    message: "Arithmetic expansion (`$((…))`) can run commands through array subscripts.",
};
const PROCESS_SUBSTITUTION: Violation = Violation {
    message: "Process substitution (`<(…)` or `>(…)`) runs another command.",
};
const ANSI_C: Violation = Violation {
    message: "ANSI-C quoting (`$'…'`) can spell any character, a flag included.",
};
const TRANSFORMATION: Violation = Violation {
    message: "A value transformation (`${name@…}`) can run what the value holds.",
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

/// `command`'s segments, in order (a nested command's after the one it is
/// in, in Tolerant mode).
///
/// # Errors
///
/// A [`Violation`], in [`LexMode::Strict`] only.
pub fn lex(command: &str, mode: LexMode) -> Result<Vec<Segment>, Violation> {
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

struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
    mode: LexMode,
    out: Vec<Segment>,
    /// Heredocs whose bodies start at the next newline: the delimiter, and
    /// whether leading tabs are stripped (`<<-`).
    heredocs: Vec<(String, bool)>,
    /// How many backtick substitutions the lexer is inside.
    backticks: u32,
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

    /// Fails with `violation` in Strict mode.
    const fn refuse(&self, violation: Violation) -> Result<(), Violation> {
        if self.strict() {
            Err(violation)
        } else {
            Ok(())
        }
    }

    /// Reads commands up to `close`, pushing each segment as it ends.
    fn list(&mut self, close: Close) -> Result<(), Violation> {
        let mut segment = Segment::default();
        while let Some(byte) = self.peek() {
            match byte {
                b' ' | b'\t' => self.pos += 1,
                b'\n' => {
                    self.pos += 1;
                    self.push(&mut segment)?;
                    self.bodies();
                }
                b';' => {
                    self.pos += 1;
                    self.push(&mut segment)?;
                }
                b'&' => match self.at(1) {
                    Some(b'&') => {
                        self.pos += 2;
                        self.push(&mut segment)?;
                    }
                    Some(b'>') => self.redirect(&mut segment)?,
                    _ => {
                        self.refuse(BACKGROUND)?;
                        self.pos += 1;
                        self.push(&mut segment)?;
                    }
                },
                b'|' => {
                    self.pos += 1;
                    if matches!(self.peek(), Some(b'|' | b'&')) {
                        self.pos += 1;
                    }
                    self.push(&mut segment)?;
                }
                b'<' | b'>' => self.redirect(&mut segment)?,
                b'(' => {
                    self.refuse(SUBSHELL)?;
                    self.pos += 1;
                    self.push(&mut segment)?;
                    self.list(Close::Paren)?;
                }
                b')' => {
                    self.pos += 1;
                    if close == Close::Paren {
                        return self.push(&mut segment);
                    }
                    self.refuse(SUBSHELL)?;
                    self.push(&mut segment)?;
                }
                b'`' if self.backticks > 0 => return self.push(&mut segment),
                b'#' => {
                    while self.peek().is_some_and(|byte| byte != b'\n') {
                        self.pos += 1;
                    }
                }
                _ => {
                    let Some(word) = self.word()? else { continue };
                    let descriptor = word.literal
                        && word.text.bytes().all(|byte| byte.is_ascii_digit())
                        && matches!(self.peek(), Some(b'<' | b'>'));
                    if descriptor {
                        self.redirect(&mut segment)?;
                    } else {
                        segment.words.push(word);
                    }
                }
            }
        }
        self.push(&mut segment)
    }

    /// Ends `segment`: pushes it if it has anything, after Strict's checks
    /// on its head.
    fn push(&mut self, segment: &mut Segment) -> Result<(), Violation> {
        let segment = std::mem::take(segment);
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
        self.out.push(segment);
        Ok(())
    }

    /// Reads the bodies of the heredocs the line just ended opened, each
    /// line lexed as commands of its own (Tolerant only: Strict refuses
    /// heredocs).
    fn bodies(&mut self) {
        for (delimiter, tabs) in std::mem::take(&mut self.heredocs) {
            while self.pos < self.src.len() {
                let rest = &self.src[self.pos..];
                let end = rest.iter().position(|&byte| byte == b'\n');
                let line = &rest[..end.unwrap_or(rest.len())];
                self.pos += end.map_or(rest.len(), |end| end + 1);
                let content = if tabs {
                    let start = line.iter().position(|&byte| byte != b'\t');
                    &line[start.unwrap_or(line.len())..]
                } else {
                    line
                };
                if content == delimiter.as_bytes() {
                    break;
                }
                self.nested(line);
            }
        }
    }

    /// Lexes `src` on its own, tolerantly, adding its segments.
    fn nested(&mut self, src: &[u8]) {
        let mut lexer = Lexer::new(src, LexMode::Tolerant);
        // Tolerant never fails.
        let _ = lexer.list(Close::End);
        self.out.append(&mut lexer.out);
    }

    /// Reads one redirection at the cursor, and its target.
    fn redirect(&mut self, segment: &mut Segment) -> Result<(), Violation> {
        let rest = &self.src[self.pos..];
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
                self.heredocs.push((target.text.clone(), tabs));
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
            match byte {
                b' ' | b'\t' | b'\n' | b';' | b'&' | b'|' | b'<' | b'>' | b')' => break,
                b'(' => {
                    self.refuse(SUBSHELL)?;
                    break;
                }
                b'`' if self.backticks > 0 => break,
                b'`' => self.backtick(&mut word, false)?,
                b'\\' => {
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
                b'\'' => self.single(&mut word)?,
                b'"' => self.double(&mut word)?,
                b'$' => self.dollar(&mut word, false)?,
                b'*' | b'?' => {
                    word.expands_here();
                    word.unquoted(byte);
                    self.pos += 1;
                }
                b'[' => {
                    word.bracket.get_or_insert(word.text.len());
                    word.unquoted(byte);
                    self.pos += 1;
                }
                b'{' => {
                    word.brace.get_or_insert(word.text.len());
                    word.unquoted(byte);
                    self.pos += 1;
                }
                _ => {
                    word.unquoted(byte);
                    self.pos += 1;
                }
            }
        }
        Ok(word.started.then(|| word.finish()))
    }

    /// A single-quoted string, the cursor on its opening quote.
    fn single(&mut self, word: &mut Build) -> Result<(), Violation> {
        self.pos += 1;
        word.mark_quoted();
        let rest = &self.src[self.pos..];
        if let Some(end) = rest.iter().position(|&byte| byte == b'\'') {
            word.text.extend_from_slice(&rest[..end]);
            self.pos += end + 1;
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

    /// A backtick substitution, the cursor on its opening backtick.
    fn backtick(&mut self, word: &mut Build, quoted: bool) -> Result<(), Violation> {
        self.refuse(COMMAND_SUBSTITUTION)?;
        self.pos += 1;
        self.backticks += 1;
        self.list(Close::End)?;
        self.backticks -= 1;
        if self.peek() == Some(b'`') {
            self.pos += 1;
        }
        word.expansion(b"`...`", quoted);
        Ok(())
    }

    /// What follows a `$`, the cursor on it.
    fn dollar(&mut self, word: &mut Build, quoted: bool) -> Result<(), Violation> {
        match self.at(1) {
            Some(b'\'') if !quoted => {
                self.refuse(ANSI_C)?;
                self.pos += 2;
                word.mark_quoted();
                while let Some(byte) = self.peek() {
                    self.pos += 1;
                    match byte {
                        b'\'' => break,
                        b'\\' => {
                            if let Some(escaped) = self.peek() {
                                word.quoted(escaped);
                                self.pos += 1;
                            }
                        }
                        _ => word.quoted(byte),
                    }
                }
                Ok(())
            }
            Some(b'"') if !quoted => {
                self.pos += 1;
                self.double(word)
            }
            Some(b'(') if self.at(2) == Some(b'(') => {
                self.refuse(ARITHMETIC)?;
                self.pos += 3;
                let mut depth = 2_u32;
                while let Some(byte) = self.peek() {
                    self.pos += 1;
                    match byte {
                        b'(' => depth += 1,
                        b')' => depth -= 1,
                        _ => {}
                    }
                    if depth == 0 {
                        break;
                    }
                }
                word.expansion(b"$((...))", quoted);
                Ok(())
            }
            Some(b'(') => {
                self.refuse(COMMAND_SUBSTITUTION)?;
                self.pos += 2;
                self.list(Close::Paren)?;
                word.expansion(b"$(...)", quoted);
                Ok(())
            }
            Some(b'{') => self.parameter(word, quoted),
            Some(byte) if byte == b'_' || byte.is_ascii_alphabetic() => {
                let start = self.pos;
                self.pos += 1;
                while self
                    .peek()
                    .is_some_and(|byte| byte == b'_' || byte.is_ascii_alphanumeric())
                {
                    self.pos += 1;
                }
                word.expansion(&self.src[start..self.pos], quoted);
                Ok(())
            }
            Some(byte) if byte.is_ascii_digit() || b"@*#?$!-".contains(&byte) => {
                word.expansion(&self.src[self.pos..self.pos + 2], quoted);
                self.pos += 2;
                Ok(())
            }
            _ => {
                if quoted {
                    word.quoted(b'$');
                } else {
                    word.unquoted(b'$');
                }
                self.pos += 1;
                Ok(())
            }
        }
    }

    /// A `${…}` parameter expansion, the cursor on its `$`.
    fn parameter(&mut self, word: &mut Build, quoted: bool) -> Result<(), Violation> {
        let start = self.pos;
        let open = self.pos + 2;
        let mut depth = 1_u32;
        let mut end = None;
        let mut cursor = open;
        while let Some(&byte) = self.src.get(cursor) {
            match byte {
                b'\\' => cursor += 1,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(cursor);
                        break;
                    }
                }
                _ => {}
            }
            cursor += 1;
        }
        let Some(end) = end else {
            self.refuse(UNTERMINATED)?;
            let inner = &self.src[open.min(self.src.len())..];
            self.nested(inner);
            word.expansion(&self.src[start..], quoted);
            self.pos = self.src.len();
            return Ok(());
        };
        let inner = &self.src[open..end];
        let runs = |needle: &[u8]| inner.windows(needle.len()).any(|window| window == needle);
        if runs(b"$(") || inner.contains(&b'`') {
            self.refuse(COMMAND_SUBSTITUTION)?;
        }
        if runs(b"<(") || runs(b">(") {
            self.refuse(PROCESS_SUBSTITUTION)?;
        }
        if let [.., b'@', operator] = inner
            && operator.is_ascii_alphabetic()
        {
            self.refuse(TRANSFORMATION)?;
        }
        if runs(b"$(") || inner.contains(&b'`') {
            self.nested(inner);
        }
        word.expansion(&self.src[start..=end], quoted);
        self.pos = end + 1;
        Ok(())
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
        let text = String::from_utf8_lossy(&self.text).into_owned();
        let mut at = self.expands_at;
        let mut earliest = |candidate: usize| {
            at = Some(at.map_or(candidate, |at| at.min(candidate)));
        };
        if let Some(bracket) = self.bracket
            && text[bracket + 1..].contains(']')
        {
            earliest(bracket);
        }
        if let Some(brace) = self.brace
            && let Some(close) = text[brace + 1..].find('}')
        {
            let inner = &text[brace + 1..brace + 1 + close];
            if inner.contains(',') || inner.contains("..") {
                earliest(brace);
            }
        }
        let opaque = self.splits
            || at.is_some_and(|at| {
                let prefix = &text[..at];
                prefix.is_empty() || prefix.starts_with('-')
            });
        Word {
            expands: self.splits || at.is_some(),
            literal: self.literal && at.is_none(),
            assignment: self.name == Name::Assigned,
            opaque,
            text,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LexMode, RedirectOp, Segment, lex};

    fn words(command: &str) -> Vec<Vec<String>> {
        lex(command, LexMode::Strict)
            .unwrap()
            .into_iter()
            .map(|segment| segment.words.into_iter().map(|word| word.text).collect())
            .collect()
    }

    fn tolerant(command: &str) -> Vec<Segment> {
        lex(command, LexMode::Tolerant).unwrap()
    }

    #[test]
    fn quotes_and_escapes_come_off_the_words() {
        assert_eq!(
            words(r#"grep -n "a b" 'c;d' e\ f"#),
            [["grep", "-n", "a b", "c;d", "e f"]]
        );
        assert_eq!(words("cat a\\\nb"), [["cat", "ab"]]);
        assert_eq!(
            words("ls # rm -rf /\npwd"),
            [vec!["ls".to_owned()], vec!["pwd".to_owned()]]
        );
        assert_eq!(words("echo a#b"), [["echo", "a#b"]]);
    }

    #[test]
    fn separators_split_segments() {
        let segments = words("a && b || c | d |& e ; f\ng");
        assert_eq!(segments.len(), 7);
    }

    #[test]
    fn a_descriptor_before_a_redirection_is_not_a_word() {
        let segments = lex("cmd 2>/dev/null x2>y 2>&1", LexMode::Strict).unwrap();
        let segment = &segments[0];
        let texts: Vec<&str> = segment
            .words
            .iter()
            .map(|word| word.text.as_str())
            .collect();
        assert_eq!(texts, ["cmd", "x2"]);
        let ops: Vec<RedirectOp> = segment
            .redirects
            .iter()
            .map(|redirect| redirect.op)
            .collect();
        assert_eq!(
            ops,
            [RedirectOp::Write, RedirectOp::Write, RedirectOp::Duplicate]
        );
    }

    #[test]
    fn opaque_words_are_those_that_can_become_a_flag() {
        let opaque = |command: &str| -> Vec<bool> {
            lex(command, LexMode::Strict).unwrap()[0]
                .words
                .iter()
                .map(|word| word.opaque)
                .collect()
        };
        assert_eq!(
            opaque(r#"c *.rs ./*.rs src/*.rs -* "$X" "x$X" $X x$X {a,b} '*' [ab] [ x{a"#),
            [
                false, true, false, false, true, true, false, true, true, true, false, true, false,
                false
            ]
        );
    }

    #[test]
    fn tolerant_reads_inside_what_strict_refuses() {
        let heads = |command: &str| -> Vec<String> {
            tolerant(command)
                .into_iter()
                .filter_map(|segment| segment.words.first().map(|word| word.text.clone()))
                .collect()
        };
        assert!(heads("echo $(gh pr merge 1)").contains(&"gh".to_owned()));
        assert!(heads("echo \"`git push -f`\"").contains(&"git".to_owned()));
        assert!(heads("(cd x && cargo test) &").contains(&"cargo".to_owned()));
        assert!(heads("bash <<'EOF'\ndon't\ngit rebase main\nEOF\nls").contains(&"git".to_owned()));
        assert!(heads("cat 'unterminated && rm").contains(&"cat".to_owned()));
    }

    #[test]
    fn strict_refuses_what_it_cant_read() {
        for command in [
            "echo $(id)",
            "echo `id`",
            "echo $((1+1))",
            "diff <(a) b",
            "echo $'\\x2d'",
            "echo ${x@P}",
            "cat <<EOF\nx\nEOF",
            "(ls)",
            "{ ls; }",
            "sleep 1 &",
            "FOO=1 ls",
            "echo 'open",
            "echo >",
            "echo \"${x:-$(id)}\"",
        ] {
            assert!(
                lex(command, LexMode::Strict).is_err(),
                "{command} lexed strictly"
            );
        }
    }
}
