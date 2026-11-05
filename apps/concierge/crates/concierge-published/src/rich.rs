//! What an answer shows beyond text on the page (ADR 0132): a `chart`
//! block as its chart, and a picture by the bytes published with the copy.

use std::fmt::Write as _;

use ensemblr_chart::{LANGUAGE, Palette, parse, to_svg};

use super::escape;
use crate::{CopyPage, Preview};

/// How wide a chart's SVG is drawn; the page scales it to its column.
const CHART_WIDTH: f64 = 720.0;
/// How tall, as the apps draw it.
const CHART_HEIGHT: f64 = 240.0;

/// What a chart that doesn't parse says under its code block.
pub(crate) const UNDRAWN: &str = "Couldn't draw this chart.";

/// The colours charts are drawn in: text that reads on the page's light and
/// dark backgrounds, and IBM's colour-blind-safe series, which read on
/// both.
fn palette() -> Palette {
    Palette {
        text: "#2d302e".to_owned(),
        text_dark: Some("#e7e9e5".to_owned()),
        series: ["#648FFF", "#DC267F", "#FE6100", "#785EF0", "#FFB000"]
            .map(str::to_owned)
            .to_vec(),
    }
}

/// The copy's pictures that have bytes, by path, for a Markdown image to
/// show by number.
#[derive(Debug, Default)]
pub(crate) struct Pictures<'a> {
    files: Vec<(&'a str, usize)>,
}

impl<'a> Pictures<'a> {
    pub(crate) fn of(page: &CopyPage<'a>) -> Self {
        let files = page
            .copy
            .files
            .iter()
            .enumerate()
            .filter(|(index, file)| {
                file.blob.is_some() && page.previews.get(*index) == Some(&Preview::Picture)
            })
            .map(|(index, file)| (file.path.as_str(), index))
            .collect();
        Self { files }
    }

    /// The number of the picture `source` names: its path in the Scratch,
    /// or a path that ends in it, such as the absolute one. The longest
    /// match wins.
    pub(crate) fn number(&self, source: &str) -> Option<usize> {
        let source = source.strip_prefix("./").unwrap_or(source);
        self.files
            .iter()
            .filter(|(path, _)| {
                source == *path
                    || source
                        .strip_suffix(path)
                        .is_some_and(|start| start.ends_with('/'))
            })
            .max_by_key(|(path, _)| path.len())
            .map(|(_, number)| *number)
    }
}

/// `html` with each `chart` code block markdown-rs wrote replaced by its
/// chart: an SVG the reader page shows as a picture, so nothing in it runs.
/// A block that doesn't parse stays, with a muted line under it.
pub(crate) fn charts(html: &str) -> String {
    let open = format!("<pre><code class=\"language-{LANGUAGE}\">");
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some((before, after)) = rest.split_once(open.as_str()) {
        out.push_str(before);
        let Some((code, tail)) = after.split_once("</code></pre>") else {
            out.push_str(&open);
            out.push_str(after);
            return out;
        };
        match parse(&unescape(code)) {
            Ok(spec) => {
                let svg = to_svg(&spec, &palette(), CHART_WIDTH, CHART_HEIGHT);
                let alt = spec.title.as_deref().unwrap_or("A chart");
                let _ = write!(
                    out,
                    "<p><img data-svg=\"{}\" alt=\"{}\"></p>",
                    escape(&svg),
                    escape(alt)
                );
            }
            Err(_) => {
                let _ = write!(out, "{open}{code}</code></pre><p class=quiet>{UNDRAWN}</p>");
            }
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

/// The text markdown-rs escaped into a code block: `&`, `<`, `>` and `"`.
fn unescape(code: &str) -> String {
    code.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::{Pictures, UNDRAWN, charts};

    #[test]
    fn a_chart_block_becomes_its_svg_as_a_picture() {
        let html = charts(
            "<p>Spend</p><pre><code class=\"language-chart\">{&quot;mark&quot;:&quot;bar&quot;,&quot;title&quot;:&quot;Q &amp; A&quot;,\
             &quot;data&quot;:{&quot;values&quot;:[{&quot;m&quot;:&quot;Jan&quot;,&quot;s&quot;:1}]},\
             &quot;encoding&quot;:{&quot;x&quot;:{&quot;field&quot;:&quot;m&quot;,&quot;type&quot;:&quot;nominal&quot;},\
             &quot;y&quot;:{&quot;field&quot;:&quot;s&quot;,&quot;type&quot;:&quot;quantitative&quot;}}}\n</code></pre><p>After</p>",
        );
        assert!(
            html.starts_with("<p>Spend</p><p><img data-svg=\"&lt;svg "),
            "{html}"
        );
        assert!(html.contains("alt=\"Q &amp; A\""), "{html}");
        assert!(!html.contains("<svg"), "{html}");
        assert!(!html.contains("language-chart"), "{html}");
        assert!(html.ends_with("<p>After</p>"), "{html}");
    }

    #[test]
    fn a_chart_that_doesnt_parse_keeps_its_code_block() {
        let block =
            "<pre><code class=\"language-chart\">{&quot;mark&quot;:&quot;pie&quot;}\n</code></pre>";
        let html = charts(block);
        assert_eq!(html, format!("{block}<p class=quiet>{UNDRAWN}</p>"));
    }

    #[test]
    fn a_picture_is_found_by_its_path_or_a_path_that_ends_in_it() {
        let pictures = Pictures {
            files: vec![("chart.png", 0), ("report/chart.png", 1)],
        };
        assert_eq!(pictures.number("chart.png"), Some(0));
        assert_eq!(pictures.number("./report/chart.png"), Some(1));
        assert_eq!(
            pictures.number("/home/ada/scratch/report/chart.png"),
            Some(1)
        );
        assert_eq!(pictures.number("/home/ada/mychart.png"), None);
        assert_eq!(pictures.number("other.png"), None);
    }
}
