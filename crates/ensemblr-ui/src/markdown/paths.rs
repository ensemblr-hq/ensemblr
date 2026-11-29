//! Paths an answer cites in inline code.

use std::ops::Range;
use std::sync::{Arc, Mutex};

use gpui::base::text::editor_host::parse_markdown;
use gpui_component::text::markdown_ast::Node;
use gpui_component::text::{
    MarkdownExtensions, MarkdownNode, MarkdownParseContext, MarkdownPlugin,
};

use crate::timeline::shell_words::is_path;

/// Returns the path and optional first line cited by an eligible inline `code` span.
#[must_use]
pub fn candidate(code: &str) -> Option<(&str, Option<u32>)> {
    let code = code.trim();
    if code.is_empty()
        || code.len() > 1024
        || code.starts_with('-')
        || code.contains([
            '<', '>', '(', ')', '[', ']', '{', '}', '=', '$', '*', '?', '|', ';', '&', '\'', '"',
            '`',
        ])
        || code.chars().any(char::is_whitespace)
    {
        return None;
    }
    let (path, line) = code
        .rsplit_once(':')
        .and_then(|(path, suffix)| Some((path, Some(line_suffix(suffix)?))))
        .unwrap_or((code, None));
    is_path(path).then_some((path, line))
}

/// Returns the first line in a numeric `suffix` of the form `N` or `N-M`.
fn line_suffix(suffix: &str) -> Option<u32> {
    let (start, end) = suffix.split_once('-').unwrap_or((suffix, suffix));
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    (digits(start) && digits(end))
        .then(|| start.parse().ok())
        .flatten()
}

/// Returns the contents of inline code spans in `markdown`, with padding
/// removed. The same parser as the answer renderer skips code blocks.
#[must_use]
pub fn code_spans(markdown: &str) -> Vec<&str> {
    if !markdown.contains('`') {
        return Vec::new();
    }
    let spans = Arc::new(Mutex::new(Vec::new()));
    let extensions = MarkdownExtensions::default().plugin(CodeSpans(Arc::clone(&spans)));
    if parse_markdown(markdown, Arc::new(extensions)).is_err() {
        return Vec::new();
    }
    let Ok(mut spans) = spans.lock() else {
        return Vec::new();
    };
    spans.sort_unstable_by_key(|range| range.start);
    spans.dedup();
    spans
        .iter()
        .filter_map(|range| span_contents(markdown.get(range.clone())?))
        .collect()
}

/// Returns the contents of a delimited inline code `span` from the Markdown source.
fn span_contents(span: &str) -> Option<&str> {
    let delimiter_len = span.bytes().take_while(|&byte| byte == b'`').count();
    let delimiter = span.get(..delimiter_len)?;
    span.strip_prefix(delimiter)?
        .strip_suffix(delimiter)
        .map(str::trim)
}

/// Collects source ranges without claiming nodes from the Markdown parser.
struct CodeSpans(Arc<Mutex<Vec<Range<usize>>>>);

impl MarkdownPlugin for CodeSpans {
    /// Returns the parser plugin's name.
    fn name(&self) -> &'static str {
        "answer-code-spans"
    }

    /// Records the range of an inline code `node` in the parsing context `cx` and returns no replacement.
    fn parse(&self, node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        if let Node::InlineCode(code) = node
            && let Some(position) = &code.position
            && let Ok(mut spans) = self.0.lock()
        {
            spans.push(cx.offset() + position.start.offset..cx.offset() + position.end.offset);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{candidate, code_spans};

    /// A folder component or file extension makes inline code eligible for lookup.
    #[test]
    fn path_chip_candidates_are_paths() {
        assert_eq!(
            candidate(" src/lib.rs:40-43 "),
            Some(("src/lib.rs", Some(40)))
        );
        assert_eq!(candidate("a/b"), Some(("a/b", None)));
        assert_eq!(candidate("README.md:1"), Some(("README.md", Some(1))));
        for code in [
            "Vec<T>",
            "cargo test",
            "--flag",
            "https://host/a.rs",
            "1.2",
            "a`b.rs",
        ] {
            assert_eq!(candidate(code), None, "{code}");
        }
    }

    /// Markdown code blocks and escaped backticks do not contribute inline spans.
    #[test]
    fn path_chip_scan_skips_code_blocks() {
        let markdown = "See `src/a.rs` and `` b.md ``.\n\n    `indented.rs`\n\n> ~~~\n> `quoted.rs`\n> ~~~\n\n```rust\n`fenced.rs`\n```\n\n\\`escaped.rs\\`";
        assert_eq!(code_spans(markdown), ["src/a.rs", "b.md"]);
    }
}
