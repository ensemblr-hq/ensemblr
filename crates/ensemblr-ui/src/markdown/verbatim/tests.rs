use gpui::base::{Root, TextSelection};
use gpui::{
    AppContext as _, Bounds, Context, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers,
    MouseButton, ParentElement as _, Pixels, Point, Render, StyleRefinement, Styled as _,
    TestAppContext, VisualTestContext, Window, div, point, px,
};
use gpui_component::text::{TextView, TextViewStyle};

use super::verbatim;
use crate::markdown::Answer;

#[test]
fn a_fenced_block_opens_with_its_language() {
    assert_eq!(super::fenced("{}", "json"), "```json\n{}\n```");
    assert_eq!(super::fenced("ls", "bash"), "```bash\nls\n```");
}

#[test]
fn a_fenced_block_without_a_language_opens_bare() {
    assert_eq!(super::fenced("plain", ""), "```\nplain\n```");
}

#[test]
fn a_fence_stays_longer_than_the_backticks_inside_with_a_language() {
    assert_eq!(
        super::fenced("a ```` b", "bash"),
        "`````bash\na ```` b\n`````"
    );
}

#[test]
fn a_typed_message_is_a_paragraph_as_it_was_typed() {
    assert_eq!(
        verbatim("Sort *these*\n  # by date"),
        "Sort \\*these\\*\\\n&#32;&#32;\\# by date"
    );
    assert_eq!(verbatim("`````"), "\\`\\`\\`\\`\\`");
}

/// A prompt is the same face whatever its shape: how many lines it has, how
/// they end, whether one is indented or fenced never turns it into a code
/// block, so a prompt never flips between the reading face and the code face.
#[test]
fn a_message_is_never_a_code_block_whatever_its_lines_look_like() {
    for text in [
        "fix the dock\nthe band too\nand the rail",
        "Look at this\n  the indented line\nthen that",
        "thread 'main' panicked at src/ui.rs:12:5:\n  index out of bounds\nnote: run with `RUST_BACKTRACE=1`",
        "at a (x.js:1)\nat b (y.js:2)\nat c (z.js:3)",
        "Run `ls`, then:\n```\nmake\n```",
    ] {
        assert!(!verbatim(text).contains("```"), "{text:?}");
    }
    // The words stay as typed: breaks, indents and every mark.
    assert_eq!(
        verbatim("Why?\n\nlog a\n  log b\nlog c"),
        "Why\\?\\\n\\\nlog a\\\n&#32;&#32;log b\\\nlog c"
    );
}

#[test]
fn a_message_with_a_link_is_one_paragraph_with_the_link_live() {
    assert_eq!(
        verbatim("Read https://example.com/a.\n  then *this*\n\nok"),
        "Read [https\\:\\/\\/example\\.com\\/a](<https://example.com/a>)\\.\\\n\
         &#32;&#32;then \\*this\\*\\\n\\\nok"
    );
    assert_eq!(
        verbatim("see www.example.com\n"),
        "see [www\\.example\\.com](<https://www.example.com>)"
    );
}

/// Markdown in a window: Claude's text, or the user's message drawn plain
/// with a style of its own, as both apps draw it.
struct Shown {
    markdown: String,
    claude: bool,
}

impl Render for Shown {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        let view = TextView::markdown("shown", self.markdown.clone()).selectable(true);
        let view = if self.claude {
            view.plugin(Answer)
        } else {
            view.style(TextViewStyle::default().code_block(StyleRefinement::default().p_0()))
        };
        div().size_full().child(view)
    }
}

/// Opens a window showing `markdown`, drawn until its code blocks know how
/// wide they are.
fn open(markdown: String, claude: bool, cx: &mut TestAppContext) -> &mut VisualTestContext {
    cx.update(gpui_component::init);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Shown { markdown, claude });
        Root::new(view, window, cx)
    });
    for _ in 0..2 {
        cx.run_until_parked();
        draw(cx);
    }
    cx
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

/// The header of the code block that starts the text, if it has one.
fn header(cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    cx.debug_bounds("code-header-0")
}

/// Rests the pointer on the block, then presses "Copy code" at the
/// header's right end, and returns what the clipboard holds.
fn copy(cx: &mut VisualTestContext) -> String {
    let header = header(cx).expect("a code block in Claude's text has a header");
    let on_block = point(header.left() + px(4.), header.bottom() + px(8.));
    cx.simulate_mouse_move(on_block, None, Modifiers::default());
    draw(cx);
    let on_button = point(header.right() - px(10.), header.center().y);
    cx.simulate_mouse_move(on_button, None, Modifiers::default());
    draw(cx);
    cx.simulate_click(on_button, Modifiers::default());
    cx.run_until_parked();
    cx.read_from_clipboard()
        .and_then(|item| item.text())
        .unwrap_or_default()
}

#[gpui::test]
fn copy_code_copies_a_tagged_block_without_its_fence_or_language(cx: &mut TestAppContext) {
    let cx = open("```rust\nfn main() {\n    run();\n}\n```".into(), true, cx);
    assert_eq!(copy(cx), "fn main() {\n    run();\n}");
}

#[gpui::test]
fn copy_code_copies_a_block_without_a_language(cx: &mut TestAppContext) {
    let cx = open("```\nls -la ~/Documents\n```".into(), true, cx);
    assert_eq!(copy(cx), "ls -la ~/Documents");
}

#[gpui::test]
fn copy_code_keeps_blank_lines_and_backticks_inside_the_block(cx: &mut TestAppContext) {
    let code = "first\n\n```\ninner\n```\n`x` and ``y``";
    let cx = open(format!("````sh\n{code}\n````"), true, cx);
    assert_eq!(copy(cx), code);
}

#[gpui::test]
fn a_message_the_user_typed_gets_no_header(cx: &mut TestAppContext) {
    let typed = "Run this:\n```rust\nfn main() {}\n```";
    let cx = open(verbatim(typed), false, cx);
    let middle = point(px(20.), px(10.));
    cx.simulate_mouse_move(middle, None, Modifiers::default());
    draw(cx);
    assert_eq!(header(cx), None);
}

/// Drags from `from` to `to` and returns what the window has selected.
fn drag(from: Point<Pixels>, to: Point<Pixels>, cx: &mut VisualTestContext) -> String {
    cx.simulate_mouse_move(from, None, Modifiers::default());
    draw(cx);
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    draw(cx);
    cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
    draw(cx);
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    draw(cx);
    cx.run_until_parked();
    cx.update(TextSelection::selected_text)
}

const AROUND: &str =
    "Before the code.\n\n```rust\nlet a = 1;\n\nlet b = 2;\n```\n\nAfter the code.";

#[gpui::test]
fn a_drag_over_an_answer_takes_its_code_in_place(cx: &mut TestAppContext) {
    let cx = open(AROUND.into(), true, cx);
    let selected = drag(point(px(1.), px(5.)), point(px(600.), px(400.)), cx);
    assert_eq!(
        selected.trim_end(),
        "Before the code.\nlet a = 1;\n\nlet b = 2;\nAfter the code."
    );
}

#[gpui::test]
fn a_drag_inside_a_block_selects_part_of_its_code(cx: &mut TestAppContext) {
    let cx = open("```\nlet a = 1;\n```".into(), true, cx);
    let line = header(cx).expect("a header").bottom() + px(8.);
    let selected = drag(point(px(13.), line), point(px(40.), line), cx);
    let selected = selected.trim_end();
    assert!(
        "let a = 1;".starts_with(selected) && !selected.is_empty(),
        "selected {selected:?}"
    );
}

#[gpui::test]
fn copy_code_is_in_reach_of_the_keyboard(cx: &mut TestAppContext) {
    let cx = open("```\nmake check\n```".into(), true, cx);
    // What Root's Tab does, as gpui-component's own button tests take it.
    for _ in 0..3 {
        cx.update(Window::focus_next);
        draw(cx);
        let enter = Keystroke::parse("enter").expect("a keystroke");
        cx.simulate_event(KeyDownEvent {
            keystroke: enter.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(KeyUpEvent { keystroke: enter });
        cx.run_until_parked();
        if cx.read_from_clipboard().is_some() {
            break;
        }
    }
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("make check"));
}

/// A message with a link in it, as a user might type one.
const LINKED: &str = "Read https://example.com/a now.\n  and *this* too";

#[gpui::test]
fn a_message_with_a_link_selects_and_copies_as_typed(cx: &mut TestAppContext) {
    let cx = open(verbatim(LINKED), false, cx);
    let selected = drag(point(px(1.), px(2.)), point(px(600.), px(400.)), cx);
    assert_eq!(selected.trim_end(), LINKED);
    assert_eq!(
        cx.opened_url(),
        None,
        "a drag over a link doesn't follow it"
    );
}

#[gpui::test]
fn a_click_on_a_link_in_a_message_opens_it(cx: &mut TestAppContext) {
    let cx = open(verbatim(LINKED), false, cx);
    // "Read " is about 30 px wide; the link runs on past 100.
    let on_link = point(px(70.), px(8.));
    cx.simulate_mouse_move(on_link, None, Modifiers::default());
    draw(cx);
    cx.simulate_click(on_link, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/a"));
}
