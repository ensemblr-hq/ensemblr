//! Spike 2 of phase 8's step 0, kept as a regression test: installing the
//! highlighter again after a fill makes the code blocks on screen ask
//! again and find their highlights, so tree-sitter runs on the worker,
//! once per content, and never inside a frame.

use gpui::base::Root;
use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, div,
};
use gpui_component::text::{TextView, TextViewState};

use super::HighlightCache;

const CODE: &str = "```rust\nfn main() {\n    let answer = 42;\n}\n```";

/// Two answers showing the same code.
struct Blocks(Vec<Entity<TextViewState>>);

impl Render for Blocks {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div().size_full().children(self.0.iter().map(TextView::new))
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

#[gpui::test]
fn code_is_highlighted_off_the_ui_thread_and_once_per_content(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    cx.update(HighlightCache::install);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let texts = vec![
            cx.new(|cx| TextViewState::markdown(CODE, cx)),
            cx.new(|cx| TextViewState::markdown(CODE, cx)),
        ];
        let view = cx.new(|_| Blocks(texts));
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    draw(cx);
    let after = cx.update(|_, cx| HighlightCache::counts(cx));
    assert_eq!(
        (after.misses, after.highlighted),
        (2, 1),
        "both blocks missed once and the worker highlighted the code once: {after:?}"
    );
    assert!(
        after.hits >= 2,
        "both blocks found it after the fill: {after:?}"
    );

    cx.run_until_parked();
    draw(cx);
    let again = cx.update(|_, cx| HighlightCache::counts(cx));
    assert_eq!(
        again.highlighted, 1,
        "nothing is highlighted twice: {again:?}"
    );
}
