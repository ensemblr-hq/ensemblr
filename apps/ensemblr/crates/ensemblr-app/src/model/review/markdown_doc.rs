//! A Markdown document as its preview shows it (plan §1.5): a leading
//! `---` block of flat `key: value` lines with no key twice draws as a
//! metadata band, anything else stays verbatim; a link's destination
//! resolves against the document's own folder.

use std::fmt::Write as _;
use std::path::{Component, Path, PathBuf};

use ensemblr_core::RepoPath;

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

/// `body` with each inline image's destination (`![alt](dest)`) made one
/// the preview can draw: a file in the worktree as its absolute path under
/// `root`, the web as it is; anything else becomes its alt text, as the
/// preview refuses images outside the worktree. Code, fenced or inline,
/// stays as written.
pub(crate) fn rewrite_images(body: &str, document: &RepoPath, root: Option<&Path>) -> String {
    let mut out = String::with_capacity(body.len());
    for (piece, code) in pieces(body) {
        if code {
            out.push_str(piece);
        } else {
            rewrite_prose(piece, document, root, &mut out);
        }
    }
    out
}

/// [`rewrite_images`] over `prose`, which holds no code, into `out`.
fn rewrite_prose(prose: &str, document: &RepoPath, root: Option<&Path>, out: &mut String) {
    let mut rest = prose;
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
}

/// The files of the worktree `body`'s inline images name, each once and at
/// most [`MOST_IMAGES`]: what a preview on another Machine has to fetch
/// before it can draw them.
pub(crate) fn images_of(body: &str, document: &RepoPath) -> Vec<RepoPath> {
    let mut found: Vec<RepoPath> = Vec::new();
    for (mut rest, _) in pieces(body).into_iter().filter(|(_, code)| !code) {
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
                if found.len() == MOST_IMAGES {
                    return found;
                }
            }
            rest = next;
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

/// `body` cut into pieces, each saying whether it is code: a fenced block,
/// from its fence of three or more backticks or tildes to the first fence
/// of the same mark at least as long, which closes it, or an inline span.
fn pieces(body: &str) -> Vec<(&str, bool)> {
    let mut pieces = Vec::new();
    let mut open: Option<(u8, usize)> = None;
    for line in body.split_inclusive('\n') {
        let fence = fence_of(line.trim_start());
        if let Some((mark, length)) = open {
            pieces.push((line, true));
            // A closing fence holds nothing after its mark but spaces.
            if fence.is_some_and(|(close, run)| {
                close == mark
                    && run >= length
                    && line
                        .trim_start()
                        .get(run..)
                        .is_some_and(|after| after.trim().is_empty())
            }) {
                open = None;
            }
        } else if fence.is_some() {
            open = fence;
            pieces.push((line, true));
        } else {
            spans(line, &mut pieces);
        }
    }
    pieces
}

/// The fence `line` starts with: its mark and how many of it, three or more.
fn fence_of(line: &str) -> Option<(u8, usize)> {
    let mark = *line.as_bytes().first()?;
    let run = line.bytes().take_while(|byte| *byte == mark).count();
    (matches!(mark, b'`' | b'~') && run >= 3).then_some((mark, run))
}

/// `line`'s inline code spans, and the prose around them.
fn spans<'a>(line: &'a str, pieces: &mut Vec<(&'a str, bool)>) {
    let mut rest = line;
    while let Some(open) = rest.find('`') {
        let Some((before, code)) = rest.split_at_checked(open) else {
            break;
        };
        let ticks = code.bytes().take_while(|byte| *byte == b'`').count();
        let Some((run, after)) = code.split_at_checked(ticks) else {
            break;
        };
        let Some(close) = after.find(run) else {
            break;
        };
        let Some((span, tail)) = code.split_at_checked(ticks + close + ticks) else {
            break;
        };
        pieces.push((before, false));
        pieces.push((span, true));
        rest = tail;
    }
    pieces.push((rest, false));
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
}
