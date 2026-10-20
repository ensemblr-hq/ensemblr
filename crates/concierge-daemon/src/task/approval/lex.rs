//! Splitting a shell command into words and operators, roughly as the
//! shell does: quotes and backslashes are taken away, `$(...)` and
//! backticks are kept aside as scripts of their own, comments and the
//! bodies of here-documents are skipped.

use std::ops::Range;

/// One word of a shell command.
#[derive(Debug, Clone, Default)]
pub(super) struct Word {
    /// The word as the shell reads it: without its quotes and backslashes.
    /// An expansion, such as `$HOME` or `$(pwd)`, stays as written.
    pub(super) text: String,
    /// The word as written, quotes included.
    pub(super) raw: String,
    /// Where the word is in the command.
    pub(super) span: Range<usize>,
    /// Whether the word has an expansion outside single quotes, so what it
    /// says isn't known until the shell runs it.
    pub(super) dynamic: bool,
    /// Whether the word has an unquoted brace, so the shell may expand it
    /// into several words.
    pub(super) braces: bool,
    /// Where in `text` an unquoted `*`, `?` or `[` makes the word a glob.
    pub(super) globs: Vec<usize>,
    /// The scripts the word runs: its command substitutions.
    pub(super) scripts: Vec<String>,
}

/// An operator that ends a simple command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Op {
    /// `&&`: what follows runs only if the command before succeeded.
    And,
    /// Anything else that ends a command: `;`, `&`, `|`, `||`, a newline.
    Next,
    /// `(`, which starts a subshell.
    Open,
    /// `)`, which ends one.
    Close,
}

#[derive(Debug, Clone)]
pub(super) enum Token {
    Word(Word),
    Op(Op),
    /// A redirection, such as `>` or `2>&1`. The word after it is what it
    /// redirects to, not an argument.
    Redirect,
}

/// The words and operators of `script`, or `None` when the lexer lost its
/// place in it, so nothing it read can be trusted.
pub(super) fn lex(script: &str) -> Option<Vec<Token>> {
    let mut lexer = Lexer {
        src: script,
        pos: 0,
        tokens: Vec::new(),
        heredocs: Vec::new(),
        delimiter: None,
    };
    lexer.run();
    // Every position the lexer moves to is meant to fall between
    // characters; one that doesn't means a slice of it came out empty.
    lexer
        .src
        .is_char_boundary(lexer.pos)
        .then_some(lexer.tokens)
}

struct Lexer<'a> {
    src: &'a str,
    pos: usize,
    tokens: Vec<Token>,
    /// Here-documents whose bodies start at the next newline: each one's
    /// delimiter, and whether its lines lose their leading tabs (`<<-`).
    heredocs: Vec<(String, bool)>,
    /// Set when the next word is a here-document's delimiter: whether it
    /// came after `<<-`.
    delimiter: Option<bool>,
}

impl<'a> Lexer<'a> {
    /// `range` of the script, or nothing when it doesn't fall between
    /// characters; [`lex`] then gives up on the whole script.
    fn slice(&self, range: Range<usize>) -> &'a str {
        self.src.get(range).unwrap_or_default()
    }

    fn rest(&self) -> &'a str {
        self.slice(self.pos..self.src.len())
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn peek_second(&self) -> Option<char> {
        self.rest().chars().nth(1)
    }

    fn bump(&mut self) -> Option<char> {
        let character = self.peek()?;
        self.pos += character.len_utf8();
        Some(character)
    }

    fn op(&mut self, op: Op) {
        self.tokens.push(Token::Op(op));
    }

    fn run(&mut self) {
        while self.src.is_char_boundary(self.pos)
            && let Some(character) = self.peek()
        {
            match character {
                ' ' | '\t' | '\r' => self.pos += 1,
                '\\' if self.peek_second() == Some('\n') => self.pos += 2,
                '\n' => {
                    self.pos += 1;
                    self.op(Op::Next);
                    self.skip_heredocs();
                }
                '#' => {
                    self.pos = self
                        .rest()
                        .find('\n')
                        .map_or(self.src.len(), |at| self.pos + at);
                }
                ';' | '|' => {
                    self.pos += 1;
                    self.op(Op::Next);
                }
                '&' => {
                    self.pos += 1;
                    match self.peek() {
                        Some('&') => {
                            self.pos += 1;
                            self.op(Op::And);
                        }
                        Some('>') => self.redirect(),
                        _ => self.op(Op::Next),
                    }
                }
                '(' => {
                    self.pos += 1;
                    self.op(Op::Open);
                }
                ')' => {
                    self.pos += 1;
                    self.op(Op::Close);
                }
                '<' | '>' if self.peek_second() == Some('(') => self.process_substitution(),
                '<' | '>' => self.redirect(),
                _ => self.word(),
            }
        }
    }

    fn redirect(&mut self) {
        let rest = self.rest();
        let heredoc = rest.starts_with("<<") && !rest.starts_with("<<<");
        let stripped = rest.starts_with("<<-");
        let length = ["<<<", "<<-", ">>", "<<", "<&", ">&", "<>", ">|"]
            .iter()
            .find(|operator| rest.starts_with(*operator))
            .map_or(1, |operator| operator.len());
        self.pos += length;
        if heredoc {
            self.delimiter = Some(stripped);
        }
        self.tokens.push(Token::Redirect);
    }

    /// `<(...)` or `>(...)`: a word whose script runs alongside.
    fn process_substitution(&mut self) {
        let start = self.pos;
        self.pos += 2;
        let script = self.capture();
        let raw = self.slice(start..self.pos).to_owned();
        self.tokens.push(Token::Word(Word {
            text: raw.clone(),
            raw,
            span: start..self.pos,
            dynamic: true,
            scripts: vec![script],
            ..Word::default()
        }));
    }

    fn word(&mut self) {
        let start = self.pos;
        let mut word = Word::default();
        while let Some(character) = self.peek() {
            match character {
                ' ' | '\t' | '\r' | '\n' | ';' | '&' | '|' | '(' | ')' => break,
                '<' | '>' => {
                    // A number right before a redirection is the file
                    // descriptor it redirects, as in `2>/dev/null`.
                    let raw = self.slice(start..self.pos);
                    if !raw.is_empty() && raw.bytes().all(|byte| byte.is_ascii_digit()) {
                        self.redirect();
                        return;
                    }
                    break;
                }
                '\\' => {
                    self.pos += 1;
                    match self.bump() {
                        Some('\n') | None => {}
                        Some(escaped) => word.text.push(escaped),
                    }
                }
                '\'' => {
                    self.pos += 1;
                    self.single_quoted(&mut word);
                }
                '"' => {
                    self.pos += 1;
                    self.double_quoted(&mut word);
                }
                '$' => self.dollar(&mut word),
                '`' => {
                    self.pos += 1;
                    self.backticks(&mut word);
                }
                '*' | '?' | '[' => {
                    word.globs.push(word.text.len());
                    word.text.push(character);
                    self.pos += 1;
                }
                '{' | '}' => {
                    word.braces = true;
                    word.text.push(character);
                    self.pos += 1;
                }
                _ => {
                    word.text.push(character);
                    self.pos += character.len_utf8();
                }
            }
        }
        if self.pos == start {
            // Nothing this lexer reads as a word: skip the character.
            self.bump();
            return;
        }
        word.span = start..self.pos;
        word.raw.push_str(self.slice(start..self.pos));
        if let Some(stripped) = self.delimiter.take() {
            self.heredocs.push((word.text.clone(), stripped));
        }
        self.tokens.push(Token::Word(word));
    }

    fn single_quoted(&mut self, word: &mut Word) {
        let end = self
            .rest()
            .find('\'')
            .map_or(self.src.len(), |at| self.pos + at);
        word.text.push_str(self.slice(self.pos..end));
        self.pos = (end + 1).min(self.src.len());
    }

    fn double_quoted(&mut self, word: &mut Word) {
        while let Some(character) = self.peek() {
            match character {
                '"' => {
                    self.pos += 1;
                    return;
                }
                '\\' => {
                    self.pos += 1;
                    match self.peek() {
                        Some(escaped @ ('$' | '`' | '"' | '\\')) => {
                            self.pos += 1;
                            word.text.push(escaped);
                        }
                        Some('\n') => self.pos += 1,
                        _ => word.text.push('\\'),
                    }
                }
                '$' => self.dollar(word),
                '`' => {
                    self.pos += 1;
                    self.backticks(word);
                }
                _ => {
                    word.text.push(character);
                    self.pos += character.len_utf8();
                }
            }
        }
    }

    /// At a `$`: a parameter, a command substitution, arithmetic, an
    /// ANSI-C string, or just a dollar sign.
    fn dollar(&mut self, word: &mut Word) {
        let start = self.pos;
        self.pos += 1;
        match self.peek() {
            Some('(') => {
                self.pos += 1;
                let arithmetic = self.peek() == Some('(');
                let inner = self.capture();
                if !arithmetic {
                    word.scripts.push(inner);
                }
            }
            Some('{') => {
                self.pos = self
                    .rest()
                    .find('}')
                    .map_or(self.src.len(), |at| self.pos + at + 1);
            }
            Some('\'') => {
                self.pos += 1;
                self.ansi_c_quoted(word);
                return;
            }
            Some(character) if character.is_ascii_alphanumeric() || character == '_' => {
                let length = self
                    .rest()
                    .find(|character: char| {
                        !(character.is_ascii_alphanumeric() || character == '_')
                    })
                    .unwrap_or(self.rest().len());
                self.pos += length;
            }
            Some('@' | '*' | '#' | '?' | '-' | '$' | '!') => self.pos += 1,
            _ => {
                word.text.push('$');
                return;
            }
        }
        word.dynamic = true;
        word.text.push_str(self.slice(start..self.pos));
    }

    /// The inside of `$'...'`, its escapes kept as written.
    fn ansi_c_quoted(&mut self, word: &mut Word) {
        while let Some(character) = self.bump() {
            match character {
                '\'' => return,
                '\\' => {
                    if let Some(escaped) = self.bump() {
                        word.text.push(escaped);
                    }
                }
                _ => word.text.push(character),
            }
        }
    }

    /// After an opening backtick: the script up to the closing one.
    fn backticks(&mut self, word: &mut Word) {
        let mut inner = String::new();
        while let Some(character) = self.bump() {
            match character {
                '`' => break,
                '\\' => match self.bump() {
                    Some(escaped @ ('`' | '\\' | '$')) => inner.push(escaped),
                    Some(other) => {
                        inner.push('\\');
                        inner.push(other);
                    }
                    None => {}
                },
                _ => inner.push(character),
            }
        }
        word.text.push('`');
        word.text.push_str(&inner);
        word.text.push('`');
        word.scripts.push(inner);
        word.dynamic = true;
    }

    /// After an opening parenthesis: everything up to the one that closes
    /// it, with quotes and nested parentheses skipped over.
    fn capture(&mut self) -> String {
        let start = self.pos;
        let mut depth = 1_usize;
        while let Some(character) = self.bump() {
            match character {
                '\\' => {
                    self.bump();
                }
                '\'' => {
                    self.pos = self
                        .rest()
                        .find('\'')
                        .map_or(self.src.len(), |at| self.pos + at + 1);
                }
                '"' => self.skip_double_quoted(),
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return self.slice(start..self.pos.saturating_sub(1)).to_owned();
                    }
                }
                _ => {}
            }
        }
        self.slice(start..self.src.len()).to_owned()
    }

    fn skip_double_quoted(&mut self) {
        while let Some(character) = self.bump() {
            match character {
                '"' => return,
                '\\' => {
                    self.bump();
                }
                _ => {}
            }
        }
    }

    /// After a newline: the bodies of the here-documents started on the
    /// line before, which are data, not commands.
    fn skip_heredocs(&mut self) {
        for (delimiter, stripped) in std::mem::take(&mut self.heredocs) {
            while !self.rest().is_empty() {
                let rest = self.rest();
                let (line, length) = rest.find('\n').map_or((rest, rest.len()), |at| {
                    (rest.get(..at).unwrap_or(rest), at + 1)
                });
                let line = if stripped {
                    line.trim_start_matches('\t')
                } else {
                    line
                };
                let done = line.trim_end_matches('\r') == delimiter;
                self.pos += length;
                if done {
                    break;
                }
            }
        }
    }
}
