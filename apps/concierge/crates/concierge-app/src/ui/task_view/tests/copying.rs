//! Selecting and copying the history's text: the user's own messages select
//! as typed, Select All and Ctrl+A (⌘A on a Mac) take one message whole, the
//! menu's Copy keeps what was selected when it opened, and the button under
//! Claude's answer copies its Markdown for a moment's "Copied". A click
//! elsewhere in the history leaves the keyboard where it was.

use crate::model::rows::Fold;
use std::time::Duration;

use concierge_client::{Author, Entry, EntryKind, TaskStatus};
use gpui::base::TextSelection;
use gpui::{
    ClickEvent, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};
use gpui_component::menu::PopupMenuItem;

use super::{attach, draw, entry, history, task_view};
use crate::state::diagnostics::COPIED_FOR;
use crate::ui::task_view::menu::copy_item;

/// What the user typed: Markdown would make a heading and emphasis of it.
const ASKED: &str = "Sort *these*\n  # by date";

/// What Claude answered, as the Markdown it wrote.
const ANSWERED: &str = "Sorted them **by date**.";

/// A finished turn: the user's message at item 0, Claude's answer at 1.
fn conversation() -> Vec<Entry> {
    vec![
        entry(
            1,
            EntryKind::Message {
                author: Author::User,
                text: ASKED.to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sender: None,
            },
        ),
        entry(
            2,
            EntryKind::Message {
                author: Author::Claude,
                text: ANSWERED.to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sender: None,
            },
        ),
    ]
}

fn selected(cx: &mut VisualTestContext) -> String {
    cx.update(TextSelection::selected_text)
}

fn clipboard(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_, cx| cx.read_from_clipboard())
        .and_then(|item| item.text())
}

/// A left click at `at`.
fn click(at: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    draw(cx);
}

#[gpui::test]
fn dragging_over_a_users_message_selects_part_of_it(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    attach(&model, conversation(), TaskStatus::Idle, cx);
    draw(cx);

    let bubble = cx.debug_bounds("user-message-0").unwrap();
    let line = bubble.top() + px(18.);
    cx.simulate_mouse_down(
        point(bubble.left() + px(16.), line),
        MouseButton::Left,
        Modifiers::default(),
    );
    draw(cx);
    let end = point(bubble.right() - px(16.), line);
    cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::default());
    draw(cx);
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    draw(cx);

    let selected = selected(cx);
    assert!(!selected.trim().is_empty(), "nothing selected");
    assert!(ASKED.contains(selected.trim()), "{selected:?}");
}

#[gpui::test]
fn a_short_message_keeps_a_small_bubble(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    let mut history = conversation();
    history.truncate(1);
    history[0].kind = EntryKind::Message {
        author: Author::User,
        text: "Hi".to_owned(),
        attachments: Vec::new(),
        mentions: Vec::new(),
        sender: None,
    };
    attach(&model, history, TaskStatus::Idle, cx);
    draw(cx);

    let bubble = cx.debug_bounds("user-message-0").unwrap();
    assert!(bubble.size.width < px(120.), "{bubble:?}");
}

#[gpui::test]
fn select_all_takes_a_message_whole_as_it_was_written(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    attach(&model, conversation(), TaskStatus::Idle, cx);
    draw(cx);

    view.update_in(cx, |view, window, cx| view.select_message(0, window, cx));
    draw(cx);
    assert_eq!(selected(cx).trim_end(), ASKED);

    // Claude's answer selects as it reads, and alone.
    view.update_in(cx, |view, window, cx| view.select_message(1, window, cx));
    draw(cx);
    assert_eq!(selected(cx).trim(), "Sorted them by date.");
}

#[gpui::test]
fn select_all_in_a_message_selects_the_one_under_the_pointer_and_copy_copies_it(
    cx: &mut TestAppContext,
) {
    let (_view, model, cx, _kept) = task_view(cx);
    attach(&model, conversation(), TaskStatus::Idle, cx);
    draw(cx);

    // A click into the user's message gives it the keyboard.
    let bubble = cx.debug_bounds("user-message-0").unwrap();
    click(bubble.center(), cx);
    cx.simulate_keystrokes("secondary-a");
    draw(cx);
    assert_eq!(selected(cx).trim_end(), ASKED);
    cx.simulate_keystrokes("secondary-c");
    assert_eq!(clipboard(cx).as_deref(), Some(ASKED));

    // With the pointer over Claude's answer, Ctrl+A (⌘A on a Mac) takes the answer.
    let button = cx.debug_bounds("copy-answer-1").unwrap();
    cx.simulate_mouse_move(button.center(), None, Modifiers::default());
    draw(cx);
    cx.simulate_keystrokes("secondary-a");
    draw(cx);
    assert_eq!(selected(cx).trim(), "Sorted them by date.");
}

#[gpui::test]
fn a_click_on_a_row_that_is_not_a_message_leaves_the_composer_the_keyboard(
    cx: &mut TestAppContext,
) {
    let (view, model, cx, kept) = task_view(cx);
    attach(&model, history(kept.files.path()), TaskStatus::Idle, cx);
    draw(cx);
    let composer = view.read_with(cx, |view, _| view.composer().clone());
    composer.update_in(cx, |composer, window, cx| composer.focus(window, cx));
    draw(cx);
    let typing = cx.update(|window, cx| window.focused(cx));
    assert!(typing.is_some());

    // The turn's folded work, which a click opens.
    let work = cx.debug_bounds("work-0").unwrap();
    click(work.center(), cx);

    assert_eq!(cx.update(|window, cx| window.focused(cx)), typing);
    assert!(view.read_with(cx, |view, _| { view.history.is_open(&Fold::Turn(0)) }));
}

#[gpui::test]
fn the_menus_copy_keeps_what_was_selected_when_it_opened(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    attach(&model, conversation(), TaskStatus::Idle, cx);
    draw(cx);

    let nothing =
        cx.update(|window, cx| copy_item(&TextSelection::selected_text(window, cx)).into_item(cx));
    assert!(matches!(
        nothing,
        PopupMenuItem::Item { disabled: true, .. }
    ));

    view.update_in(cx, |view, window, cx| view.select_message(0, window, cx));
    draw(cx);
    let copy =
        cx.update(|window, cx| copy_item(&TextSelection::selected_text(window, cx)).into_item(cx));
    // The press on the menu's item clears the selection before it runs.
    cx.simulate_mouse_down(
        point(px(1.), px(1.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    draw(cx);
    assert_eq!(selected(cx), "");

    let PopupMenuItem::Item {
        disabled: false,
        handler: Some(handler),
        ..
    } = copy
    else {
        panic!("Copy is greyed out");
    };
    cx.update(|window, cx| handler(&ClickEvent::default(), window, cx));
    assert_eq!(clipboard(cx).as_deref(), Some(ASKED));
}

#[gpui::test]
fn the_answers_button_copies_its_markdown_and_says_so_for_a_moment(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    attach(&model, conversation(), TaskStatus::Idle, cx);
    draw(cx);
    assert!(cx.debug_bounds("copy-answer-1").is_some());

    view.update(cx, |view, cx| view.copy_answer(1, false, cx));
    assert_eq!(clipboard(cx).as_deref(), Some(ANSWERED));
    assert_eq!(view.read_with(cx, |view, _| view.copied), Some(1));

    cx.executor()
        .advance_clock(COPIED_FOR + Duration::from_millis(100));
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, _| view.copied), None);
}
