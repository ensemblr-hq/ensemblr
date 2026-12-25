//! The preview of the choice the keyboard is on: Markdown as Markdown, a
//! drawing as it is in monospace, on a quiet surface under a small label.

use gpui::{
    AnyElement, App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, div, px, rems,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, v_flex};

use super::Question;
use crate::markdown;
use crate::type_ramp::TypeRamp as _;
use crate::words::{tr, tr_with};

/// How tall the preview gets before it scrolls: beside the choices, and
/// under them, where it would push the choices out of a short window.
pub(super) const PREVIEW_HEIGHT: f32 = 260.;
pub(super) const STACKED_PREVIEW_HEIGHT: f32 = 160.;

/// The padding inside a framed preview.
const FRAME_PADDING: f32 = 12.;

/// The preview of the choice `focus` names, when any of the Question's
/// options has one, on a quiet surface under a small label. It stays in
/// place while the keyboard is on a choice without one, so the list doesn't
/// jump. One code block needs no surface of its own: Markdown sets it on a
/// panel.
pub(super) fn preview(
    question: &Question,
    focus: usize,
    side_by_side: bool,
    cx: &App,
) -> Option<AnyElement> {
    // Something else has nothing to preview: its field takes the room.
    if focus >= question.options.len()
        || !question
            .options
            .iter()
            .any(|option| option.preview.is_some())
    {
        return None;
    }
    let text = question
        .options
        .get(focus)
        .and_then(|option| option.preview.clone());
    let framed = text
        .as_deref()
        .is_none_or(|text| PreviewStyle::of(text) != PreviewStyle::Code);
    let muted = cx.theme().muted_foreground;
    // Named for the choice it shows.
    let heading = question.options.get(focus).map(|option| {
        tr_with(
            "ui-question-preview-of",
            &[("label", ensemblr_base::plain_label(&option.label).into())],
        )
    });
    let content = match text {
        Some(text) => preview_text(focus, &text, cx),
        None => div()
            .text_body()
            .text_color(muted)
            .child(tr("ui-question-preview-none"))
            .into_any_element(),
    };
    let height = if side_by_side {
        PREVIEW_HEIGHT
    } else {
        STACKED_PREVIEW_HEIGHT
    };
    let pane = v_flex()
        .id("question-preview")
        // A frame's padding comes out of the height, so it is as tall framed.
        .max_h(px(if framed { height - 2. * FRAME_PADDING } else { height }))
        .gap_2()
        .overflow_y_scrollbar()
        .child(
            div()
                .text_small()
                .font_weight(FontWeight::MEDIUM)
                .text_color(muted)
                .truncate()
                .children(heading),
        )
        .child(content);
    // The frame stays put around the scroller: the scrollbar wrapper
    // scrolls its element's own background and corners with the text.
    Some(if framed {
        div()
            .p(px(FRAME_PADDING))
            .rounded_lg()
            .bg(cx.theme().muted)
            .child(pane)
            .into_any_element()
    } else {
        pane.into_any_element()
    })
}

/// A preview's text: Markdown, its headings kept small to fit the pane, or
/// a drawing set as it is in monospace.
fn preview_text(focus: usize, text: &str, cx: &App) -> AnyElement {
    let text = unwrapped(text).to_owned();
    match PreviewStyle::of(&text) {
        PreviewStyle::Markdown | PreviewStyle::Code => div()
            .text_body()
            .child(
                TextView::markdown(("question-preview-text", focus), text)
                    .style(
                        markdown::text_style(crate::type_ramp::BODY)
                            .paragraph_gap(rems(0.5))
                            .heading_font_size(|level, base| match level {
                                1 | 2 => base,
                                _ => base - px(1.),
                            }),
                    )
                    .inline_code_style(markdown::inline_code())
                    // Tables on the pane's own surface, not on a box of their own.
                    .markdown_extensions(markdown::pane_tables())
                    // An agent wrote it: only a web or mail address opens.
                    .on_link_click(markdown::open_address),
            )
            .into_any_element(),
        PreviewStyle::Monospace => div()
            .id(("question-preview-drawing", focus))
            .font_family(cx.theme().mono_font_family.clone())
            .text_small()
            // Box-drawing lines join up only when the lines touch.
            .line_height(gpui::relative(1.15))
            .whitespace_nowrap()
            .overflow_x_scrollbar()
            .child(SharedString::from(text))
            .into_any_element(),
    }
}

/// How an option's preview is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PreviewStyle {
    /// As Markdown, its code fences in monospace.
    Markdown,
    /// One fenced code block and nothing else: Markdown sets it on a panel
    /// of its own, so it needs no frame around it.
    Code,
    /// As it is, in monospace: a drawing whose spaces line it up.
    Monospace,
}

impl PreviewStyle {
    /// How to set `preview`, once [`unwrapped`]. Markdown unless it looks
    /// drawn: box-drawing characters, ASCII frames, or runs of spaces that
    /// line text up outside a Markdown table. A preview with code fences is
    /// Markdown, which sets them in monospace.
    fn of(preview: &str) -> Self {
        let preview = unwrapped(preview);
        let trimmed = preview.trim();
        if trimmed.matches("```").count() == 2
            && trimmed.starts_with("```")
            && trimmed.ends_with("```")
        {
            return Self::Code;
        }
        if preview.contains("```") {
            return Self::Markdown;
        }
        let drawn = preview.lines().any(|line| {
            let text = line.trim();
            line.chars().any(|c| ('\u{2500}'..='\u{259f}').contains(&c))
                || text.starts_with("+-")
                // A Markdown table pads its cells, and isn't drawn.
                || (text.contains("   ") && !text.starts_with('|'))
        });
        if drawn {
            Self::Monospace
        } else {
            Self::Markdown
        }
    }
}

/// `preview` as it is shown: Markdown fenced as a `markdown` or `md` code
/// block, as Claude sometimes sends a mockup of a document, comes out of
/// its fence so it reads as the document rather than as its source.
fn unwrapped(preview: &str) -> &str {
    let trimmed = preview.trim();
    if trimmed.matches("```").count() != 2 {
        return preview;
    }
    let Some((language, body)) = trimmed
        .strip_prefix("```")
        .and_then(|rest| rest.split_once('\n'))
    else {
        return preview;
    };
    let markdown = matches!(
        language.trim().to_ascii_lowercase().as_str(),
        "markdown" | "md"
    );
    match body.trim_end().strip_suffix("```") {
        Some(body) if markdown => body.trim_end(),
        _ => preview,
    }
}

#[cfg(test)]
mod tests {
    use super::{PreviewStyle, unwrapped};

    #[test]
    fn drawn_previews_are_monospace_and_the_rest_markdown() {
        assert_eq!(
            PreviewStyle::of("┌──────┐\n│ Logo │\n└──────┘"),
            PreviewStyle::Monospace
        );
        assert_eq!(
            PreviewStyle::of("+------+\n| Logo |\n+------+"),
            PreviewStyle::Monospace
        );
        assert_eq!(
            PreviewStyle::of("Name      Total\nACME      1,240"),
            PreviewStyle::Monospace
        );
        assert_eq!(
            PreviewStyle::of("```rust\nfn main() {}\n```"),
            PreviewStyle::Code
        );
        assert_eq!(
            PreviewStyle::of("Before:\n```\nold\n```\nAfter:\n```\nnew\n```"),
            PreviewStyle::Markdown
        );
        assert_eq!(
            PreviewStyle::of("**Bold** summary with\n- a list"),
            PreviewStyle::Markdown
        );
    }

    #[test]
    fn a_padded_markdown_table_is_markdown_not_a_drawing() {
        let table =
            "| Vendor    | Amount    |\n| --------- | --------: |\n| Linear    |    €96.00 |";
        assert_eq!(PreviewStyle::of(table), PreviewStyle::Markdown);
    }

    #[test]
    fn markdown_fenced_as_markdown_comes_out_of_its_fence() {
        let fenced = "```markdown\n# March 2026\n\n**Total: €1,419.12**\n```";
        assert_eq!(unwrapped(fenced), "# March 2026\n\n**Total: €1,419.12**");
        assert_eq!(PreviewStyle::of(fenced), PreviewStyle::Markdown);

        // Other code stays in its fence, on its panel.
        let code = "```csv\nvendor,amount\n```";
        assert_eq!(unwrapped(code), code);
        assert_eq!(PreviewStyle::of(code), PreviewStyle::Code);
    }
}
