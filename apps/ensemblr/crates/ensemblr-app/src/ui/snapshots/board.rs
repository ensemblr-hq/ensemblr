//! The board scenes (phase 7, Builder B; plan §4.1 #8-11): fifty cards,
//! the empty wells, a card mid-drag over In review, and the card menu.

use ensemblr_core::BoardColumn;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::fixtures::{crowded, empty, in_progress};
use super::{Chromes, Scene};
use crate::model::View;
use crate::state::app::{AppState, Ask};
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;

/// Every board scene.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("board", board),
        scene("board-empty", board_empty),
        scene("board-drag", board_drag),
        scene("card-menu", card_menu),
    ]
}

/// The Main window on the Board of `state`, then `then` on its state.
pub(super) fn on_board(
    state: AppState,
    then: impl FnOnce(&mut AppState, &mut gpui::Context<'_, AppState>),
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let app = cx.new(|_| state);
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    app.update(cx, |app, cx| {
        app.show(View::Board, cx);
        then(app, cx);
    });
    main.into()
}

/// Fifty cards over five columns.
fn board(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    on_board(crowded(), |_, _| {}, chrome, window, cx)
}

/// No Workspace yet: each well says so.
fn board_empty(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    on_board(empty(), |_, _| {}, chrome, window, cx)
}

/// A card mid-drag over In review: its chip off the placeholder, second there.
pub(super) fn board_drag(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    on_board(
        crowded(),
        |_, cx| {
            cx.emit(Ask::ShowDrag {
                workspace: in_progress(),
                column: BoardColumn::InReview,
                index: 1,
            });
        },
        chrome,
        window,
        cx,
    )
}

/// The selected card's menu, opened from the keyboard.
fn card_menu(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    on_board(
        crowded(),
        |app, cx| {
            app.set_cursor(Some(in_progress()), cx);
            cx.emit(Ask::CardMenu);
        },
        chrome,
        window,
        cx,
    )
}
