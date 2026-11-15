//! A Markdown document as its preview shows it (plan §1.5): a leading
//! `---` block of flat `key: value` lines with no key twice draws as a
//! metadata band, anything else stays verbatim; a link's destination
//! resolves against the document's own folder.

use std::fmt::Write as _;

use ensemblr_core::RepoPath;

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
        if !flat || entries.iter().any(|(seen, _)| *seen == key) {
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

/// `body` with each inline image's destination (`![alt](dest)`) made one
/// the preview can draw: a file in the worktree as its absolute path under
/// `root`, the web as it is; anything else becomes its alt text, as the
/// preview refuses images outside the worktree.
pub(crate) fn rewrite_images(
    body: &str,
    document: &RepoPath,
    root: Option<&std::path::Path>,
) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some((before, after)) = rest.split_once("![") {
        let Some((alt, tail)) = after.split_once("](") else {
            break;
        };
        let Some((inner, next)) = tail.split_once(')') else {
            break;
        };
        out.push_str(before);
        let destination = inner.split_whitespace().next().unwrap_or_default();
        match (resolve(document, destination), root) {
            (Target::Web(url), _) => {
                let _ = write!(out, "![{alt}]({url})");
            }
            (Target::Workspace(path), Some(root)) => {
                let _ = write!(out, "![{alt}](<{}>)", root.join(path.as_str()).display());
            }
            _ => {
                let _ = write!(out, "*{alt}*");
            }
        }
        rest = next;
    }
    out.push_str(rest);
    out
}

/// The files of the worktree `body`'s inline images name, each once: what
/// a preview on another Machine has to fetch before it can draw them.
pub(crate) fn images_of(body: &str, document: &RepoPath) -> Vec<RepoPath> {
    let mut found: Vec<RepoPath> = Vec::new();
    let mut rest = body;
    while let Some((_, after)) = rest.split_once("![") {
        let Some((_, tail)) = after.split_once("](") else {
            break;
        };
        let Some((inner, next)) = tail.split_once(')') else {
            break;
        };
        let destination = inner.split_whitespace().next().unwrap_or_default();
        if let Target::Workspace(path) = resolve(document, destination)
            && !found.contains(&path)
        {
            found.push(path);
        }
        rest = next;
    }
    found
}

#[cfg(test)]
mod tests {
    use ensemblr_core::RepoPath;

    use super::{Target, images_of, resolve, rewrite_images, split};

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
}
