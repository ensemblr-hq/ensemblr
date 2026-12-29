//! The pictures an issue's Markdown names: which addresses the daemon is asked
//! for, and the text that gives each picture a paragraph of its own.

use std::borrow::Cow;
use std::collections::BTreeMap;

use markdown::mdast::Node;

/// Returns whether `target` is an address the daemon is asked for: a URL of
/// http or https, or a GitLab upload written relative to its project.
pub(crate) fn fetchable(target: &str) -> bool {
    target.starts_with("/uploads/")
        || url::Url::parse(target).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
}

/// Returns the addresses of the pictures in `text`, in document order; the
/// daemon authorizes their origins.
pub(crate) fn addresses(text: &str) -> Vec<String> {
    let Some(root) = tree(text) else {
        return Vec::new();
    };
    let all = nodes(&root);
    all.iter()
        .filter_map(|node| picture(node, &all))
        .map(|(address, _)| address.to_owned())
        .collect()
}

/// Returns what each picture in `text` is called, by its address: its alt text,
/// left out where it is blank.
pub(crate) fn names(text: &str) -> BTreeMap<String, String> {
    let Some(root) = tree(text) else {
        return BTreeMap::new();
    };
    let all = nodes(&root);
    all.iter()
        .filter_map(|node| picture(node, &all))
        .filter(|(_, alt)| !alt.trim().is_empty())
        .map(|(address, alt)| (address.to_owned(), alt.trim().to_owned()))
        .collect()
}

/// Returns `text` with each picture the renderer would only name in words,
/// one beside text, linked or written by reference, repeated in a paragraph of
/// its own after the top-level block that holds it. The text is returned as it
/// is when there is none.
pub(crate) fn placed(text: &str) -> Cow<'_, str> {
    if !text.contains("![") {
        return Cow::Borrowed(text);
    }
    let Some(root) = tree(text) else {
        return Cow::Borrowed(text);
    };
    let all = nodes(&root);
    let insertions: Vec<(usize, String)> = root
        .children()
        .into_iter()
        .flatten()
        .filter_map(|block| {
            let mut named = Vec::new();
            worded(block, &mut named);
            let pictures: String = named
                .iter()
                .filter_map(|node| picture(node, &all))
                .map(|(address, alt)| paragraph(address, alt))
                .collect();
            let end = block.position()?.end.offset;
            (!pictures.is_empty()).then_some((end, pictures))
        })
        .collect();
    if insertions.is_empty() {
        return Cow::Borrowed(text);
    }
    let mut placed = text.to_owned();
    for (end, pictures) in insertions.iter().rev() {
        placed.insert_str(*end, pictures);
    }
    Cow::Owned(placed)
}

/// Returns the syntax tree of `text`, or `None`, logged, when it has none.
fn tree(text: &str) -> Option<Node> {
    markdown::to_mdast(text, &markdown::ParseOptions::gfm())
        .inspect_err(|error| tracing::warn!(%error, "issue Markdown pictures could not be read"))
        .ok()
}

/// Returns `root` and every node under it, in document order.
pub(crate) fn nodes(root: &Node) -> Vec<&Node> {
    let mut pending = vec![root];
    let mut found = Vec::new();
    while let Some(node) = pending.pop() {
        found.push(node);
        pending.extend(node.children().into_iter().flatten().rev());
    }
    found
}

/// Returns the address and alt text of `node` when it is a picture at a
/// [`fetchable`] address, a reference read through its definition among `all`.
fn picture<'a>(node: &'a Node, all: &[&'a Node]) -> Option<(&'a str, &'a str)> {
    let (address, alt) = match node {
        Node::Image(image) => (image.url.as_str(), image.alt.as_str()),
        Node::ImageReference(image) => {
            let address = all.iter().find_map(|node| match node {
                Node::Definition(definition)
                    if definition
                        .identifier
                        .eq_ignore_ascii_case(&image.identifier) =>
                {
                    Some(definition.url.as_str())
                }
                _ => None,
            })?;
            (address, image.alt.as_str())
        }
        _ => return None,
    };
    fetchable(address).then_some((address, alt))
}

/// Appends to `named` the picture nodes under `node` the renderer names in
/// words.
///
/// The renderer draws a paragraph of nothing but pictures and blanks, in
/// quotes and lists too, so those are left out.
fn worded<'a>(node: &'a Node, named: &mut Vec<&'a Node>) {
    match node {
        Node::Blockquote(_) | Node::List(_) | Node::ListItem(_) => {
            for child in node.children().into_iter().flatten() {
                worded(child, named);
            }
        }
        Node::Paragraph(paragraph) if paragraph.children.iter().all(is_picture_or_blank) => {}
        _ => named.extend(
            nodes(node)
                .into_iter()
                .filter(|node| matches!(node, Node::Image(_) | Node::ImageReference(_))),
        ),
    }
}

/// Returns whether `node` is a picture written inline, or shows nothing.
fn is_picture_or_blank(node: &Node) -> bool {
    match node {
        Node::Image(_) | Node::Break(_) => true,
        Node::Text(text) => text.value.trim().is_empty(),
        _ => false,
    }
}

/// Returns a paragraph holding only the picture at `address` called `alt`,
/// with the blank lines that set it apart.
fn paragraph(address: &str, alt: &str) -> String {
    format!(
        "\n\n![{}](<{}>)\n\n",
        escaped(alt, &['\\', '[', ']']),
        escaped(address, &['\\', '<', '>', '&'])
    )
}

/// Returns `text` with a backslash before each of `special`.
fn escaped(text: &str, special: &[char]) -> String {
    text.chars()
        .flat_map(|letter| {
            special
                .contains(&letter)
                .then_some('\\')
                .into_iter()
                .chain([letter])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::{addresses, placed};

    #[test]
    fn a_picture_the_renderer_would_only_name_gets_a_paragraph_of_its_own() {
        const A: &str = "\n\n![a](<https://x.test/a>)\n\n";
        const B: &str = "\n\n![b](<https://x.test/b>)\n\n";
        for (text, expected) in [
            (
                "See\n![a](https://x.test/a)",
                format!("See\n![a](https://x.test/a){A}"),
            ),
            (
                "one ![a](https://x.test/a) two",
                format!("one ![a](https://x.test/a) two{A}"),
            ),
            (
                "[![a](https://x.test/a)](https://x.test/page)",
                format!("[![a](https://x.test/a)](https://x.test/page){A}"),
            ),
            (
                "![a][pic]\n\n[pic]: https://x.test/a",
                format!("![a][pic]{A}\n\n[pic]: https://x.test/a"),
            ),
            (
                "- see ![a](https://x.test/a)\n- more\n\nafter",
                format!("- see ![a](https://x.test/a)\n- more\n{A}\nafter"),
            ),
            (
                "x ![a](https://x.test/a)\n\ny ![b](https://x.test/b)",
                format!("x ![a](https://x.test/a){A}\n\ny ![b](https://x.test/b){B}"),
            ),
            (
                "é ![\\[a\\]](https://x.test/a?b=1&c=2)",
                "é ![\\[a\\]](https://x.test/a?b=1&c=2)\n\n![\\[a\\]](<https://x.test/a?b=1\\&c=2>)\n\n"
                    .to_owned(),
            ),
        ] {
            assert_eq!(placed(text), expected, "{text}");
            assert_eq!(addresses(&placed(text)).len(), addresses(text).len() * 2, "{text}");
        }
    }

    #[test]
    fn a_picture_the_renderer_draws_is_left_alone() {
        for text in [
            "![a](https://x.test/a)",
            "![a](https://x.test/a)\n![b](https://x.test/b)",
            "- ![a](https://x.test/a)\n\n> ![b](https://x.test/b)",
            "see ![a](graph.png)",
            "no pictures",
        ] {
            assert!(
                matches!(placed(text), Cow::Borrowed(same) if same == text),
                "{text}"
            );
        }
    }

    /// Verifies picture discovery accepts both trackers' authenticated origins.
    #[test]
    fn tracker_image_urls_are_picked_from_markdown() {
        assert_eq!(
            addresses(
                "![graph](https://uploads.linear.app/example/graph.png) \
                 ![Kaneo](https://kaneo.example/api/asset/id)"
            ),
            [
                "https://uploads.linear.app/example/graph.png",
                "https://kaneo.example/api/asset/id"
            ]
        );
        assert_eq!(
            addresses(
                "[link](https://example.test/a) https://example.test/b <img src=\"https://example.test/c\"> `![code](https://example.test/d)`"
            ),
            [] as [&str; 0]
        );
        assert_eq!(
            addresses("![image][pic]\n\n[pic]: https://kaneo.example/api/asset/ref"),
            ["https://kaneo.example/api/asset/ref"]
        );
    }
    #[test]
    fn a_picture_is_called_by_its_alt_text_unless_it_is_blank() {
        let names = super::names(
            "![Upload trace](https://example.com/a.png)\n\n![](https://example.com/b.png)",
        );
        assert_eq!(names.len(), 1);
        assert_eq!(names["https://example.com/a.png"], "Upload trace");
    }
}
