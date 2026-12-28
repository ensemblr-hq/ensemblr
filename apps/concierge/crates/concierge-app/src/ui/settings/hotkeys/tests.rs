//! The recorder: it takes the next keystroke for the command being
//! rebound, before any shortcut on that keystroke runs.

use std::cell::Cell;
use std::rc::Rc;

use ensemblr_ui::test_support::draw;
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use tokio::runtime::Runtime;

use super::{HotkeysPane, KEYS_TAKEN, KEYS_TAKEN_OTHER, global_line, taken_note};
use crate::hotkey::{SHORTCUTS, Shortcut};
use crate::model::shortcuts::{Command, Keys, SendKey};
use crate::model::status::{Hotkey, Trigger};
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
    // Pressed as it is, Ctrl+Q (⌘Q on a Mac) quits.
    cx.simulate_keystrokes("secondary-q");
    assert_eq!(quits.get(), 1);

    pane.update_in(cx, |pane, window, cx| {
        pane.record(Command::NewChat, window, cx);
    });
    cx.simulate_keystrokes("secondary-q");

    assert_eq!(quits.get(), 1, "the recorder let Quit run");
    assert_eq!(keys_of(&model, Command::NewChat, cx), Keys::secondary("q"));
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
    assert_eq!(keys_of(&model, Command::NewChat, cx), Keys::secondary("n"));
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

#[gpui::test]
fn the_recorder_gives_up_when_the_pane_loses_the_keyboard(cx: &mut TestAppContext) {
    let (pane, model, _quits, cx, _runtime) = pane(cx);
    // Focus moves only count in the active window.
    cx.update(|window, _| window.activate_window());
    draw(cx);
    pane.update_in(cx, |pane, window, cx| {
        pane.record(Command::NewChat, window, cx);
    });
    draw(cx);

    cx.update(|window, cx| {
        let elsewhere = cx.focus_handle();
        window.focus(&elsewhere, cx);
    });
    draw(cx);
    cx.simulate_keystrokes("secondary-j");

    assert_eq!(pane.read_with(cx, |pane, _| pane.recording()), None);
    assert_eq!(keys_of(&model, Command::NewChat, cx), Keys::secondary("n"));
}

#[gpui::test]
fn down_on_the_send_key_radios_moves_the_focus_and_space_picks(cx: &mut TestAppContext) {
    let (pane, model, _quits, cx, _runtime) = pane(cx);
    let send_key =
        |cx: &mut VisualTestContext| model.read_with(cx, |model, _| model.shortcuts().send_key());
    assert_eq!(send_key(cx), SendKey::Enter);

    draw(cx);
    cx.update(|window, cx| {
        let focus = pane.read(cx).send_key_focus().clone();
        window.focus(&focus, cx);
    });
    draw(cx);
    cx.simulate_keystrokes("down");
    assert_eq!(
        send_key(cx),
        SendKey::Enter,
        "an arrow only moves the focus"
    );
    draw(cx);
    cx.simulate_keystrokes("space");
    assert_eq!(send_key(cx), SendKey::CtrlEnter);
    draw(cx);

    // From the last, Down comes round to the first.
    cx.simulate_keystrokes("down");
    assert_eq!(send_key(cx), SendKey::CtrlEnter);
    draw(cx);
    cx.simulate_keystrokes("enter");
    assert_eq!(send_key(cx), SendKey::Enter);
}

/// The shortcuts bound, `keys` being those of the Quick panel and of sharing.
fn bound_on(keys: [&str; 2]) -> Hotkey {
    Hotkey::Bound {
        triggers: SHORTCUTS
            .iter()
            .zip(keys)
            .map(|(shortcut, keys)| Trigger {
                id: shortcut.id.to_owned(),
                keys: keys.to_owned(),
            })
            .collect(),
        configurable: false,
    }
}

/// What the rows of `hotkey` say of taken keys, the Quick panel's first.
fn notes(mac: bool, hotkey: &Hotkey) -> Vec<Option<&'static str>> {
    SHORTCUTS
        .iter()
        .map(|shortcut: &Shortcut| taken_note(mac, hotkey, shortcut).map(ensemblr_lang::Msg::get))
        .collect()
}

#[test]
fn a_mac_row_whose_keys_another_app_holds_says_so_and_only_the_quick_panels_names_the_icon() {
    let quick = Some(KEYS_TAKEN.get());
    let other = Some(KEYS_TAKEN_OTHER.get());
    let unavailable = Hotkey::Unavailable {
        reason: "another app holds the keys".to_owned(),
    };

    assert_eq!(notes(true, &bound_on(["", "⌃⌥S"])), [quick, None]);
    assert_eq!(notes(true, &bound_on(["⌃⌥Space", ""])), [None, other]);
    assert_eq!(notes(true, &unavailable), [quick, other]);
    assert_eq!(notes(true, &Hotkey::Starting), [None, None]);
    assert_eq!(notes(true, &Hotkey::Off), [None, None]);
}

#[test]
fn linux_rows_say_nothing_of_taken_keys() {
    let unavailable = Hotkey::Unavailable {
        reason: "no portal".to_owned(),
    };

    assert_eq!(notes(false, &bound_on(["", ""])), [None, None]);
    assert_eq!(notes(false, &unavailable), [None, None]);
}

#[test]
fn the_global_shortcuts_line_names_the_desktop_only_on_linux() {
    assert!(global_line(false).get().contains("desktop"));
    assert!(!global_line(true).get().contains("desktop"));
}
