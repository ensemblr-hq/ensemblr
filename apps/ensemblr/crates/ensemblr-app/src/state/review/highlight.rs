//! Syntax colours for the code surface (plan §3.2): gpui-component's
//! tree-sitter highlighter, run on the background executor over one
//! side's whole text, sliced into each line's runs and kept by content,
//! language and theme, so a diff opened again, or the other side of the
//! same text, parses nothing. The first frame draws in the text colour;
//! the colours swap in on the next, with no reflow. Old and new parse
//! apart, so a removed line has its own syntax. Above the display cap
//! nothing is highlighted.

use std::ops::Range;
use std::sync::Arc;

use ensemblr_core::review::ContentHash;
use ensemblr_ui::highlight::readable;
use ensemblr_ui::theme::{code_surface, code_theme};
use gpui::{App, Global, HighlightStyle, Hsla};
use gpui_component::ActiveTheme as _;
use gpui_component::Rope;
use gpui_component::highlighter::{HighlightTheme, SyntaxHighlighter};

use super::text_cache::Lru;
use crate::model::review::language::TEXT;
use crate::model::review::text::Lines;

/// How many bytes of colours the app keeps. A 12,000-line file's are about
/// 7 MB, so a count of texts (the plan's §3.1 said 32) could hold 200 MB.
const BUDGET: usize = 32 * 1024 * 1024;

/// One line's colours: byte ranges within the line.
pub(crate) type Runs = Vec<(Range<usize>, HighlightStyle)>;

/// A text's colours, a line at a time.
#[derive(Debug, Default)]
pub(crate) struct Highlighted {
    lines: Vec<Runs>,
}

impl Highlighted {
    /// About how many bytes it holds.
    pub(crate) fn bytes(&self) -> usize {
        let run = size_of::<(Range<usize>, HighlightStyle)>();
        self.lines
            .iter()
            .map(|runs| size_of::<Runs>() + runs.capacity() * run)
            .sum()
    }

    /// Line `line`'s runs; none past the end.
    pub(crate) fn line(&self, line: u32) -> &[(Range<usize>, HighlightStyle)] {
        usize::try_from(line)
            .ok()
            .and_then(|line| self.lines.get(line))
            .map_or(&[], Vec::as_slice)
    }
}

/// What a highlighted text is kept by.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Key {
    hash: ContentHash,
    language: &'static str,
    look: Look,
}

/// What colours depend on besides the text: the mode and the code theme.
/// The highlight theme's own name is the app theme's, whatever the code
/// theme, so it can't key the cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Look {
    dark: bool,
    /// The code theme's index; `CodeTheme` has no `Hash`.
    code: Option<u8>,
}

impl Look {
    /// The look `cx` has now.
    pub(crate) fn now(cx: &App) -> Self {
        Self {
            dark: cx.theme().is_dark(),
            code: code_theme(cx).map(|code| code as u8),
        }
    }
}

impl Key {
    /// `hash`'s text as `language`, in the theme `cx` has now.
    pub(crate) fn of(hash: ContentHash, language: &'static str, cx: &App) -> Self {
        Self {
            hash,
            language,
            look: Look::now(cx),
        }
    }

    /// The look it was coloured for.
    pub(crate) fn look(&self) -> Look {
        self.look
    }

    /// Whether there is anything to highlight.
    pub(crate) fn worth_it(&self) -> bool {
        self.language != TEXT
    }
}

/// The highlighted texts the app keeps.
#[derive(Debug)]
pub(crate) struct HighlightCache(Lru<Key, Arc<Highlighted>>);

impl Default for HighlightCache {
    fn default() -> Self {
        Self(Lru::new(BUDGET))
    }
}

impl Global for HighlightCache {}

impl HighlightCache {
    /// `key`'s colours, if they are kept.
    pub(crate) fn get(key: &Key, cx: &mut App) -> Option<Arc<Highlighted>> {
        cx.default_global::<Self>().0.get(key)
    }

    /// Keeps `highlighted` as `key`'s, forgetting the colours used longest
    /// ago once they cost more than [`BUDGET`].
    pub(crate) fn put(key: Key, highlighted: Arc<Highlighted>, cx: &mut App) {
        let bytes = highlighted.bytes();
        cx.default_global::<Self>().0.put(key, highlighted, bytes);
    }
}

/// One text is coloured at a time across the app: a 12,000-line file's
/// parse holds tens of MB while it runs, and a burst of opens would run one
/// a core and leave the allocator holding all of it.
static PARSES: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);

/// [`highlight`], waiting its turn on the background executor: a document
/// that goes before its turn comes drops the wait and parses nothing.
pub(crate) async fn highlight_in_turn(
    lines: Lines,
    language: &'static str,
    theme: Arc<HighlightTheme>,
    surface: Hsla,
) -> Highlighted {
    // The semaphore is never closed, so a turn always comes.
    let _turn = PARSES.acquire().await.ok();
    highlight(&lines, language, &theme, surface)
}

/// The theme to highlight in, for a background thread.
pub(crate) fn theme(cx: &App) -> Arc<HighlightTheme> {
    cx.theme().highlight_theme.clone()
}

/// The surface the review draws code on: the code theme's, else the app's.
pub(crate) fn surface(cx: &App) -> Hsla {
    code_surface(cx).map_or(cx.theme().background, |(background, _)| background)
}

/// `lines` as `language` in `theme`, each colour lifted to read on
/// `surface`: slow, so off the UI thread but in snapshots.
pub(crate) fn highlight(
    lines: &Lines,
    language: &str,
    theme: &HighlightTheme,
    surface: Hsla,
) -> Highlighted {
    let text = lines.text();
    let mut highlighter = SyntaxHighlighter::new(language);
    highlighter.update(None, &Rope::from_str(text), None);
    let styles = highlighter.styles(&(0..text.len()), theme);
    let mut out = Vec::with_capacity(usize::try_from(lines.len()).unwrap_or(0));
    let mut styles = styles.into_iter().peekable();
    for line in 0..lines.len() {
        let span = lines.span(line);
        let mut runs = Runs::new();
        while let Some((range, style)) = styles.peek() {
            if range.start >= span.end {
                break;
            }
            let (start, end) = (range.start.max(span.start), range.end.min(span.end));
            if start < end && style.color.is_some() {
                let lifted = HighlightStyle {
                    color: style.color.map(|color| readable(color, surface)),
                    ..*style
                };
                runs.push((start - span.start..end - span.start, lifted));
            }
            if range.end > span.end {
                break;
            }
            styles.next();
        }
        out.push(runs);
    }
    Highlighted { lines: out }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_component::highlighter::HighlightTheme;

    use super::highlight;
    use crate::model::review::text::Lines;

    #[test]
    fn colours_cost_what_their_runs_hold() {
        let lines = Lines::new(Arc::from("fn main() {\n    let x = 1;\n}\n"));
        let highlighted = highlight(
            &lines,
            "rust",
            &HighlightTheme::default_light(),
            gpui::white(),
        );
        let runs: usize = (0..3).map(|line| highlighted.line(line).len()).sum();

        assert!(runs > 0);
        assert!(
            highlighted.bytes()
                >= runs * size_of::<(std::ops::Range<usize>, gpui::HighlightStyle)>()
        );
    }

    #[test]
    fn colours_are_sliced_into_each_lines_own_runs() {
        let lines = Lines::new(Arc::from("fn main() {\n    let x = 1;\n}\n"));
        let highlighted = highlight(
            &lines,
            "rust",
            &HighlightTheme::default_light(),
            gpui::white(),
        );
        // `fn` and `let` are keywords on their own lines.
        let first = highlighted.line(0);
        assert!(first.iter().any(|(range, _)| range.start == 0), "{first:?}");
        let second = highlighted.line(1);
        assert!(
            second
                .iter()
                .all(|(range, _)| range.end <= "    let x = 1;".len())
        );
        assert_eq!(highlighted.line(9).len(), 0, "no runs past the end");
    }
}
