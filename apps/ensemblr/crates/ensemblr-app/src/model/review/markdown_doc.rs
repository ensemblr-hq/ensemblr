//! A Markdown document as its preview shows it (plan §1.5): a leading
//! `---` block of flat `key: value` lines with no key twice draws as a
//! metadata band, anything else stays verbatim; a link's destination
//! resolves against the document's own folder.

use std::ops::Range;
use std::path::{Component, Path, PathBuf};

use ensemblr_core::RepoPath;
use markdown::mdast::Node;

use crate::model::issues::pictures::nodes;

/// The most entries a metadata band holds.
const MOST_ENTRIES: usize = 64;

/// The most images a preview on another Machine fetches; later ones show
/// as broken images.
const MOST_IMAGES: usize = 64;

/// A document split at its frontmatter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Split<'a> {
    /// The band's entries, in order, when the block is flat.
    pub(crate) frontmatter: Vec<(&'a str, &'a str)>,
    /// What the preview renders.
    pub(crate) body: &'a str,
}

/// `text` split at a flat frontmatter block; otherwise all of it is body.
pub(crate) fn split(text: &str) -> Split<'_> {
    let whole = Split {
        frontmatter: Vec::new(),
        body: text,
    };
    let Some(rest) = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))
    else {
        return whole;
    };
    let mut entries: Vec<(&str, &str)> = Vec::new();
    let mut offset = text.len() - rest.len();
    for line in rest.split_inclusive('\n') {
        offset += line.len();
        let bare = line.trim_end_matches(['\n', '\r']);
        if bare == "---" || bare == "..." {
            return match text.get(offset..) {
                Some(body) if !entries.is_empty() => Split {
                    frontmatter: entries,
                    body,
                },
                _ => whole,
            };
        }
        let Some((key, value)) = bare.split_once(':') else {
            return whole;
        };
        let flat = !key.is_empty()
            && !key.starts_with([' ', '\t', '-', '#'])
            && !key.contains(' ')
            && !value.trim().is_empty();
        // Every frame splits again: a block longer than a band stays text.
        if !flat || entries.len() == MOST_ENTRIES || entries.iter().any(|(seen, _)| *seen == key) {
            return whole;
        }
        entries.push((key, value.trim()));
    }
    whole
}

/// Where a link or an image goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Target {
    /// The web, or mail: left to the system.
    Web(String),
    /// A file in the worktree: it opens in a tab, or an image is drawn.
    Workspace(RepoPath),
    /// An absolute or `~/` path: opens read-only, badged; never drawn as
    /// an image.
    Outside(String),
    /// Nowhere it can be placed: plain text.
    Plain,
}

/// Where `destination`, written in the document at `document`, goes.
pub(crate) fn resolve(document: &RepoPath, destination: &str) -> Target {
    let destination = destination.trim();
    let lower = destination.to_ascii_lowercase();
    if ["http://", "https://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme))
    {
        return Target::Web(destination.to_owned());
    }
    if destination.starts_with('/') || destination.starts_with("~/") {
        return Target::Outside(destination.to_owned());
    }
    if destination.is_empty() || destination.starts_with('#') || lower.contains("://") {
        return Target::Plain;
    }
    let path = destination.split(['#', '?']).next().unwrap_or(destination);
    let parent = document.parent();
    let mut parts: Vec<&str> = parent
        .as_ref()
        .map(|dir| dir.as_str().split('/').collect())
        .unwrap_or_default();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Target::Plain;
                }
            }
            part => parts.push(part),
        }
    }
    RepoPath::parse(&parts.join("/")).map_or(Target::Plain, Target::Workspace)
}

/// An inline image of a document.
struct Image {
    /// Where in the body it is written.
    at: Range<usize>,
    /// Its destination, without angle brackets or title.
    url: String,
    /// Its alt text, without markup.
    alt: String,
}

/// `body`'s inline images, in order, as Markdown reads it: none in code.
/// A body with no `![`, as most are, isn't parsed.
fn images(body: &str) -> Vec<Image> {
    if !body.contains("![") {
        return Vec::new();
    }
    let tree = match markdown::to_mdast(body, &markdown::ParseOptions::gfm()) {
        Ok(tree) => tree,
        Err(error) => {
            tracing::warn!(%error, "a Markdown preview's images could not be read");
            return Vec::new();
        }
    };
    nodes(&tree)
        .into_iter()
        .filter_map(|node| match node {
            Node::Image(image) => image.position.as_ref().map(|position| Image {
                at: position.start.offset..position.end.offset,
                url: image.url.clone(),
                alt: image.alt.clone(),
            }),
            _ => None,
        })
        .collect()
}

/// `text` as Markdown that shows it as written.
fn escaped(text: &str) -> String {
    text.chars()
        .flat_map(|character| {
            let escape = character.is_ascii_punctuation().then_some('\\');
            escape.into_iter().chain([character])
        })
        .collect()
}

/// `body` with each inline image made one the preview can draw: a file in
/// the worktree, resolved against `document`, as its absolute path under
/// `root`, the web as written; anything else becomes its alt text, as the
/// preview refuses images outside the worktree. Code, fenced or inline,
/// stays as written.
pub(crate) fn rewrite_images(body: &str, document: &RepoPath, root: Option<&Path>) -> String {
    let mut out = String::with_capacity(body.len());
    let mut kept = 0;
    for image in images(body) {
        let shown = match (resolve(document, &image.url), root) {
            (Target::Web(_), _) => continue,
            (Target::Workspace(path), Some(root)) => format!(
                "![{}](<{}>)",
                escaped(&image.alt),
                root.join(path.as_str()).display()
            ),
            _ => format!("*{}*", escaped(&image.alt)),
        };
        out.push_str(body.get(kept..image.at.start).unwrap_or_default());
        out.push_str(&shown);
        kept = image.at.end;
    }
    out.push_str(body.get(kept..).unwrap_or_default());
    out
}

/// The files of the worktree `body`'s inline images name, resolved against
/// `document`, each once and at most [`MOST_IMAGES`]: what a preview on
/// another Machine has to fetch before it can draw them.
pub(crate) fn images_of(body: &str, document: &RepoPath) -> Vec<RepoPath> {
    let mut found: Vec<RepoPath> = Vec::new();
    for image in images(body) {
        if let Target::Workspace(path) = resolve(document, &image.url)
            && !found.contains(&path)
        {
            found.push(path);
            if found.len() == MOST_IMAGES {
                break;
            }
        }
    }
    found
}

/// The file a preview image's `uri` names on this Machine: an absolute
/// path under `root`, as [`rewrite_images`] writes one; `None` otherwise.
pub(crate) fn local_image(uri: &str, root: Option<&Path>) -> Option<PathBuf> {
    let path = Path::new(uri);
    let inside = root.is_some_and(|root| path.starts_with(root))
        && !path.components().any(|part| part == Component::ParentDir);
    (path.is_absolute() && inside).then(|| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use ensemblr_core::RepoPath;

    use super::{Target, images_of, local_image, resolve, rewrite_images, split};

    #[test]
    fn images_inside_the_worktree_draw_and_the_rest_become_their_words() {
        let doc = RepoPath::parse("docs/guide.md").unwrap();
        let root = std::path::Path::new("/work/tree");
        let body = "a ![shot](img/a.png) b ![x](../../etc/x.png) c ![web](https://e.com/p.png)";
        assert_eq!(
            rewrite_images(body, &doc, Some(root)),
            "a ![shot](</work/tree/docs/img/a.png>) b *x* c ![web](https://e.com/p.png)"
        );
        assert_eq!(rewrite_images("no images", &doc, None), "no images");
        assert_eq!(rewrite_images("![a](b.png)", &doc, None), "*a*");
    }

    #[test]
    fn the_worktree_images_of_a_body_are_listed_once_each() {
        let doc = RepoPath::parse("docs/guide.md").unwrap();
        let body = "![a](img/a.png) ![b](../b.png) ![a](img/a.png) ![w](https://e.com/p.png) ![o](/etc/x.png)";
        let found: Vec<String> = images_of(body, &doc)
            .iter()
            .map(|path| path.as_str().to_owned())
            .collect();
        assert_eq!(found, ["docs/img/a.png", "b.png"]);
    }

    #[test]
    fn a_body_with_more_images_than_the_cap_lists_only_the_first_ones() {
        let doc = RepoPath::parse("README.md").unwrap();
        let body = (0..=super::MOST_IMAGES).fold(String::new(), |mut out, n| {
            let _ = write!(out, "![{n}]({n}.png) ");
            out
        });
        let found = images_of(&body, &doc);
        assert_eq!(found.len(), super::MOST_IMAGES);
        assert_eq!(found[0].as_str(), "0.png");
    }

    #[test]
    fn images_inside_code_stay_as_written_and_are_not_fetched() {
        let doc = RepoPath::parse("README.md").unwrap();
        let root = std::path::Path::new("/work/tree");
        let body = "```md\n![logo](logo.png)\n```\nsee `![x](x.png)` and ![y](y.png)\n";
        assert_eq!(
            rewrite_images(body, &doc, Some(root)),
            "```md\n![logo](logo.png)\n```\nsee `![x](x.png)` and ![y](</work/tree/y.png>)\n"
        );
        let found: Vec<String> = images_of(body, &doc)
            .iter()
            .map(|path| path.as_str().to_owned())
            .collect();
        assert_eq!(found, ["y.png"]);
    }

    #[test]
    fn a_shorter_fence_inside_a_longer_one_doesnt_close_it() {
        let doc = RepoPath::parse("README.md").unwrap();
        let body = "````md\n```\n![a](a.png)\n```\n````\n![b](b.png)\n";
        let found: Vec<String> = images_of(body, &doc)
            .iter()
            .map(|path| path.as_str().to_owned())
            .collect();
        assert_eq!(found, ["b.png"]);
        assert_eq!(
            images_of("~~~\n```\n![c](c.png)\n~~~\n", &doc),
            Vec::<RepoPath>::new()
        );
    }

    #[test]
    fn a_fence_with_words_after_it_doesnt_close_the_block() {
        let doc = RepoPath::parse("README.md").unwrap();
        let body = "```\n``` example\n![a](a.png)\n```  \n![b](b.png)\n";
        let found: Vec<String> = images_of(body, &doc)
            .iter()
            .map(|path| path.as_str().to_owned())
            .collect();
        assert_eq!(found, ["b.png"]);
    }

    #[test]
    fn a_block_longer_than_a_band_stays_verbatim() {
        let entries = (0..=super::MOST_ENTRIES).fold(String::new(), |mut out, key| {
            let _ = writeln!(out, "key{key}: value");
            out
        });
        let text = format!("---\n{entries}---\nbody");
        let doc = split(&text);
        assert_eq!(doc.frontmatter.len(), 0);
        assert_eq!(doc.body, text);
    }

    #[test]
    fn only_a_path_under_the_root_is_a_local_image() {
        let root = std::path::Path::new("/work/tree");
        assert_eq!(
            local_image("/work/tree/y.png", Some(root)),
            Some(std::path::PathBuf::from("/work/tree/y.png"))
        );
        assert_eq!(local_image("/etc/x.png", Some(root)), None);
        assert_eq!(local_image("/work/tree/../x.png", Some(root)), None);
        assert_eq!(local_image("https://e.com/p.png", Some(root)), None);
        assert_eq!(local_image("/work/tree/y.png", None), None);
    }

    #[test]
    fn a_flat_block_becomes_the_band() {
        let text = "---\ntitle: Release notes\ndate: 2026-10-24\n---\n# Notes\n";
        let doc = split(text);
        assert_eq!(
            doc.frontmatter,
            [("title", "Release notes"), ("date", "2026-10-24")]
        );
        assert_eq!(doc.body, "# Notes\n");
    }

    #[test]
    fn anything_else_stays_verbatim() {
        for text in [
            "---\ntitle: a\ntitle: b\n---\nbody",
            "---\ntags:\n  - one\n---\nbody",
            "---\nnot a pair\n---\nbody",
            "---\ntitle: never closed\n",
            "# No block\n",
        ] {
            let doc = split(text);
            assert!(doc.frontmatter.is_empty(), "{text}");
            assert_eq!(doc.body, text);
        }
    }

    #[test]
    fn links_resolve_against_the_documents_folder() {
        let doc = RepoPath::parse("docs/guide/intro.md").unwrap();
        let at = |path: &str| Target::Workspace(RepoPath::parse(path).unwrap());
        assert_eq!(resolve(&doc, "setup.md#install"), at("docs/guide/setup.md"));
        assert_eq!(resolve(&doc, "../../README.md"), at("README.md"));
        assert_eq!(resolve(&doc, "./img/a.png"), at("docs/guide/img/a.png"));
        assert_eq!(resolve(&doc, "../../../etc/passwd"), Target::Plain);
        assert_eq!(resolve(&doc, "#usage"), Target::Plain);
        assert_eq!(
            resolve(&doc, "https://example.com/x"),
            Target::Web("https://example.com/x".to_owned())
        );
        assert_eq!(
            resolve(&doc, "~/notes/todo.md"),
            Target::Outside("~/notes/todo.md".to_owned())
        );
        assert_eq!(resolve(&doc, "ftp://host/file"), Target::Plain);
    }

    #[test]
    fn an_image_whose_alt_holds_code_is_drawn() {
        let doc = RepoPath::parse("README.md").unwrap();
        let root = std::path::Path::new("/work/tree");
        let body = "é ![the `x` flag](a.png)";
        assert_eq!(
            rewrite_images(body, &doc, Some(root)),
            "é ![the x flag](</work/tree/a.png>)"
        );
        assert_eq!(images_of(body, &doc).len(), 1);
    }

    #[test]
    fn an_angle_bracketed_destination_names_the_file_inside_them() {
        let doc = RepoPath::parse("README.md").unwrap();
        let body = "![a](<my shot.png>) ![b](<b.png> \"B\")";
        let found: Vec<String> = images_of(body, &doc)
            .iter()
            .map(|path| path.as_str().to_owned())
            .collect();
        assert_eq!(found, ["my shot.png", "b.png"]);
    }

    #[test]
    fn a_destination_keeps_its_balanced_parentheses() {
        let doc = RepoPath::parse("README.md").unwrap();
        let root = std::path::Path::new("/work/tree");
        assert_eq!(
            rewrite_images("![a](shot(1).png) after", &doc, Some(root)),
            "![a](</work/tree/shot(1).png>) after"
        );
    }
}
