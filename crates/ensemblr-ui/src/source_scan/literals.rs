//! The string literals of Rust source, read for the scans.

/// Every string literal in `code`, with the line it starts on: plain and
/// raw strings, past comments, char literals and lifetimes. A `\n` escape
/// reads as a line break and a `\` at a line's end joins the next line, as
/// the compiler reads them; other escapes keep their character.
#[must_use]
pub fn string_literals(code: &str) -> Vec<(usize, String)> {
    let mut scan = Literals {
        chars: code.chars().collect(),
        i: 0,
        line: 1,
        found: Vec::new(),
    };
    while scan.i < scan.chars.len() {
        scan.step();
    }
    scan.found
}

/// [`string_literals`]' place in the code it reads.
struct Literals {
    chars: Vec<char>,
    i: usize,
    line: usize,
    found: Vec<(usize, String)>,
}

impl Literals {
    /// The character at `k`, `\0` past the end.
    fn at(&self, k: usize) -> char {
        self.chars.get(k).copied().unwrap_or('\0')
    }

    /// Reads past one character, comment or literal.
    fn step(&mut self) {
        let (c, next) = (self.at(self.i), self.at(self.i + 1));
        let after_ident = self
            .i
            .checked_sub(1)
            .is_some_and(|before| matches!(self.at(before), c if c.is_alphanumeric() || c == '_'));
        match c {
            '\n' => {
                self.line += 1;
                self.i += 1;
            }
            '/' if next == '/' => self.line_comment(),
            '/' if next == '*' => self.block_comment(),
            '\'' => self.char_or_lifetime(),
            'r' if matches!(next, '"' | '#') && !after_ident => self.raw_string(),
            '"' => self.plain_string(),
            _ => self.i += 1,
        }
    }

    /// Reads past a `//` comment, up to its line break.
    fn line_comment(&mut self) {
        while self.i < self.chars.len() && self.at(self.i) != '\n' {
            self.i += 1;
        }
    }

    /// Reads past a `/* */` comment, counting its lines.
    fn block_comment(&mut self) {
        self.i += 2;
        while self.i < self.chars.len() && !(self.at(self.i) == '*' && self.at(self.i + 1) == '/') {
            self.line += usize::from(self.at(self.i) == '\n');
            self.i += 1;
        }
        self.i += 2;
    }

    /// A char literal is two or three wide unescaped; a lifetime isn't closed.
    fn char_or_lifetime(&mut self) {
        let i = self.i;
        self.i += match (self.at(i + 1), self.at(i + 2)) {
            ('\\', _) => (i + 2..self.chars.len())
                .find(|&end| self.at(end) == '\'')
                .map_or(1, |end| end - i + 1),
            (_, '\'') => 3,
            _ => 1,
        };
    }

    /// Reads a raw string and records its text; an `r` that opens none is
    /// read past.
    fn raw_string(&mut self) {
        let i = self.i;
        let hashes = (i + 1..self.chars.len())
            .take_while(|&k| self.at(k) == '#')
            .count();
        let open = i + 1 + hashes;
        if self.at(open) != '"' {
            self.i += 1;
            return;
        }
        let close = (open + 1..self.chars.len())
            .find(|&k| self.at(k) == '"' && (1..=hashes).all(|h| self.at(k + h) == '#'))
            .unwrap_or(self.chars.len());
        let text: String = self
            .chars
            .get(open + 1..close)
            .unwrap_or_default()
            .iter()
            .collect();
        self.found.push((self.line, text.clone()));
        self.line += text.matches('\n').count();
        self.i = close + 1 + hashes;
    }

    /// Reads a plain string and records its text, its escapes read.
    fn plain_string(&mut self) {
        let start = self.line;
        let mut text = String::new();
        self.i += 1;
        while self.i < self.chars.len() && self.at(self.i) != '"' {
            let c = self.at(self.i);
            if c != '\\' {
                self.line += usize::from(c == '\n');
                text.push(c);
                self.i += 1;
                continue;
            }
            match self.at(self.i + 1) {
                '\n' => {
                    self.line += 1;
                    self.i += 2;
                    while self.at(self.i).is_whitespace() {
                        self.line += usize::from(self.at(self.i) == '\n');
                        self.i += 1;
                    }
                    continue;
                }
                'n' => text.push('\n'),
                other => text.push(other),
            }
            self.i += 2;
        }
        self.found.push((start, text));
        self.i += 1;
    }
}
