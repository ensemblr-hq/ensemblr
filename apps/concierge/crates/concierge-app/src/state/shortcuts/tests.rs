//! The shortcuts' owner: what it binds in GPUI's keymap as the shortcuts
//! change, and what it keeps in the file.

use gpui::{App, Entity, KeyBinding, Keystroke, OperatingSystem, TestAppContext, actions};

use super::{ShortcutsModel, send_key, start};
use crate::model::shortcuts::{Command, KeyStyle, Keys, SendKey, Shortcuts};
use crate::shortcuts::ShortcutsFile;

actions!(shortcuts_test, [First, Second, Other]);

/// Binds New Chat and Quit to test actions of their own, and the rest to
/// one more.
fn binder(command: Command, keys: &str, cx: &App) -> Option<KeyBinding> {
    let action: Box<dyn gpui::Action> = match command {
        Command::NewChat => Box::new(First),
        Command::Quit => Box::new(Second),
        _ => Box::new(Other),
    };
    KeyBinding::load(keys, action, None, false, None, cx).ok()
}

/// The name of the action `keys` runs, if any.
fn action_on(keys: &'static str, cx: &mut TestAppContext) -> Option<String> {
    let os = cx.update(|cx| cx.platform_info().os);
    let keystroke = Keystroke::parse_with_os(keys, os).unwrap();
    cx.update(|cx| {
        let keymap = cx.key_bindings();
        let keymap = keymap.borrow();
        let (bindings, _) = keymap.bindings_for_input(&[keystroke], &[]);
        bindings
            .first()
            .map(|binding| binding.action().name().to_owned())
    })
}

fn keys(text: &str) -> Keys {
    Keys::parse(text).unwrap()
}

fn started(file: Option<ShortcutsFile>, cx: &mut TestAppContext) -> Entity<ShortcutsModel> {
    cx.update(|cx| start(file, binder, cx))
}

#[test]
fn gpui_takes_every_default_in_either_style() {
    for style in [KeyStyle::Linux, KeyStyle::Mac] {
        for command in Command::ALL {
            let text = command.default_keys_in(style).to_gpui();
            let os = match style {
                KeyStyle::Linux => OperatingSystem::Linux,
                KeyStyle::Mac => OperatingSystem::Mac,
            };
            let keystroke = Keystroke::parse_with_os(&text, os)
                .unwrap_or_else(|error| panic!("{text} in {style:?}: {error}"));
            // The main modifier is Ctrl on Linux and Command on a Mac, whatever
            // the machine the test runs on.
            let main = match style {
                KeyStyle::Linux => keystroke.modifiers.control,
                KeyStyle::Mac => keystroke.modifiers.platform,
            };
            let alt_only = matches!(command, Command::PreviousTask | Command::NextTask);
            assert_eq!(main, !alt_only, "{text} in {style:?}");
        }
    }
}

#[gpui::test]
fn the_defaults_are_bound_from_the_start(cx: &mut TestAppContext) {
    let _model = started(None, cx);
    assert_eq!(
        action_on("secondary-n", cx).as_deref(),
        Some("shortcuts_test::First")
    );
    assert_eq!(
        action_on("secondary-q", cx).as_deref(),
        Some("shortcuts_test::Second")
    );
    assert_eq!(action_on("secondary-j", cx), None);
}

#[gpui::test]
fn a_rebind_moves_the_command_at_once(cx: &mut TestAppContext) {
    let model = started(None, cx);
    model.update(cx, |model, cx| {
        model.rebind(Command::NewChat, keys("secondary-j"), cx);
    });

    assert_eq!(
        action_on("secondary-j", cx).as_deref(),
        Some("shortcuts_test::First")
    );
    assert_eq!(action_on("secondary-n", cx), None);
    // Other commands keep theirs.
    assert_eq!(
        action_on("secondary-q", cx).as_deref(),
        Some("shortcuts_test::Second")
    );
}

#[gpui::test]
fn moving_back_to_a_keystroke_binds_it_again(cx: &mut TestAppContext) {
    let model = started(None, cx);
    model.update(cx, |model, cx| {
        model.rebind(Command::NewChat, keys("secondary-j"), cx);
        model.rebind(Command::NewChat, keys("secondary-shift-j"), cx);
        model.reset(Command::NewChat, cx);
    });

    assert_eq!(
        action_on("secondary-n", cx).as_deref(),
        Some("shortcuts_test::First")
    );
    assert_eq!(action_on("secondary-j", cx), None);
    assert_eq!(action_on("secondary-shift-j", cx), None);
}

#[gpui::test]
fn bindings_of_others_on_the_same_keys_survive_a_rebind(cx: &mut TestAppContext) {
    // As gpui-component's own bindings do.
    cx.update(|cx| {
        let other =
            KeyBinding::load("secondary-j", Box::new(Other), None, false, None, cx).unwrap();
        cx.bind_keys([other]);
    });
    let model = started(None, cx);
    model.update(cx, |model, cx| {
        model.rebind(Command::NewChat, keys("secondary-j"), cx);
        model.rebind(Command::NewChat, keys("secondary-m"), cx);
    });

    assert_eq!(
        action_on("secondary-j", cx).as_deref(),
        Some("shortcuts_test::Other")
    );
}

#[gpui::test]
fn changes_are_written_and_read_back_on_the_next_start(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("concierge/shortcuts.json");
    let model = started(Some(ShortcutsFile::at(path.clone())), cx);
    model.update(cx, |model, cx| {
        model.rebind(Command::Quit, keys("secondary-shift-q"), cx);
        model.set_send_key(SendKey::CtrlEnter, cx);
    });
    cx.run_until_parked();

    let (saved, _) = ShortcutsFile::at(path).load().unwrap();
    assert_eq!(
        saved,
        Shortcuts::default()
            .rebind(Command::Quit, keys("secondary-shift-q"))
            .with_send_key(SendKey::CtrlEnter)
    );
}

#[gpui::test]
fn the_send_key_follows_the_setting(cx: &mut TestAppContext) {
    assert_eq!(cx.update(|cx| send_key(cx)), SendKey::Enter);
    let model = started(None, cx);
    model.update(cx, |model, cx| model.set_send_key(SendKey::CtrlEnter, cx));
    assert_eq!(cx.update(|cx| send_key(cx)), SendKey::CtrlEnter);
}

#[gpui::test]
fn a_reset_of_everything_unbinds_every_change(cx: &mut TestAppContext) {
    let model = started(None, cx);
    model.update(cx, |model, cx| {
        model.rebind(Command::NewChat, keys("secondary-j"), cx);
        model.rebind(Command::Quit, keys("secondary-shift-q"), cx);
        model.reset_all(cx);
    });

    assert!(!model.read_with(cx, |model, _| model.shortcuts().any_changed()));
    assert_eq!(
        action_on("secondary-n", cx).as_deref(),
        Some("shortcuts_test::First")
    );
    assert_eq!(
        action_on("secondary-q", cx).as_deref(),
        Some("shortcuts_test::Second")
    );
    assert_eq!(action_on("secondary-shift-q", cx), None);
}
