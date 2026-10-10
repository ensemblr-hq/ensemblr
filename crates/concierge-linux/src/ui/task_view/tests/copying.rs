//! Selecting and copying the history's text: the user's own messages select
//! as typed, Select All and Ctrl+A take one message whole, the menu's Copy
//! keeps what was selected when it opened, and the button under Claude's
//! answer copies its Markdown for a moment's "Copied".

use std::time::Duration;

use concierge_client::{Author, Entry, EntryKind, TaskStatus};
use gpui::base::TextSelection;
use gpui::{ClickEvent, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px};
use gpui_component::menu::PopupMenuItem;

use super::{attach, draw, entry, task_view};
use crate::state::diagnostics::COPIED_FOR;
use crate::ui::task_view::bind_keys;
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
            },
        ),
        entry(
            2,
            EntryKind::Message {
                author: Author::Claude,
                text: ANSWERED.to_owned(),
                attachments: Vec::new(),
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
fn ctrl_a_selects_the_message_under_the_pointer_and_ctrl_c_copies_it(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    cx.update(|_, cx| bind_keys(cx));
    attach(&model, conversation(), TaskStatus::Idle, cx);
    draw(cx);

    let bubble = cx.debug_bounds("user-message-0").unwrap();
    cx.simulate_mouse_move(bubble.center(), None, Modifiers::default());
    draw(cx);
    let focus = view.read_with(cx, |view, _| view.history_focus.clone());
    cx.update(|window, cx| window.focus(&focus, cx));
    draw(cx);

    cx.simulate_keystrokes("ctrl-a");
    draw(cx);
    assert_eq!(selected(cx).trim_end(), ASKED);

    cx.simulate_keystrokes("ctrl-c");
    assert_eq!(clipboard(cx).as_deref(), Some(ASKED));
}

#[gpui::test]
fn the_menus_copy_keeps_what_was_selected_when_it_opened(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    attach(&model, conversation(), TaskStatus::Idle, cx);
    draw(cx);

    let nothing = cx.update(|window, cx| copy_item(&TextSelection::selected_text(window, cx)));
    assert!(matches!(
        nothing,
        PopupMenuItem::Item { disabled: true, .. }
    ));

    view.update_in(cx, |view, window, cx| view.select_message(0, window, cx));
    draw(cx);
    let copy = cx.update(|window, cx| copy_item(&TextSelection::selected_text(window, cx)));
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

    view.update(cx, |view, cx| view.copy_answer(1, cx));
    assert_eq!(clipboard(cx).as_deref(), Some(ANSWERED));
    assert_eq!(view.read_with(cx, |view, _| view.copied), Some(1));

    cx.executor()
        .advance_clock(COPIED_FOR + Duration::from_millis(100));
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, _| view.copied), None);
}
