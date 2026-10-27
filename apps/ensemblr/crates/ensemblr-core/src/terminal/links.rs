//! The `http://` and `https://` addresses in a row's text, which the app
//! underlines and opens with the platform's modifier held. Phase 9,
//! Builder B.

use std::ops::Range;

/// What ends an address.
const ENDS: [char; 5] = ['"', '\'', '`', '<', '>'];

/// What a sentence ends on, left out at an address's end.
const PUNCTUATION: [char; 6] = ['.', ',', ':', ';', '!', '?'];

/// The byte ranges of the addresses in `text`, left to right. An address
/// ends at whitespace, at a quote or angle bracket, and before a closing
/// bracket or a sentence's last punctuation it doesn't open.
#[must_use]
pub fn detect(text: &str) -> Vec<Range<usize>> {
    let mut links = Vec::new();
    let mut from = 0;
    while let Some(found) = text.get(from..).and_then(|rest| rest.find("http")) {
        let start = from + found;
        let rest = text.get(start..).unwrap_or_default();
        let scheme = ["https://", "http://"]
            .into_iter()
            .find(|scheme| rest.starts_with(scheme));
        let Some(scheme) = scheme else {
            from = start + "http".len();
            continue;
        };
        let address = rest
            .split(|character: char| character.is_whitespace() || ENDS.contains(&character))
            .next()
            .unwrap_or_default();
        let length = address.len();
        let end = start + trimmed(address).len();
        if end > start + scheme.len() {
            links.push(start..end);
        }
        from = start + length.max(scheme.len());
    }
    links
}

/// `address` without the punctuation after it, or a closing bracket it
/// doesn't open.
fn trimmed(mut address: &str) -> &str {
    loop {
        let Some((index, last)) = address.char_indices().next_back() else {
            return address;
        };
        let opener = match last {
            ')' => Some('('),
            ']' => Some('['),
            '}' => Some('{'),
            _ => None,
        };
        let unopened = opener
            .is_some_and(|opener| address.matches(opener).count() < address.matches(last).count());
        if !(PUNCTUATION.contains(&last) || unopened) {
            return address;
        }
        address = address.get(..index).unwrap_or_default();
    }
}
