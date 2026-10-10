//! The recorder: it takes the next keystroke for the command being
//! rebound, before any shortcut on that keystroke runs.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use tokio::runtime::Runtime;

use super::HotkeysPane;
use crate::model::shortcuts::{Command, Keys};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::shortcuts::{self, ShortcutsModel};
use crate::ui::main_window::{Quit, key_binding};

/// The pane in a window of its own, the app's shortcuts, how many times
/// Quit ran, and the runtime the app's I/O runs on.
fn pane(
    cx: &mut TestAppContext,
) -> (
    Entity<HotkeysPane>,
    Entity<ShortcutsModel>,
    Rc<Cell<u32>>,
    &mut VisualTestContext,
    Runtime,
) {
    cx.update(gpui_component::init);
    let runtime = runtime::start().unwrap();
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    let model = cx.update(|cx| shortcuts::start(None, key_binding, cx));
    let quits = Rc::new(Cell::new(0));
    let counted = quits.clone();
    cx.update(|cx| {
        cx.on_action(move |_: &Quit, _| counted.set(counted.get() + 1));
    });
    let (pane, cx) = cx.add_window_view(|window, cx| HotkeysPane::new(app, window, cx));
    (pane, model, quits, cx, runtime)
}

fn keys_of(model: &Entity<ShortcutsModel>, command: Command, cx: &mut VisualTestContext) -> Keys {
    model.read_with(cx, |model, _| model.shortcuts().keys(command))
}

#[gpui::test]
fn a_recorded_keystroke_becomes_the_shortcut_and_doesnt_run_its_old_command(
    cx: &mut TestAppContext,
) {
    let (pane, model, quits, cx, _runtime) = pane(cx);
    // Pressed as it is, Ctrl+Q quits.
    cx.simulate_keystrokes("ctrl-q");
    assert_eq!(quits.get(), 1);

    pane.update_in(cx, |pane, window, cx| {
        pane.record(Command::NewChat, window, cx);
    });
    cx.simulate_keystrokes("ctrl-q");

    assert_eq!(quits.get(), 1, "the recorder let Quit run");
    assert_eq!(keys_of(&model, Command::NewChat, cx), Keys::ctrl("q"));
    assert_eq!(pane.read_with(cx, |pane, _| pane.recording()), None);
}

#[gpui::test]
fn esc_gives_up_and_keeps_the_old_shortcut(cx: &mut TestAppContext) {
    let (pane, model, _quits, cx, _runtime) = pane(cx);
    pane.update_in(cx, |pane, window, cx| {
        pane.record(Command::NewChat, window, cx);
    });
    cx.simulate_keystrokes("escape");

    assert_eq!(pane.read_with(cx, |pane, _| pane.recording()), None);
    assert_eq!(keys_of(&model, Command::NewChat, cx), Keys::ctrl("n"));
}

#[gpui::test]
fn a_key_without_ctrl_alt_or_super_is_refused_and_recording_goes_on(cx: &mut TestAppContext) {
    let (pane, model, _quits, cx, _runtime) = pane(cx);
    pane.update_in(cx, |pane, window, cx| {
        pane.record(Command::NextTask, window, cx);
    });
    cx.simulate_keystrokes("j");

    assert_eq!(
        pane.read_with(cx, |pane, _| pane.recording()),
        Some(Command::NextTask)
    );
    assert_eq!(keys_of(&model, Command::NextTask, cx), Keys::alt("down"));

    cx.simulate_keystrokes("f6");
    assert_eq!(keys_of(&model, Command::NextTask, cx), Keys::plain("f6"));
}
