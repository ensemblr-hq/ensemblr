use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AppContext as _, Context, IntoElement, Modifiers, Render, TestAppContext, VisualTestContext,
    Window, div,
};
use gpui_component::WindowExt;

use super::{REPOSITORY, ROUND, due, open};

/// The empty window under the invite.
struct Behind;

impl Render for Behind {
    /// Draws nothing.
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div()
    }
}

/// Draws until what was deferred has happened and shows in `window`.
fn settle(window: &mut VisualTestContext) {
    for _ in 0..3 {
        window.run_until_parked();
        window.update(|window, cx| window.draw(cx).clear(cx));
    }
}

/// A window of `cx` with the invite open, its motion reduced. Returns it with
/// how many times the user has answered.
fn invited(cx: &mut TestAppContext) -> (Rc<Cell<u32>>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let (_, window) = cx.add_window_view(|window, cx| {
        let behind = cx.new(|_| Behind);
        gpui::base::Root::new(behind, window, cx)
    });
    let answers = Rc::new(Cell::new(0));
    let counted = Rc::clone(&answers);
    window.update(|window, cx| {
        open(
            "Ensemblr",
            || div().into_any_element(),
            move |_| counted.set(counted.get() + 1),
            window,
            cx,
        );
    });
    settle(window);
    assert!(window.update(WindowExt::has_active_dialog));
    (answers, window)
}

/// Clicks the middle of what `selector` names in `window`.
#[track_caller]
fn click(window: &mut VisualTestContext, selector: &'static str) {
    let button = window.debug_bounds(selector).expect("it is drawn");
    window.simulate_click(button.center(), Modifiers::default());
    settle(window);
}

#[gpui::test]
fn starring_opens_the_repository_and_answers_once(cx: &mut TestAppContext) {
    let (answers, window) = invited(cx);

    click(window, "dialog-ok");

    assert_eq!(window.opened_url().as_deref(), Some(REPOSITORY));
    assert_eq!(answers.get(), 1);
    assert!(!window.update(WindowExt::has_active_dialog));
}

#[gpui::test]
fn declining_answers_without_opening_the_browser(cx: &mut TestAppContext) {
    let (answers, window) = invited(cx);

    click(window, "dialog-cancel");

    assert_eq!(window.opened_url(), None);
    assert_eq!(answers.get(), 1);
    assert!(!window.update(WindowExt::has_active_dialog));
}

#[gpui::test]
fn escape_declines(cx: &mut TestAppContext) {
    let (answers, window) = invited(cx);

    window.simulate_keystrokes("escape");
    settle(window);

    assert_eq!(window.opened_url(), None);
    assert_eq!(answers.get(), 1);
}

#[test]
fn an_answer_holds_until_the_round_is_raised() {
    assert!(due(0), "never asked");
    assert!(due(ROUND - 1), "answered an earlier round");
    assert!(!due(ROUND));
    assert!(
        !due(ROUND + 1),
        "answered in a newer build, since rolled back"
    );
}
