//! What the pinned GPUI does with text clamped to a number of lines and given
//! an ellipsis, which every clamped text in both apps relies on.
//!
//! GPUI picks where the text ends by the widths of its own font, so a styled
//! run may change colours but not the weight or the face. The test platform
//! gives every font the same widths and can't show that.

use std::ops::Range;

use gpui::{
    HighlightStyle, IntoElement as _, ParentElement as _, Styled as _, StyledText, TestAppContext,
    VisualTestContext, div, point, px, red, size,
};

/// Draws `text`, the ranges of `marked` on a background, clamped to three
/// lines in a box 200 pixels wide, through `cx`, and returns the lines it
/// shows.
fn shown(cx: &mut VisualTestContext, text: &str, marked: &[Range<usize>]) -> Vec<String> {
    let highlight = HighlightStyle {
        background_color: Some(red()),
        ..HighlightStyle::default()
    };
    let styled = StyledText::new(text.to_owned())
        .with_highlights(marked.iter().map(|range| (range.clone(), highlight)));
    let layout = styled.layout().clone();
    cx.draw(point(px(0.), px(0.)), size(px(200.), px(400.)), |_, _| {
        div()
            .w(px(200.))
            .line_clamp(3)
            .text_ellipsis()
            .child(styled)
            .into_any_element()
    });
    layout.wrapped_text().lines().map(str::to_owned).collect()
}

/// Fails unless `lines` are three at the most and end with an ellipsis that
/// follows a start of `text`.
fn assert_cut(lines: &[String], text: &str) {
    assert!(lines.len() <= 3, "{lines:?}");
    let shown = lines.join("");
    let kept = shown.strip_suffix('…');
    let spaces_out = |text: &str| text.split_whitespace().collect::<String>();
    assert!(
        kept.is_some_and(|kept| spaces_out(text).starts_with(&spaces_out(kept))),
        "{lines:?}"
    );
}

#[gpui::test]
fn text_longer_than_its_lines_ends_with_an_ellipsis(cx: &mut TestAppContext) {
    let cx = cx.add_empty_window();
    let words = "an invoice from the plumber ".repeat(20);
    let one_word = "receipt".repeat(60);

    for text in [words.as_str(), one_word.as_str()] {
        assert_cut(&shown(cx, text, &[]), text);
        assert_cut(&shown(cx, text, &[3..10, 40..47]), text);
    }
}

#[gpui::test]
fn line_breaks_count_as_lines(cx: &mut TestAppContext) {
    let cx = cx.add_empty_window();

    assert_eq!(
        shown(cx, "one\ntwo\nthree\nfour\nfive", &[]),
        ["one", "two", "three…"]
    );
    assert_eq!(shown(cx, "one\n\nthree\nfour", &[]), ["one", "", "three…"]);
}

#[gpui::test]
fn text_that_fits_is_left_whole(cx: &mut TestAppContext) {
    let cx = cx.add_empty_window();

    assert_eq!(
        shown(cx, "one\ntwo\nthree", &[0..3, 4..7]),
        ["one", "two", "three"]
    );
    assert_eq!(shown(cx, "Pay the plumber", &[]), ["Pay the plumber"]);
}
