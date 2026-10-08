//! Search results as the sidebar lists them.

use std::ops::Range;

use concierge_client::SnippetPart;

/// A snippet's text, and where in it the matching words are.
pub(crate) fn snippet(parts: &[SnippetPart]) -> (String, Vec<Range<usize>>) {
    let mut text = String::new();
    let mut matches = Vec::new();
    for part in parts {
        match part {
            SnippetPart::Text(piece) => text.push_str(piece),
            SnippetPart::Match(word) => {
                let start = text.len();
                text.push_str(word);
                matches.push(start..text.len());
            }
        }
    }
    (text, matches)
}

#[cfg(test)]
mod tests {
    use concierge_client::SnippetPart;

    use super::snippet;

    #[test]
    fn a_snippet_marks_where_its_matches_are() {
        let (text, matches) = snippet(&[
            SnippetPart::Text("…the ".to_owned()),
            SnippetPart::Match("invoice".to_owned()),
            SnippetPart::Text(" for ".to_owned()),
            SnippetPart::Match("März".to_owned()),
        ]);

        assert_eq!(text, "…the invoice for März");
        assert_eq!(&text[matches[0].clone()], "invoice");
        assert_eq!(&text[matches[1].clone()], "März");
    }
}
