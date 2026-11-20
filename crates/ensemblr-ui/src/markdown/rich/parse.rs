//! What an answer's Markdown holds beyond text, read from its syntax tree:
//! a paragraph of nothing but pictures, a link alone on its line, a fenced
//! `chart` block, and a picture inside a line of text.

use ensemblr_chart::{ChartSpec, LANGUAGE};
use gpui_component::text::markdown_ast::Node;
use gpui_component::text::{MarkdownNode, MarkdownParseContext};

use super::Shown;
use super::media::is_web;

/// The name of a node of pictures, videos or a link card.
pub(super) const MEDIA: &str = "ensemblr-media";
/// The name of a chart's node.
pub(super) const CHART: &str = "ensemblr-chart";
/// The name of a picture inside a line of text.
pub(super) const INLINE: &str = "ensemblr-inline-picture";
/// The name of raw HTML that would load a picture, shown as its text.
pub(super) const RAW: &str = "ensemblr-raw-picture";

/// The extensions a video's file ends in.
const VIDEO: [&str; 5] = ["mp4", "mov", "m4v", "webm", "mkv"];

/// What a reference shows as, by how the answer wrote it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A picture: image syntax to anything but a video.
    Picture,
    /// A video: image syntax or a link to a video's file.
    Video,
    /// A link alone on its line, for a card.
    Link,
}

/// A picture, a video or a link an answer shows on its own line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reference {
    /// What it shows as.
    pub kind: Kind,
    /// The address or path, as written.
    pub target: String,
    /// The alt text, or the link's words.
    pub alt: String,
}

/// A paragraph's pictures or link, and its source to fall back to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Media {
    /// What it shows, in order.
    pub references: Vec<Reference>,
    /// The paragraph as written.
    pub source: String,
}

/// A fenced `chart` block: its spec, or why it doesn't parse.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Chart {
    /// The spec, or the parser's complaint.
    pub spec: Result<ChartSpec, ensemblr_chart::ChartError>,
    /// The block as written, fences and all.
    pub source: String,
}

/// The paragraph `node` as pictures, videos or a link card, when that is
/// all it holds and `shown` turns them on.
pub(super) fn media(
    node: &Node,
    cx: &MarkdownParseContext<'_>,
    shown: Shown,
) -> Option<MarkdownNode> {
    let Node::Paragraph(paragraph) = node else {
        return None;
    };
    let parts: Vec<&Node> = paragraph
        .children
        .iter()
        .filter(|child| !is_blank(child))
        .collect();
    let references: Vec<Reference> = match parts.as_slice() {
        // Only a web page gets a card: any other link stays in the outer
        // view, whose app's handler opens a local document.
        [Node::Link(link)] if is_video(&link.url) || is_web(&link.url) => vec![Reference {
            kind: if is_video(&link.url) {
                Kind::Video
            } else {
                Kind::Link
            },
            target: link.url.clone(),
            alt: words(&link.children),
        }],
        [] => return None,
        parts => parts
            .iter()
            .map(|part| match part {
                Node::Image(image) => Some(Reference {
                    kind: if is_video(&image.url) {
                        Kind::Video
                    } else {
                        Kind::Picture
                    },
                    target: image.url.clone(),
                    alt: image.alt.clone(),
                }),
                _ => None,
            })
            .collect::<Option<_>>()?,
    };
    let on = |reference: &Reference| match reference.kind {
        Kind::Picture => shown.images,
        Kind::Video => shown.video,
        Kind::Link => shown.link_cards,
    };
    if !references.iter().all(on) {
        return None;
    }
    let source = cx.node_source(node).unwrap_or_default().to_owned();
    let text = references
        .iter()
        .map(|reference| reference.alt.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    Some(
        MarkdownNode::new(
            MEDIA,
            Media {
                references,
                source: source.clone(),
            },
        )
        .text(text)
        .markdown(source),
    )
}

/// The fenced block `node` as a chart, when its language is `chart`.
pub(super) fn chart(node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
    let Node::Code(code) = node else {
        return None;
    };
    if code.lang.as_deref() != Some(LANGUAGE) {
        return None;
    }
    let source = cx.node_source(node).map_or_else(
        || format!("```{LANGUAGE}\n{}\n```", code.value),
        str::to_owned,
    );
    let spec = ensemblr_chart::parse(&code.value);
    Some(
        MarkdownNode::new(
            CHART,
            Chart {
                spec,
                source: source.clone(),
            },
        )
        .text(code.value.clone())
        .markdown(source),
    )
}

/// A picture inside a line of text, as its alt text, and raw HTML in it
/// that would load one, as its text: the renderer draws no picture it
/// didn't resolve, and a line of text has no room for one.
pub(super) fn inline(node: &Node) -> Option<MarkdownNode> {
    if let Node::Html(html) = node {
        return loads_picture(&html.value)
            .then(|| MarkdownNode::new(INLINE, ()).text(html.value.clone()));
    }
    let alt = match node {
        Node::Image(image) if image.alt.is_empty() => super::media::name_of(&image.url),
        Node::Image(image) => image.alt.clone(),
        // `![alt][ref]`: gpui-base draws it from its definition as an
        // `![alt](url)` would be, so it is words too.
        Node::ImageReference(image) => image.alt.clone(),
        _ => return None,
    };
    Some(MarkdownNode::new(INLINE, ()).text(alt))
}

/// A block of raw HTML that would load a picture, as its text.
pub(super) fn raw(node: &Node, _: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
    let Node::Html(html) = node else {
        return None;
    };
    loads_picture(&html.value).then(|| MarkdownNode::new(RAW, ()).text(html.value.clone()))
}

/// Whether raw HTML holds a tag that loads a picture or a video.
fn loads_picture(html: &str) -> bool {
    let html = html.to_ascii_lowercase();
    [
        "<img", "<picture", "<video", "<source", "<image", "<svg", "<object", "<embed", "<iframe",
    ]
    .iter()
    .any(|tag| html.contains(tag))
}

/// Whether `target` names a video by its file's extension.
pub(crate) fn is_video(target: &str) -> bool {
    let path = target.split(['?', '#']).next().unwrap_or(target);
    path.rsplit_once('.').is_some_and(|(_, extension)| {
        VIDEO
            .iter()
            .any(|video| video.eq_ignore_ascii_case(extension))
    })
}

/// Whether `node` holds nothing to show: spaces or a line break.
fn is_blank(node: &Node) -> bool {
    match node {
        Node::Text(text) => text.value.trim().is_empty(),
        Node::Break(_) => true,
        _ => false,
    }
}

/// The words of `nodes`, flattened.
fn words(nodes: &[Node]) -> String {
    nodes
        .iter()
        .map(|node| match node {
            Node::Text(text) => text.value.clone(),
            Node::InlineCode(code) => code.value.clone(),
            other => other
                .children()
                .map(|children| words(children))
                .unwrap_or_default(),
        })
        .collect()
}
