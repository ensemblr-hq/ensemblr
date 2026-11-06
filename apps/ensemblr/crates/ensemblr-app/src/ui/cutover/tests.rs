//! The cutover overlay stays inside the body below the title band.

use ensemblr_ui::theme::{self, Look};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AppContext as _, TestAppContext, WindowControls};

use crate::model::cutover::CutoverModel;
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;

#[gpui::test]
fn the_footer_and_its_actions_stay_inside_the_overlay(cx: &mut TestAppContext) {
    cx.update(|cx| theme::init_with(Look::Ensemblr, cx));
    let app = cx.new(|_| AppState::offline());
    let mut model = CutoverModel::default();
    model.begin_scan();
    app.update(cx, |app, cx| app.set_cutover_fixture(model, cx));
    let chrome = Chrome::Linux {
        controls: WindowControls {
            fullscreen: true,
            maximize: true,
            minimize: true,
            window_menu: true,
        },
        decorated: true,
    };
    let layout = cx.new(|_| Layout::in_memory());
    let (_, cx) = cx.add_window_view(|window, cx| MainWindow::new(app, layout, chrome, window, cx));
    cx.run_until_parked();

    let root = cx.debug_bounds("cutover-root").expect("the overlay");
    let footer = cx.debug_bounds("cutover-footer").expect("the footer");
    let actions = cx.debug_bounds("cutover-actions").expect("the actions");
    let bottom = |bounds: gpui::Bounds<gpui::Pixels>| bounds.origin.y + bounds.size.height;

    assert!(
        bottom(footer) <= bottom(root),
        "the footer stays in the body"
    );
    assert!(
        bottom(actions) <= bottom(footer),
        "the actions stay in the footer"
    );
}

#[gpui::test]
fn dismiss_esc_closes_the_cutover_review(cx: &mut TestAppContext) {
    cx.update(|cx| {
        theme::init_with(Look::Ensemblr, cx);
        crate::command::keys::bind(cx);
    });
    let app = cx.new(|_| AppState::offline());
    let mut model = CutoverModel::default();
    model.begin_scan();
    app.update(cx, |app, cx| {
        app.set_cutover_fixture(model, cx);
        if app.view() != crate::model::View::Cutover {
            app.show(crate::model::View::Cutover, cx);
        }
    });
    let chrome = Chrome::Linux {
        controls: WindowControls::default(),
        decorated: true,
    };
    let layout = cx.new(|_| Layout::in_memory());
    let shown = app.clone();
    let (_, cx) =
        cx.add_window_view(|window, cx| MainWindow::new(shown, layout, chrome, window, cx));
    cx.run_until_parked();
    // The keyboard is on the review, as after a click on it.
    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
    assert!(
        cx.update(|window, cx| window.focused(cx).is_some()),
        "something has the keyboard"
    );

    let root = cx.debug_bounds("cutover-root").expect("the overlay");
    cx.simulate_click(root.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    cx.dispatch_action(crate::command::Dismiss);
    cx.run_until_parked();
    assert_ne!(
        app.read_with(cx, |app, _| app.view()),
        crate::model::View::Cutover
    );
}
