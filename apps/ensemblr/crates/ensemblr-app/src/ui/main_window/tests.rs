//! The shell's regions draw again only when their own view notifies
//! (phase 8 step 0's spike, kept as a regression test; the plan's §3.5):
//! a keystroke in one region, or the window drawing again for a summary,
//! leaves the other regions' last frame as it was.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, Window, div,
};

use super::region;

/// A region that counts its renders.
struct Counted(Rc<Cell<u32>>);

impl Render for Counted {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        self.0.set(self.0.get() + 1);
        div().size_full()
    }
}

/// Two regions side by side, as the Main window lays the sidebar and the
/// centre out.
struct Shell {
    left: Entity<Counted>,
    right: Entity<Counted>,
    draws: Rc<Cell<u32>>,
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        self.draws.set(self.draws.get() + 1);
        div()
            .size_full()
            .flex()
            .child(div().w_1_2().h_full().child(region(self.left.clone())))
            .child(div().w_1_2().h_full().child(region(self.right.clone())))
    }
}

#[gpui::test]
fn a_region_draws_again_only_when_its_own_view_notifies(cx: &mut TestAppContext) {
    let (left, right, draws) = (Rc::default(), Rc::default(), Rc::default());
    let (shell, window) = cx.add_window_view(|_, cx| Shell {
        left: cx.new(|_| Counted(Rc::clone(&left))),
        right: cx.new(|_| Counted(Rc::clone(&right))),
        draws: Rc::clone(&draws),
    });
    window.run_until_parked();
    let (left_at, right_at): (u32, u32) = (left.get(), right.get());
    assert!(left_at >= 1 && right_at >= 1, "{left_at} {right_at}");

    let typed = window.update(|_, cx| shell.read(cx).left.clone());
    window.update(|_, cx| typed.update(cx, |_, cx| cx.notify()));
    window.run_until_parked();

    assert_eq!((left.get(), right.get()), (left_at + 1, right_at));

    let shell_at = draws.get();
    window.update(|_, cx| shell.update(cx, |_, cx| cx.notify()));
    window.run_until_parked();

    assert!(draws.get() > shell_at, "the shell didn't draw again");
    assert_eq!((left.get(), right.get()), (left_at + 1, right_at));
}

/// A blur leaves the window with no keyboard, so no window command reaches
/// its handler; the window takes the keyboard back as it next draws, and
/// the palette opens. The bench blurs between its steps.
#[gpui::test]
fn the_palette_opens_after_the_window_lost_the_keyboard(cx: &mut TestAppContext) {
    use gpui::base::Root;
    use gpui_component::WindowExt;

    use crate::command::settings::ShowPalette;
    use crate::state::layout::Layout;
    use crate::state::prefs::Prefs;
    use crate::ui::main_window::MainWindow;

    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| crate::ui::snapshots::fixtures::crowded());
    let layout = cx.new(|_| Layout::in_memory());
    cx.update(|cx| Prefs::offline(&app, cx));
    let (_, window) = cx.add_window_view(|window, cx| {
        let chrome = ensemblr_ui::title_bar::Chrome::of(window);
        let main = cx.new(|cx| MainWindow::new(app.clone(), layout.clone(), chrome, window, cx));
        Root::new(main, window, cx)
    });
    window.run_until_parked();

    window.update(Window::blur);
    window.run_until_parked();

    let live = window.update(|window, cx| window.is_action_available(&ShowPalette, cx));
    assert!(live, "the window never took the keyboard back");
    window.update(|window, cx| window.dispatch_action(Box::new(ShowPalette), cx));
    window.run_until_parked();
    assert!(
        window.update(WindowExt::has_active_dialog),
        "the palette didn't open"
    );
}
