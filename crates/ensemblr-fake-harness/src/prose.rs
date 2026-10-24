//! Made-up text: the tokens a `tokens` block streams and the lines a
//! `{"lines": n}` result holds. A token is one word and what follows it;
//! a sentence runs 8 to 16 words, a paragraph 3 to 5 sentences.

use std::fmt::Write as _;

use crate::rng::Rng;
use crate::words::WORDS;

/// Where a block of made-up text stands.
#[derive(Debug, Default)]
pub(crate) struct Prose {
    /// Words left in this sentence; 0 before the next one starts.
    words: u64,
    /// Sentences left in this paragraph; 0 before the next one starts.
    sentences: u64,
}

impl Prose {
    /// Appends one token to `text`. The `last` token of a block ends its
    /// sentence and leaves no space behind.
    pub(crate) fn push_token(&mut self, rng: &mut Rng, text: &mut String, last: bool) {
        if self.sentences == 0 {
            self.sentences = rng.between(3, 5);
        }
        let starts = self.words == 0;
        if starts {
            self.words = rng.between(8, 16);
        }
        push_word(text, word(rng), starts);
        self.words -= 1;
        if last {
            text.push('.');
        } else if self.words > 0 {
            text.push(' ');
        } else {
            self.sentences -= 1;
            text.push_str(if self.sentences == 0 { ".\n\n" } else { ". " });
        }
    }
}

/// `count` lines of test output, such as `test parser::case_17 ... ok`.
pub(crate) fn lines(rng: &mut Rng, count: u32) -> String {
    let mut text = String::new();
    for line in 0..count {
        if line > 0 {
            text.push('\n');
        }
        let (module, case, number) = (word(rng), word(rng), rng.below(100));
        // Writing into a String can't fail.
        let _infallible = write!(text, "test {module}::{case}_{number} ... ok");
    }
    text
}

fn word(rng: &mut Rng) -> &'static str {
    WORDS
        .get(rng.index(WORDS.len()))
        .copied()
        .unwrap_or("value")
}

/// Appends `word`, capitalised when it `starts` a sentence.
fn push_word(text: &mut String, word: &str, starts: bool) {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) if starts => {
            text.push(first.to_ascii_uppercase());
            text.push_str(chars.as_str());
        }
        _ => text.push_str(word),
    }
}

#[cfg(test)]
mod tests {
    use super::{Prose, lines};
    use crate::rng::Rng;

    #[test]
    fn prose_is_sentences_in_paragraphs() {
        let mut rng = Rng::new(3);
        let mut prose = Prose::default();
        let mut text = String::new();

        for token in 0..400 {
            prose.push_token(&mut rng, &mut text, token == 399);
        }

        assert_eq!(text.split_whitespace().count(), 400);
        assert!(text.starts_with(|c: char| c.is_ascii_uppercase()));
        assert!(text.ends_with('.') && !text.ends_with(' '));
        let paragraphs: Vec<&str> = text.split("\n\n").collect();
        assert!(paragraphs.len() > 2, "{text}");
        for sentence in paragraphs[0].split(". ") {
            let words = sentence.trim_end_matches('.').split(' ').count();
            assert!((8..=16).contains(&words), "{sentence:?}");
        }
    }

    #[test]
    fn lines_read_like_test_output() {
        let text = lines(&mut Rng::new(1), 3);

        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(
            lines
                .iter()
                .all(|line| line.starts_with("test ") && line.ends_with(" ... ok"))
        );
        assert_eq!(super::lines(&mut Rng::new(1), 0), "");
    }
}
