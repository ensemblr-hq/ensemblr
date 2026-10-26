//! The HTML both sides of a Published copy write by hand: its page, which
//! a Machine renders, and the server's pages around it (ADR 0095, 0098).

/// `value` as HTML text or a quoted attribute: the five characters that
/// could close one are entities.
#[must_use]
pub fn escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for char in value.chars() {
        match char {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(char),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::escape;

    #[test]
    fn the_five_characters_that_close_text_or_an_attribute_become_entities() {
        assert_eq!(
            escape(r#"<a href="x" title='y'>&</a> é"#),
            "&lt;a href=&quot;x&quot; title=&#39;y&#39;&gt;&amp;&lt;/a&gt; é"
        );
    }
}
