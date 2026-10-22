//! Safe GFM for the read-only Published copy page.

/// Escape text or an attribute value written into HTML we build ourselves.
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

/// markdown-rs's safe list also includes IRC and XMPP, and allows relative
/// links. Only the three schemes in ADR 0095 may be clickable on this page.
/// The compiler escapes raw HTML and encodes quotes in attributes before this
/// pass, so each `href="…"` / `alt="…"` is a bounded compiler-generated field.
pub(crate) fn render(source: &str) -> String {
    let mut options = markdown::Options::gfm();
    options.compile.allow_dangerous_html = false;
    options.compile.allow_dangerous_protocol = false;
    let Ok(html) = markdown::to_html_with_options(source, &options) else {
        return format!("<p>{}</p>", escape(source));
    };
    let mut out = String::with_capacity(html.len());
    let mut rest = html.as_str();
    while !rest.is_empty() {
        let href = rest.split_once("<a href=\"");
        let image = rest.split_once("<img ");
        if let Some((before, after)) = image.filter(|(before, _)| {
            href.is_none_or(|(link_before, _)| before.len() < link_before.len())
        }) {
            out.push_str(before);
            let Some((tag, tail)) = after.split_once('>') else {
                out.push_str("<img ");
                out.push_str(after);
                break;
            };
            // The alt text is already escaped by markdown-rs. Images from
            // Markdown cannot load under this page's self-only CSP.
            if let Some(alt) = tag.split("alt=\"").nth(1).and_then(|s| s.split('"').next()) {
                out.push_str(alt);
            }
            rest = tail;
        } else if let Some((before, after)) = href {
            out.push_str(before);
            let Some((url, tail)) = after.split_once('"') else {
                out.push_str("<a href=\"");
                out.push_str(after);
                break;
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
            rest = tail;
        } else {
            out.push_str(rest);
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::render;

    #[test]
    fn gfm_tables_render_and_raw_html_remains_text() {
        let html = render("| A | B |\n| - | - |\n| x | y |\n<script>alert(1)</script>");
        assert!(html.contains("<table>"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(!html.contains("<script>"));
    }

    #[test]
    fn only_web_and_mail_links_survive_and_images_show_their_alt_text() {
        let html = render(
            "[bad](javascript:alert(1)) [irc](irc://host) [local](/local) [good](https://example.com) ![a <cat>](https://example.com/a.png)",
        );
        assert!(!html.contains("javascript:"));
        assert!(!html.contains("irc://"));
        assert!(!html.contains("href=\"/local\""));
        assert!(html.contains("href=\"https://example.com\""));
        assert!(html.contains("a &lt;cat&gt;"));
        assert!(!html.contains("<img"));
    }
}
