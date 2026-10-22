//! The Task view's Publish button (ADR 0095).

use concierge_client::TaskStatus;
use gpui::TestAppContext;

use super::{attach, draw, task_view};

#[gpui::test]
fn the_publish_button_sits_in_the_header_and_opens_its_panel(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    attach(&model, Vec::new(), TaskStatus::Idle, cx);
    draw(cx);
    assert!(cx.debug_bounds("publish-button").is_some());
    assert!(cx.debug_bounds("publish-panel").is_none());

    view.update(cx, |view, cx| view.set_publish_open(true, cx));
    draw(cx);

    assert!(cx.debug_bounds("publish-panel").is_some());
}
