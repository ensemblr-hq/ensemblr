//! Safe GFM for the read-only Published copy page.

use std::fmt::Write as _;

pub use ensemblr_sync::html::escape;
use percent_encoding::percent_decode_str;

use crate::rich::{self, Pictures};

/// markdown-rs's safe list also includes IRC and XMPP, and allows relative
/// links. Only the three schemes in ADR 0095 may be clickable on this page.
/// The compiler escapes raw HTML and encodes quotes in attributes before this
/// pass, so each `href="…"` / `alt="…"` is a bounded compiler-generated field.
///
/// An image shows when it is one of the copy's `pictures`; a remote one
/// becomes a link, never fetched for the reader; any other shows its alt
/// text. A `chart` block shows as its chart (ADR 0132).
pub(crate) fn render(source: &str, pictures: &Pictures<'_>) -> String {
    let mut options = markdown::Options::gfm();
    options.compile.allow_dangerous_html = false;
    options.compile.allow_dangerous_protocol = false;
    let Ok(html) = markdown::to_html_with_options(source, &options) else {
        return format!("<p>{}</p>", escape(source));
    };
    let mut out = String::with_capacity(html.len());
    let mut rest = html.as_str();
    // Inside a link a remote image shows as text: an anchor of its own
    // would close the one around it, and the badge would open its picture.
    let mut linked = false;
    while let Some(at) = rest.find('<') {
        let (before, tag) = rest.split_at(at);
        out.push_str(before);
        if let Some(after) = tag.strip_prefix("<img ") {
            let Some((attributes, tail)) = after.split_once('>') else {
                out.push_str(tag);
                return rich::charts(&out);
            };
            show_image(attributes, linked, pictures, &mut out);
            rest = tail;
        } else if let Some(after) = tag.strip_prefix("<a href=\"") {
            let Some((url, tail)) = after.split_once('"') else {
                out.push_str(tag);
                return rich::charts(&out);
            };
            let lower = url.to_ascii_lowercase();
            if lower.starts_with("https://")
                || lower.starts_with("http://")
                || lower.starts_with("mailto:")
            {
                out.push_str("<a href=\"");
                out.push_str(url);
                out.push('"');
            } else {
                out.push_str("<a");
            }
            linked = true;
            rest = tail;
        } else {
            linked &= !tag.starts_with("</a>");
            out.push('<');
            rest = tag.get(1..).unwrap_or_default();
        }
    }
    out.push_str(rest);
    rich::charts(&out)
}

/// What the page shows for the image whose tag holds `tag`, inside a link
/// when `linked`. Its attributes are already escaped by markdown-rs. Only
/// the copy's own pictures load: the page's CSP lets in no other.
fn show_image(tag: &str, linked: bool, pictures: &Pictures<'_>, out: &mut String) {
    let attribute = |name: &str| {
        tag.split(&format!("{name}=\""))
            .nth(1)
            .and_then(|value| value.split('"').next())
            .unwrap_or_default()
    };
    let (source, alt) = (attribute("src"), attribute("alt"));
    let lower = source.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        let text = if alt.is_empty() { source } else { alt };
        if linked {
            out.push_str(text);
        } else {
            let _ = write!(out, "<a href=\"{source}\">{text}</a>");
        }
    } else if let Some(number) = pictures.number(&local_path(source)) {
        let _ = write!(out, "<img data-file={number} alt=\"{alt}\">");
    } else {
        out.push_str(alt);
    }
}

/// The path a local `src` names: markdown-rs percent-encodes it, but
/// leaves `&` as is and so writes it as `&amp;`.
fn local_path(source: &str) -> String {
    percent_decode_str(&source.replace("&amp;", "&"))
        .decode_utf8_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::{local_path, render};
    use crate::rich::Pictures;

    fn render_alone(source: &str) -> String {
        render(source, &Pictures::default())
    }

    #[test]
    fn gfm_tables_render_and_raw_html_remains_text() {
        let html = render_alone("| A | B |\n| - | - |\n| x | y |\n<script>alert(1)</script>");
        assert!(html.contains("<table>"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(!html.contains("<script>"));
    }

    #[test]
    fn only_web_and_mail_links_survive_and_a_remote_image_is_a_link() {
        let html = render_alone(
            "[bad](javascript:alert(1)) [irc](irc://host) [local](/local) [good](https://example.com) ![a <cat>](https://example.com/a.png) ![gone](/home/ada/x.png)",
        );
        assert!(!html.contains("javascript:"));
        assert!(!html.contains("irc://"));
        assert!(!html.contains("href=\"/local\""));
        assert!(html.contains("href=\"https://example.com\""));
        assert!(html.contains("<a href=\"https://example.com/a.png\">a &lt;cat&gt;</a>"));
        assert!(html.contains("gone"));
        assert!(!html.contains("<img"));
    }

    #[test]
    fn a_linked_badge_keeps_its_link_and_shows_as_its_text() {
        let html = render_alone(
            "[![build](https://img.test/badge.svg)](https://ci.test/run) ![after](https://img.test/a.png)",
        );
        assert!(html.contains("<a href=\"https://ci.test/run\">build</a>"));
        assert!(!html.contains("href=\"https://img.test/badge.svg\""));
        assert!(html.contains("<a href=\"https://img.test/a.png\">after</a>"));
    }

    #[test]
    fn a_local_picture_path_with_an_ampersand_or_a_space_is_decoded() {
        // What the compiler writes for a picture called `sales&ops.png`.
        assert!(markdown::to_html("![x](sales&ops.png)").contains("src=\"sales&amp;ops.png\""));
        assert_eq!(local_path("sales&amp;ops.png"), "sales&ops.png");
        assert_eq!(local_path("Q%201.png"), "Q 1.png");
    }
}
