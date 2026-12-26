use ensemblr_client::TerminalOp;
use ensemblr_core::terminal::{Input, Key, Mods, TerminalFont};
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use gpui_component::{ActiveTheme as _, Theme, ThemeMode};

use super::TerminalView;
use crate::model::dock::testing::terminal_id;
use crate::model::terminal::fixtures;
use crate::state::layout::Layout;
use crate::state::terminal::TerminalModel;
use crate::ui::snapshots::fixtures::crowded;

/// A terminal view in a window of its own, offline, typing or not.
fn shown(
    takes_input: bool,
    cx: &mut TestAppContext,
) -> (
    Entity<TerminalView>,
    Entity<TerminalModel>,
    &mut VisualTestContext,
) {
    cx.update(ensemblr_ui::theme::init);
    let model =
        cx.new(|_| TerminalModel::offline(terminal_id(3), takes_input, fixtures::fresh_shell()));
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    let (view, window) = cx.add_window_view(|window, cx| {
        TerminalView::new(
            model.clone(),
            app.clone(),
            layout.clone(),
            &TerminalFont::default(),
            window,
            cx,
        )
    });
    window.update(|window, _| window.activate_window());
    window.run_until_parked();
    (view, model, window)
}

fn key(key: Key, ctrl: bool) -> TerminalOp {
    TerminalOp::Input {
        input: Input::Key {
            key,
            mods: Mods {
                ctrl,
                ..Mods::default()
            },
        },
    }
}

#[gpui::test]
fn a_focused_shell_takes_every_key_but_the_apps(cx: &mut TestAppContext) {
    let (view, model, window) = shown(true, cx);
    window.update(|window, cx| view.update(cx, |view, cx| view.focus(window, cx)));
    window.run_until_parked();

    window.simulate_keystrokes("l s ctrl-b ctrl-r enter escape");
    let sent = window.update(|_, cx| model.read(cx).sent());
    assert_eq!(
        sent,
        [
            TerminalOp::Input {
                input: Input::Text("l".into())
            },
            TerminalOp::Input {
                input: Input::Text("s".into())
            },
            key(Key::Char('b'), true),
            key(Key::Char('r'), true),
            key(Key::Enter, false),
            key(Key::Escape, false),
        ]
    );

    let before = sent.len();
    let app_chord = if cfg!(target_os = "macos") {
        "cmd-r"
    } else {
        "ctrl-shift-r"
    };
    window.simulate_keystrokes(&format!("{app_chord} ctrl-pagedown f6"));
    assert_eq!(window.update(|_, cx| model.read(cx).sent().len()), before);
}

#[gpui::test]
fn a_scripts_pane_takes_no_keys_and_no_focus(cx: &mut TestAppContext) {
    let (view, model, window) = shown(false, cx);
    window.update(|window, cx| view.update(cx, |view, cx| view.focus(window, cx)));
    window.run_until_parked();
    let focused = window.update(|window, cx| view.read(cx).focus.is_focused(window));
    assert!(!focused);

    window.simulate_keystrokes("a ctrl-c enter");
    assert!(window.update(|_, cx| model.read(cx).sent().is_empty()));
}

#[gpui::test]
fn the_grid_fits_the_view_and_shows_the_output(cx: &mut TestAppContext) {
    let (_, model, window) = shown(true, cx);
    let screen = window.update(|_, cx| model.read(cx).screen().cloned());
    let screen = screen.expect("the first paint fits it");
    assert!(screen.size().cols >= 80, "{:?}", screen.size());
    assert!(screen.lines()[0].text().contains("pricing-page-copy"));
}

#[gpui::test]
fn a_right_click_opens_the_terminals_menu(cx: &mut TestAppContext) {
    let (_, _, window) = shown(true, cx);
    let at = gpui::point(gpui::px(40.), gpui::px(40.));
    window.simulate_mouse_down(at, gpui::MouseButton::Right, gpui::Modifiers::none());
    window.simulate_mouse_up(at, gpui::MouseButton::Right, gpui::Modifiers::none());
    window.run_until_parked();
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    let open = window.update(|window, _| {
        window
            .context_stack()
            .iter()
            .any(|context| format!("{context:?}").contains("PopupMenu"))
    });
    assert!(open, "the menu opened and took the keyboard");
}

#[gpui::test]
fn a_palette_change_reaches_the_terminal_that_stays_on_screen(cx: &mut TestAppContext) {
    let (_view, model, window) = shown(true, cx);
    let before = window.update(|_, cx| model.read(cx).fitted().map(|fit| fit.palette));
    window.update(|_, cx| {
        let next = if cx.theme().is_dark() {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        };
        Theme::change(next, None, cx);
    });
    window.run_until_parked();
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    let after = window.update(|_, cx| model.read(cx).fitted().map(|fit| fit.palette));
    assert!(before.is_some() && after.is_some());
    assert_ne!(before, after, "the same view fitted the new palette");
}

#[gpui::test]
fn a_font_set_on_a_shown_terminal_changes_its_cell(cx: &mut TestAppContext) {
    let (view, model, window) = shown(true, cx);
    let before = window.update(|_, cx| model.read(cx).fitted().map(|fit| fit.cell));
    let bigger = TerminalFont {
        size: TerminalFont::default().size + 6,
        ..TerminalFont::default()
    };
    window.update(|_, cx| view.update(cx, |view, cx| view.set_font(&bigger, cx)));
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    let after = window.update(|_, cx| model.read(cx).fitted().map(|fit| fit.cell));
    assert_ne!(before, after, "the cell follows the new size");
}

#[gpui::test]
fn a_missing_family_is_set_in_the_bundled_default(cx: &mut TestAppContext) {
    let (view, _, window) = shown(true, cx);
    let missing = TerminalFont {
        family: "No Such Family 9".into(),
        ..TerminalFont::default()
    };
    window.update(|_, cx| {
        let resolved = super::resolve_font(&missing, cx.text_system());
        view.update(cx, |view, cx| view.set_font(&resolved, cx));
    });
    let family = window.update(|_, cx| view.read(cx).face.font.family.to_string());
    assert_eq!(family, ensemblr_core::terminal::DEFAULT_FONT);
}

#[gpui::test]
fn a_release_outside_the_pane_ends_the_drag(cx: &mut TestAppContext) {
    let (view, _, window) = shown(true, cx);
    let none = gpui::Modifiers::none();
    let left = gpui::MouseButton::Left;
    window.simulate_mouse_down(gpui::point(gpui::px(40.), gpui::px(40.)), left, none);
    window.simulate_mouse_move(gpui::point(gpui::px(120.), gpui::px(40.)), left, none);
    window.simulate_mouse_up(gpui::point(gpui::px(-20.), gpui::px(-20.)), left, none);

    let pressed = window.update(|_, cx| view.read(cx).pressed);
    assert_eq!(pressed, super::mouse::Pressed::None);
}
