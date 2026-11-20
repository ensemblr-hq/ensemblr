//! The links in a message the user typed: `http://` and `https://`
//! addresses, bare `www.` hosts, `mailto:` addresses and bare e-mail
//! addresses. A sentence's own punctuation after a link stays out of it:
//! a trailing `.`, `,`, `;`, `:`, `!`, `?` or quote, and a `)` or `]` that
//! closes nothing inside the link.

use std::ops::Range;

/// A link found in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Where it is in the text, in bytes.
    pub range: Range<usize>,
    /// Where it goes: the text itself, with `https://` before a bare
    /// `www.` host and `mailto:` before a bare e-mail address.
    pub href: String,
}

/// The schemes a link may start with, lowercase.
const SCHEMES: [&str; 3] = ["https://", "http://", "mailto:"];

/// The links in `text`, in order, none overlapping.
#[must_use]
pub fn find(text: &str) -> Vec<Found> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < text.len() {
        match link_at(text, at) {
            Some(link) => {
                at = link.range.end;
                found.push(link);
            }
            None => at += from(text, at).chars().next().map_or(1, char::len_utf8),
        }
    }
    found
}

/// `text` from byte `at`, or nothing past its end. Every byte this module
/// cuts at is a character's start: it only moves by whole characters.
fn from(text: &str, at: usize) -> &str {
    text.get(at..).unwrap_or_default()
}

/// The bytes `range` of `text`, or nothing when they aren't whole
/// characters.
fn part(text: &str, range: Range<usize>) -> &str {
    text.get(range).unwrap_or_default()
}

/// The link that starts at byte `at` of `text`, if one does.
fn link_at(text: &str, at: usize) -> Option<Found> {
    if !starts_word(text, at) {
        return None;
    }
    let rest = from(text, at);
    let lower = rest
        .chars()
        .take(8)
        .collect::<String>()
        .to_ascii_lowercase();
    let scheme = SCHEMES.iter().find(|scheme| lower.starts_with(**scheme));
    // Scanned to the run's end only where a link starts: at every word
    // start it would make a long unbroken line quadratic.
    if scheme.is_none() && !lower.starts_with("www.") {
        return email_at(text, at);
    }
    let end = at + trimmed(part(rest, 0..run(rest)));
    let link = part(text, at..end);
    if let Some(scheme) = scheme {
        let body = from(link, scheme.len());
        let valid = if *scheme == "mailto:" {
            is_email(body)
        } else {
            body.chars().next().is_some_and(char::is_alphanumeric)
        };
        return valid.then(|| Found {
            range: at..end,
            href: link.to_owned(),
        });
    }
    let host = link.split(['/', '?', '#']).next().unwrap_or_default();
    // A web host has a name under its `www.`: `www.localhost` isn't one.
    (is_domain(host) && host.split('.').count() >= 3).then(|| Found {
        range: at..end,
        href: format!("https://{link}"),
    })
}

/// A bare e-mail address starting at byte `at` of `text`.
fn email_at(text: &str, at: usize) -> Option<Found> {
    let rest = from(text, at);
    let local = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || "._%+-".contains(c)))
        .unwrap_or(rest.len());
    let after = from(rest, local);
    if local == 0 || !after.starts_with('@') {
        return None;
    }
    let domain = from(after, 1);
    let domain = domain
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-'))
        .next()
        .unwrap_or_default()
        .trim_end_matches(['.', '-']);
    if !is_domain(domain) {
        return None;
    }
    let end = at + local + 1 + domain.len();
    Some(Found {
        range: at..end,
        href: format!("mailto:{}", part(text, at..end)),
    })
}

/// Whether a link may start at byte `at`: at the text's start, or after a
/// character that can't be part of a word, a path or an address.
fn starts_word(text: &str, at: usize) -> bool {
    part(text, 0..at)
        .chars()
        .next_back()
        .is_none_or(|before| !(before.is_alphanumeric() || "/@.-_%+:".contains(before)))
}

/// How many bytes of `rest` could be a link: up to whitespace, or a
/// character no address holds as typed.
fn run(rest: &str) -> usize {
    rest.find(|c: char| c.is_whitespace() || "<>\"`".contains(c))
        .unwrap_or(rest.len())
}

/// How many bytes of `link` are the link, without the punctuation of the
/// sentence around it.
fn trimmed(link: &str) -> usize {
    // Counted once and kept as characters drop: recounting at each one
    // makes a long run of closing brackets quadratic.
    let count = |c: char| link.matches(c).count();
    let mut parens = (count('('), count(')'));
    let mut brackets = (count('['), count(']'));
    let mut shown = link;
    while let Some(last) = shown.chars().next_back() {
        let drops = match last {
            ')' => parens.1 > parens.0,
            ']' => brackets.1 > brackets.0,
            _ => ".,;:!?'".contains(last),
        };
        if !drops {
            break;
        }
        match last {
            ')' => parens.1 -= 1,
            ']' => brackets.1 -= 1,
            _ => {}
        }
        shown = part(shown, 0..shown.len() - last.len_utf8());
    }
    shown.len()
}

/// Whether `host` reads as a domain: labels of letters, digits and
/// hyphens, at least two, the last of two letters or more.
fn is_domain(host: &str) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    labels.len() >= 2
        && labels.iter().all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && label.chars().all(|c| c.is_alphanumeric() || c == '-')
        })
        && labels
            .last()
            .is_some_and(|tld| tld.chars().count() >= 2 && tld.chars().all(char::is_alphabetic))
}

/// Whether `address` is an e-mail address, as after `mailto:`.
fn is_email(address: &str) -> bool {
    let address = address.split('?').next().unwrap_or_default();
    match address.split_once('@') {
        Some((local, domain)) => !local.is_empty() && is_domain(domain),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn links(text: &str) -> Vec<(&str, String)> {
        find(text)
            .into_iter()
            .map(|found| (&text[found.range], found.href))
            .collect()
    }

    #[test]
    fn a_sentences_punctuation_stays_out_of_its_link() {
        assert_eq!(
            links("Read https://example.com/a."),
            [("https://example.com/a", "https://example.com/a".to_owned())]
        );
        assert_eq!(
            links("See https://example.com, then go."),
            [("https://example.com", "https://example.com".to_owned())]
        );
        assert_eq!(
            links("Really? https://example.com/x?y=1!"),
            [(
                "https://example.com/x?y=1",
                "https://example.com/x?y=1".to_owned()
            )]
        );
    }

    #[test]
    fn a_closing_parenthesis_is_kept_only_when_the_link_opened_it() {
        assert_eq!(
            links("(see https://example.com/page)"),
            [(
                "https://example.com/page",
                "https://example.com/page".to_owned()
            )]
        );
        assert_eq!(
            links("https://en.wikipedia.org/wiki/Rust_(programming_language)."),
            [(
                "https://en.wikipedia.org/wiki/Rust_(programming_language)",
                "https://en.wikipedia.org/wiki/Rust_(programming_language)".to_owned()
            )]
        );
    }

    #[test]
    fn several_links_are_found_in_order() {
        assert_eq!(
            links("Compare http://a.example and www.b.example/c, or mail ada@c.example."),
            [
                ("http://a.example", "http://a.example".to_owned()),
                ("www.b.example/c", "https://www.b.example/c".to_owned()),
                ("ada@c.example", "mailto:ada@c.example".to_owned()),
            ]
        );
        assert_eq!(
            links("Write to mailto:ada@example.com"),
            [(
                "mailto:ada@example.com",
                "mailto:ada@example.com".to_owned()
            )]
        );
    }

    #[test]
    fn file_names_and_words_are_not_links() {
        for text in [
            "Open file.txt and notes.md",
            "Look at ~/Taxes/report.pdf",
            "version 1.2.3",
            "@notes.md and @march.pdf",
            "https:// alone",
            "www. alone, or www.localhost",
            "mailto:nobody",
            "e.g. this, i.e. that",
            "ftp://old.example",
            "someone@localhost",
        ] {
            assert_eq!(links(text), [], "{text}");
        }
    }

    #[test]
    fn a_link_inside_a_word_is_not_one() {
        assert_eq!(links("xhttps://example.com"), []);
        assert_eq!(links("/www.example.com"), []);
    }

    #[test]
    fn the_scheme_may_be_in_capitals() {
        assert_eq!(
            links("HTTPS://Example.com"),
            [("HTTPS://Example.com", "HTTPS://Example.com".to_owned())]
        );
    }

    #[test]
    fn a_long_unbroken_line_is_scanned_in_linear_time() {
        let csv = "1,".repeat(500_000);
        let brackets = format!("https://example.com/a{}", ")".repeat(500_000));
        let started = std::time::Instant::now();
        assert_eq!(links(&csv), []);
        assert_eq!(
            links(&brackets),
            [("https://example.com/a", "https://example.com/a".to_owned())]
        );
        // Quadratic, either takes minutes; linear, milliseconds.
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
    }
}
