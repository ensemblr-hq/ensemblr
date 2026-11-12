//! How `#` reads what follows it, so the row meant comes first: digits
//! (`#42`) find pull request and GitHub issue 42, then the numbers that
//! start with them; a Linear key (`ENG-12`, `eng-12`, or a team's `eng`)
//! finds Linear identifiers first; anything else matches identifiers and
//! titles. Each finds the text in identifiers and titles last, so nothing
//! that matches is lost.

use super::references::{Reference, ReferenceKind};

/// What was typed after `#`, lowercased and read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Query {
    /// Nothing: every row, in source order.
    All,
    /// Digits only.
    Number(String),
    /// A Linear key's shape: letters and digits that start with a letter,
    /// then perhaps `-` and digits.
    LinearKey(String),
    /// Anything else.
    Text(String),
}

impl Query {
    /// Reads `typed`.
    pub(crate) fn parse(typed: &str) -> Self {
        let typed = typed.trim().to_lowercase();
        if typed.is_empty() {
            Self::All
        } else if typed.chars().all(|c| c.is_ascii_digit()) {
            Self::Number(typed)
        } else if is_linear_key(&typed) {
            Self::LinearKey(typed)
        } else {
            Self::Text(typed)
        }
    }

    /// How well `row` matches, best first (`0`); `None` when it doesn't.
    pub(crate) fn tier(&self, row: &Reference) -> Option<u8> {
        match self {
            Self::All => Some(0),
            Self::Number(digits) => match row.number() {
                Some(number) if number == digits => Some(0),
                Some(number) if number.starts_with(digits.as_str()) => Some(1),
                _ => holds(row, digits).then_some(2),
            },
            Self::LinearKey(key) => {
                let identifier = row.identifier.to_lowercase();
                let linear = row.kind == ReferenceKind::LinearIssue;
                if linear && identifier == *key {
                    Some(0)
                } else if linear && identifier.starts_with(&team_prefix(key)) {
                    Some(1)
                } else {
                    holds(row, key).then_some(2)
                }
            }
            Self::Text(text) => holds(row, text).then_some(0),
        }
    }
}

/// Whether `typed` has a Linear key's shape: `eng`, `eng-`, `eng-12`.
fn is_linear_key(typed: &str) -> bool {
    let (team, number) = typed.split_once('-').unwrap_or((typed, ""));
    team.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && team.chars().all(|c| c.is_ascii_alphanumeric())
        && number.chars().all(|c| c.is_ascii_digit())
}

/// What a Linear identifier that `key` names the start of begins with: a
/// team key alone (`eng`) means its issues (`eng-`).
fn team_prefix(key: &str) -> String {
    if key.contains('-') {
        key.to_owned()
    } else {
        format!("{key}-")
    }
}

/// Whether `text`, lowercased, is in `row`'s identifier or title.
fn holds(row: &Reference, text: &str) -> bool {
    row.identifier.to_lowercase().contains(text) || row.title.to_lowercase().contains(text)
}
