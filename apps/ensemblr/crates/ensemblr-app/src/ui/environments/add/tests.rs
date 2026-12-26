//! The Add Environment dialog's keys: Enter does what its main button
//! does, and never just closes it.

use gpui::{AppContext as _, TestAppContext, VisualTestContext, px, size};
use gpui_component::WindowExt;

use crate::state::app::AppState;
use crate::state::environments::add::Progress;

#[gpui::test]
fn enter_in_the_dialog_connects_rather_than_closing_it(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    let window: &mut VisualTestContext = window;
    window.simulate_resize(size(px(1440.), px(900.)));
    let view = window.update(|window, cx| {
        let app = cx.new(|_| AppState::offline());
        let view = super::open(&app, None, window, cx);
        let host = view.read(cx).host.clone();
        host.update(cx, |input, cx| input.set_value("build-box", window, cx));
        view
    });
    window.run_until_parked();

    window.simulate_keystrokes("enter");
    window.run_until_parked();

    assert!(
        window.update(WindowExt::has_active_dialog),
        "Enter closed the dialog"
    );
    // Offline, the dial fails at once: Connect ran.
    let progress = window.update(|_, cx| view.read(cx).adding.read(cx).progress.clone());
    assert!(
        matches!(progress, Progress::Failed(_)),
        "Enter didn't connect: {progress:?}"
    );
}

#[gpui::test]
fn a_field_fault_replaces_the_last_dials_result(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    let window: &mut VisualTestContext = window;
    window.simulate_resize(size(px(1440.), px(900.)));
    let view = window.update(|window, cx| {
        let app = cx.new(|_| AppState::offline());
        let view = super::open(&app, None, window, cx);
        let host = view.read(cx).host.clone();
        host.update(cx, |input, cx| input.set_value("build-box", window, cx));
        view
    });
    window.run_until_parked();
    window.simulate_keystrokes("enter");
    window.run_until_parked();
    assert!(window.debug_bounds("environment-add-failed").is_some());

    window.update(|window, cx| {
        let port = view.read(cx).port.clone();
        port.update(cx, |input, cx| input.set_value("abc", window, cx));
        view.update(cx, super::AddView::connect);
    });
    window.run_until_parked();

    assert!(window.debug_bounds("environment-add-failed").is_none());
}
