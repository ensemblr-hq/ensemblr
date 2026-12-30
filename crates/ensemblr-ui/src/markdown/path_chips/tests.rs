use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gpui::base::Root;
use gpui::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};
use gpui_component::text::{SelectionFormat, TextView, TextViewState};

use super::{Cited, Confirmed, OpenPath, PathChips, label};
use crate::markdown::tests::settle;
use crate::markdown::{Answers, Shown};
use crate::timeline::chips::WrapChip;

const KEY: &str = "answer-1";

/// The confirmed set of `spans`: each span's text and the file it stands for.
fn confirmed(spans: &[(&str, &str)]) -> Confirmed {
    Arc::new(
        spans
            .iter()
            .map(|(code, path)| ((*code).to_owned(), PathBuf::from(path)))
            .collect::<HashMap<_, _>>(),
    )
}

/// An open callback that does nothing.
fn no_open() -> OpenPath {
    Arc::new(|_, _, _, _| {})
}

/// A wrapper that puts each chip in an element of its own, as an app's does.
fn holder() -> WrapChip {
    Arc::new(|key, _, _, chip, _| {
        div()
            .id(SharedString::from(format!("held-{key}")))
            .child(chip)
            .into_any_element()
    })
}

/// An answer drawn through a state, as the timeline draws it, its chips
/// wrapped: its paths can change between frames.
struct Drawn {
    state: Entity<TextViewState>,
    paths: Option<(Confirmed, u64)>,
    open: OpenPath,
    format: SelectionFormat,
}

impl Render for Drawn {
    /// Draws the answer.
    ///
    /// The inputs are the window and context, unused. Returns the answer's
    /// Markdown view.
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        let answers = Answers::answer(Shown::DEFAULT);
        let answers = match &self.paths {
            Some((confirmed, generation)) => {
                let key = SharedString::from(KEY);
                let open = self.open.clone();
                let chips = PathChips::new(key, confirmed.clone(), *generation, open);
                answers.paths(chips.wrapped(holder()))
            }
            None => answers,
        };
        div().w(px(720.)).child(
            TextView::new(&self.state)
                .selectable(true)
                .selection_format(self.format)
                .plugin(answers),
        )
    }
}

/// Opens a window drawing `markdown` through a state, with `paths` as the
/// confirmed set and its generation and `open` called with a clicked chip's
/// path. Returns the view and the window's context, which `cx` makes.
fn open<'a>(
    markdown: &'static str,
    paths: Option<(Confirmed, u64)>,
    open: OpenPath,
    cx: &'a mut TestAppContext,
) -> (Entity<Drawn>, &'a mut VisualTestContext) {
    cx.update(gpui_component::init);
    let state = cx.update(|cx| cx.new(|cx| TextViewState::markdown(markdown, cx)));
    let mut held = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Drawn {
            state,
            paths,
            open,
            format: SelectionFormat::Plain,
        });
        held = Some(view.clone());
        Root::new(view, window, cx)
    });
    settle(cx, 3);
    (held.expect("the view was made"), cx)
}

/// The selector of the chip whose span opens at byte `at`.
fn chip(at: usize) -> &'static str {
    Box::leak(format!("inline-chip-{KEY}-{at}").into_boxed_str())
}

#[test]
fn a_chip_says_the_file_name_and_the_line_written() {
    let cited = |line| Cited {
        path: PathBuf::from("/work/apps/x/src/column.rs"),
        line,
    };
    assert_eq!(label(&cited(None)), "column.rs");
    assert_eq!(label(&cited(Some(40))), "column.rs:40");
}

#[gpui::test]
fn a_confirmed_inline_path_draws_as_a_chip(cx: &mut TestAppContext) {
    let markdown = "See `src/a.rs:40` for it.";
    let paths = confirmed(&[("src/a.rs:40", "/work/src/a.rs")]);
    let (_, cx) = open(markdown, Some((paths, 1)), no_open(), cx);
    assert!(cx.debug_bounds(chip(4)).is_some());
}

#[gpui::test]
fn a_confirmed_path_in_a_table_cell_draws_as_a_chip(cx: &mut TestAppContext) {
    let markdown = "| File | Note |\n| --- | --- |\n| `src/a.rs:40` | `cargo test` |";
    let paths = confirmed(&[("src/a.rs:40", "/work/src/a.rs")]);
    let (_, cx) = open(markdown, Some((paths, 1)), no_open(), cx);
    assert!(
        cx.debug_bounds(Box::leak(
            format!("inline-chip-{KEY}-cell-1-0-0").into_boxed_str()
        ))
        .is_some()
    );
    assert!(
        cx.debug_bounds(Box::leak(
            format!("inline-chip-{KEY}-cell-1-1-0").into_boxed_str()
        ))
        .is_none()
    );
}

#[gpui::test]
fn an_unconfirmed_one_stays_inline_code(cx: &mut TestAppContext) {
    let markdown = "Run `cargo test` in `src/b.rs` and `Vec<T>`.";
    let paths = confirmed(&[("src/a.rs", "/work/src/a.rs")]);
    let (_, cx) = open(markdown, Some((paths, 1)), no_open(), cx);
    for at in [4, 24, 38] {
        assert!(cx.debug_bounds(chip(at)).is_none(), "chip at {at}");
    }
}

#[gpui::test]
fn without_paths_nothing_is_a_chip(cx: &mut TestAppContext) {
    let (_, cx) = open("See `src/a.rs`.", None, no_open(), cx);
    assert!(cx.debug_bounds(chip(4)).is_none());
}

#[gpui::test]
fn confirming_a_path_parses_the_answer_again(cx: &mut TestAppContext) {
    let (view, cx) = open("See `src/a.rs`.", Some((confirmed(&[]), 0)), no_open(), cx);
    assert!(cx.debug_bounds(chip(4)).is_none());
    view.update(cx, |view, cx| {
        view.paths = Some((confirmed(&[("src/a.rs", "/work/src/a.rs")]), 1));
        cx.notify();
    });
    settle(cx, 3);
    assert!(cx.debug_bounds(chip(4)).is_some());
}

#[gpui::test]
fn selecting_across_a_chip_copies_the_text_as_written(cx: &mut TestAppContext) {
    let markdown = "See `src/a.rs:40` now.";
    let paths = confirmed(&[("src/a.rs:40", "/work/src/a.rs")]);
    let (view, cx) = open(markdown, Some((paths, 1)), no_open(), cx);
    let state = view.read_with(cx, |view, _| view.state.clone());
    state.update(cx, TextViewState::select_all);
    state.read_with(cx, |state, _| {
        assert_eq!(state.selected_text().trim(), "See src/a.rs:40 now.");
    });
    view.update(cx, |view, cx| {
        view.format = SelectionFormat::Source;
        cx.notify();
    });
    settle(cx, 3);
    state.read_with(cx, |state, _| {
        assert_eq!(state.selected_text().trim(), markdown);
    });
}

#[gpui::test]
fn pressing_a_chip_opens_its_file_at_the_line_written(cx: &mut TestAppContext) {
    let opened = Arc::new(Mutex::new(Vec::new()));
    let seen = opened.clone();
    let open_path: OpenPath = Arc::new(move |path, line, _, _| {
        seen.lock().unwrap().push((path.to_path_buf(), line));
    });
    let markdown = "See `src/a.rs:40` now.";
    let paths = confirmed(&[("src/a.rs:40", "/work/src/a.rs")]);
    let (_, cx) = open(markdown, Some((paths, 1)), open_path, cx);
    let bounds = cx.debug_bounds(chip(4)).expect("a chip");
    cx.simulate_click(bounds.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        *opened.lock().unwrap(),
        vec![(PathBuf::from("/work/src/a.rs"), Some(40))]
    );
}
