//! Splitting a shell command into words and operators, roughly as the
//! shell does: quotes and backslashes are taken away, `$(...)`, backticks
//! and arithmetic are kept aside as scripts of their own, comments are
//! skipped, and each here-document's body comes right after the word that
//! delimits it.

mod expand;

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
    /// The scripts the word runs: its command substitutions, and the
    /// insides of its arithmetic and parameter expansions, which can hold
    /// substitutions too.
    pub(super) scripts: Vec<String>,
}

impl Word {
    /// Whether nothing in the word is quoted or escaped.
    pub(super) fn bare(&self) -> bool {
        !self.dynamic && self.raw == self.text
    }
}

/// An operator between commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Op {
    /// `&&`: what follows runs only if the command before succeeded.
    And,
    /// `||`: what follows runs only if the command before failed.
    Or,
    /// `|` or `|&`: both sides run at once, in subshells.
    Pipe,
    /// `&`: the command before runs in the background.
    Background,
    /// `;`, `;;` or a newline.
    Seq,
    /// `(`, which starts a subshell.
    Open,
    /// `)`, which ends one.
    Close,
}

/// What a redirection does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Redirect {
    /// `<`, `<&` or `<>`: the command reads a file.
    Input,
    /// `<<` or `<<-`: the command reads the here-document that follows.
    HereDoc,
    /// `<<<`: the command reads the word that follows.
    HereString,
    /// Anything that writes.
    Output,
}

#[derive(Debug, Clone)]
pub(super) enum Token {
    Word(Word),
    Op(Op),
    /// A redirection. The word after it is what it redirects to, not an
    /// argument.
    Redirect(Redirect),
    /// The body of a here-document, right after its delimiter. `expands`
    /// says whether the shell expands `$(...)` in it: whether the delimiter
    /// is unquoted.
    Body {
        text: String,
        expands: bool,
    },
}

/// The words and operators of `script`, or `None` when the lexer lost its
/// place in it, so nothing it read can be trusted.
pub(super) fn lex(script: &str) -> Option<Vec<Token>> {
    let mut lexer = Lexer::new(script);
    lexer.run();
    // Every position the lexer moves to is meant to fall between
    // characters; one that doesn't means a slice of it came out empty.
    let lost = lexer.broken || !lexer.src.is_char_boundary(lexer.pos);
    (!lost).then_some(lexer.tokens)
}

/// How deep `$(...)` inside `$(...)` is lexed before the lexer gives up
/// on the script.
const MAX_NESTING: usize = 32;

/// The scripts the shell runs inside `text` when it expands it as in
/// double quotes, as it does an unquoted here-document's body.
pub(super) fn substitutions(text: &str) -> Vec<String> {
    let mut lexer = Lexer::new(text);
    let mut word = Word::default();
    while let Some(character) = lexer.peek() {
        match character {
            '\\' => lexer.pos += 1 + lexer.peek_second().map_or(0, char::len_utf8),
            '$' => lexer.dollar(&mut word),
            '`' => {
                lexer.pos += 1;
                lexer.backticks(&mut word);
            }
            _ => lexer.pos += character.len_utf8(),
        }
    }
    word.scripts
}

struct Lexer<'a> {
    src: &'a str,
    pos: usize,
    tokens: Vec<Token>,
    /// Set when the next word is a here-document's delimiter: whether it
    /// came after `<<-`, which strips leading tabs.
    heredoc: Option<bool>,
    /// Where the here-document bodies already read for the current line
    /// end, so the next one starts there and the lexer skips them at the
    /// line's end.
    bodies_end: Option<usize>,
    /// How many `$(...)` this lexer is inside.
    nesting: usize,
    /// For the lexer of a `$(...)`: how many `(` it is inside, so the
    /// first `)` past them closes the substitution.
    closer: Option<usize>,
    /// For the lexer of a `$(...)`: how many `case` commands are open in
    /// it, whose patterns end in a `)` that closes nothing.
    cases: usize,
    /// Set when the `)` closing the substitution was read.
    closed: bool,
    /// Set when a nested lexer lost its place, or nested too deep.
    broken: bool,
}

impl<'a> Lexer<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            pos: 0,
            tokens: Vec::new(),
            heredoc: None,
            bodies_end: None,
            nesting: 0,
            closer: None,
            cases: 0,
            closed: false,
            broken: false,
        }
    }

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

    fn op(&mut self, op: Op, length: usize) {
        self.pos += length;
        self.tokens.push(Token::Op(op));
    }

    fn run(&mut self) {
        while !self.closed
            && self.src.is_char_boundary(self.pos)
            && let Some(character) = self.peek()
        {
            let second = self.peek_second();
            match character {
                ' ' | '\t' | '\r' => self.pos += 1,
                '\\' if second == Some('\n') => self.pos += 2,
                '\n' => {
                    self.op(Op::Seq, 1);
                    if let Some(end) = self.bodies_end.take() {
                        self.pos = end.max(self.pos);
                    }
                }
                '#' => {
                    self.pos = self
                        .rest()
                        .find('\n')
                        .map_or(self.src.len(), |at| self.pos + at);
                }
                ';' | '|' | '&' => self.separator(character, second),
                '(' | ')' | '<' | '>' => self.bracket(character, second),
                _ => self.word(),
            }
        }
    }

    /// At `;`, `|` or `&`.
    fn separator(&mut self, character: char, second: Option<char>) {
        match (character, second) {
            (';', Some(';' | '&')) => self.op(Op::Seq, 2),
            (';', _) => self.op(Op::Seq, 1),
            ('|', Some('|')) => self.op(Op::Or, 2),
            ('|', Some('&')) => self.op(Op::Pipe, 2),
            ('|', _) => self.op(Op::Pipe, 1),
            ('&', Some('&')) => self.op(Op::And, 2),
            ('&', Some('>')) => {
                self.pos += 1;
                self.redirect();
            }
            _ => self.op(Op::Background, 1),
        }
    }

    /// At `(`, `)`, `<` or `>`.
    fn bracket(&mut self, character: char, second: Option<char>) {
        match (character, second) {
            // `((...))` where a command starts: arithmetic, or two
            // subshells, the way the shell reads it when it isn't
            // arithmetic. What is inside is read as a script, which finds
            // the commands of the second reading.
            ('(', Some('(')) => self.expansion_word(1),
            ('(', _) => {
                self.closer = self.closer.map(|depth| depth + 1);
                self.op(Op::Open, 1);
            }
            (')', _) if self.closer == Some(0) && self.cases == 0 => {
                self.pos += 1;
                self.closed = true;
            }
            (')', _) => {
                self.closer = self.closer.map(|depth| depth.saturating_sub(1));
                self.op(Op::Close, 1);
            }
            // `<(...)` or `>(...)`: a script that runs alongside.
            (_, Some('(')) => self.expansion_word(2),
            _ => self.redirect(),
        }
    }

    fn redirect(&mut self) {
        let rest = self.rest();
        let kind = if rest.starts_with("<<<") {
            Redirect::HereString
        } else if rest.starts_with("<<") {
            self.heredoc = Some(rest.starts_with("<<-"));
            Redirect::HereDoc
        } else if rest.starts_with('<') {
            Redirect::Input
        } else {
            Redirect::Output
        };
        let length = ["<<<", "<<-", ">>", "<<", "<&", ">&", "<>", ">|"]
            .iter()
            .find(|operator| rest.starts_with(*operator))
            .map_or(1, |operator| operator.len());
        self.pos += length;
        self.tokens.push(Token::Redirect(kind));
    }

    /// A word that is nothing but an expansion: `opening` characters, then
    /// a script up to the matching `)`.
    fn expansion_word(&mut self, opening: usize) {
        let start = self.pos;
        self.pos += opening;
        // Arithmetic has no here-documents, and a `<<` in it is a shift.
        let script = if opening == 1 {
            self.capture('(', ')')
        } else {
            self.substitution()
        };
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
        self.push_word(word);
    }

    /// Pushes a finished word, and after a here-document's delimiter, the
    /// body it delimits.
    fn push_word(&mut self, word: Word) {
        let command_starts = match self.tokens.last() {
            None | Some(Token::Op(_)) => true,
            Some(Token::Word(before)) => {
                matches!(
                    before.raw.as_str(),
                    "then" | "else" | "elif" | "do" | "{" | "!"
                )
            }
            Some(_) => false,
        };
        if self.closer.is_some() && command_starts {
            match word.raw.as_str() {
                "case" => self.cases += 1,
                "esac" => self.cases = self.cases.saturating_sub(1),
                _ => {}
            }
        }
        let heredoc = self.heredoc.take();
        let body = heredoc.map(|stripped| {
            let expands = word.raw == word.text;
            let text = self.heredoc_body(&word.text, stripped);
            Token::Body { text, expands }
        });
        self.tokens.push(Token::Word(word));
        self.tokens.extend(body);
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

    /// The body of a here-document delimited by `delimiter`: the lines
    /// after the current one, or after the bodies already read for it, up
    /// to the delimiter's own line. Marks them to be skipped at the line's
    /// end.
    fn heredoc_body(&mut self, delimiter: &str, stripped: bool) -> String {
        let line_end = self
            .rest()
            .find('\n')
            .map_or(self.src.len(), |at| self.pos + at + 1);
        let mut at = self.bodies_end.unwrap_or(line_end);
        let mut body = String::new();
        while let Some(rest) = self.src.get(at..).filter(|rest| !rest.is_empty()) {
            let (line, length) = rest.find('\n').map_or((rest, rest.len()), |end| {
                (rest.get(..end).unwrap_or(rest), end + 1)
            });
            at += length;
            let line = if stripped {
                line.trim_start_matches('\t')
            } else {
                line
            };
            if line.trim_end_matches('\r') == delimiter {
                break;
            }
            body.push_str(line);
            body.push('\n');
        }
        self.bodies_end = Some(at);
        body
    }
}
