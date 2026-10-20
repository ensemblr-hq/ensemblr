//! Expansions inside a word: parameters, command substitutions,
//! arithmetic and ANSI-C strings.

use super::{Lexer, Word};

impl Lexer<'_> {
    /// At a `$`: a parameter, a command substitution, arithmetic, an
    /// ANSI-C string, or just a dollar sign.
    pub(super) fn dollar(&mut self, word: &mut Word) {
        let start = self.pos;
        self.pos += 1;
        match self.peek() {
            // `$(...)`, `$((...))`, `${...}` and `$[...]` all run what is
            // inside them as far as this reader is concerned: arithmetic
            // and parameters can hold command substitutions.
            Some('(') => {
                self.pos += 1;
                // `$((...))` is arithmetic, where `<<` is a shift; `$(...)`
                // is a script, which can hold a here-document.
                let inside = if self.peek() == Some('(') {
                    self.capture('(', ')')
                } else {
                    self.substitution()
                };
                word.scripts.push(inside);
            }
            Some('{') => {
                self.pos += 1;
                let inside = self.capture('{', '}');
                word.scripts.push(inside);
            }
            Some('[') => {
                self.pos += 1;
                let inside = self.capture('[', ']');
                word.scripts.push(inside);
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
    pub(super) fn backticks(&mut self, word: &mut Word) {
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

    /// After the `(` of `$(` or `<(`: the script up to the `)` that closes
    /// it. The script is lexed to find it, so a quote or a `)` in a
    /// here-document or a comment inside doesn't end it early.
    pub(super) fn substitution(&mut self) -> String {
        let start = self.pos;
        if self.nesting >= super::MAX_NESTING {
            self.broken = true;
            self.pos = self.src.len();
            return String::new();
        }
        let mut inner = Lexer::new(self.src);
        inner.pos = start;
        inner.nesting = self.nesting + 1;
        inner.closer = Some(0);
        inner.run();
        self.broken |= inner.broken || !self.src.is_char_boundary(inner.pos);
        // A here-document started inside, as in `x=$(cat <<EOF)`, has its
        // body on the lines after the `)`: the outer lexer skips it there.
        self.bodies_end = self.bodies_end.max(inner.bodies_end);
        self.pos = inner.pos;
        let end = if inner.closed {
            inner.pos.saturating_sub(1)
        } else {
            inner.pos
        };
        self.slice(start..end).to_owned()
    }

    /// After an `open`: everything up to the `close` that matches it, with
    /// quotes and nested pairs skipped over.
    pub(super) fn capture(&mut self, open: char, close: char) -> String {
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
                _ if character == open => depth += 1,
                _ if character == close => {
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
}
