//! The bar's run button (Ensemblr 0.2's dock): the default script's icon,
//! name and chord, which runs it, or Stop while a script runs, both through
//! `RunOrStopDefaultScript`; beside it a menu of every run script, which
//! runs the one picked (`RunScript`, as the Run menu does), and Configure,
//! the Repository's Scripts pane. With no run scripts it is Set up scripts.

use ensemblr_core::WorkspaceId;
use ensemblr_core::setup::SettingsPane;
use ensemblr_core::terminal::{offered_locally, script_label};
use ensemblr_ui::menu::{Mark, Menu, Row};
use ensemblr_ui::nested::InBar as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::split_button::{self, Half};
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, Context, DismissEvent, Entity, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, anchored, deferred, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::PopupMenu;
use gpui_component::{Disableable as _, Icon, IconName};

use super::{DockView, run_icon};
use crate::command::settings::open_repo;
use crate::command::terminals::{RunOrStopDefaultScript, RunScript, TerminalCommand};
use crate::command::{CommandId, find};
use crate::model::dock::{self, DockFacts, RunButton};
use crate::state::app::AppState;
use crate::strings::commands::chord;
use crate::strings::terminals as words;
use crate::ui::open_in::POPUP;

/// The menu's least width.
const MENU_WIDTH: f32 = 200.;

/// The run scripts' menu, while it is open.
pub(super) struct RunMenu {
    menu: Entity<PopupMenu>,
    _dismissed: Subscription,
}

/// `text`, with the chord the run button's command is bound to muted at
/// its right: the button is too short for its keycap (`ensemblr_ui::nested`).
fn with_keys(text: String) -> Tip {
    let keys = find(CommandId::Terminal(TerminalCommand::RunOrStopDefaultScript))
        .and_then(|command| command.keys.global())
        .map(chord);
    match keys {
        Some(keys) => Tip::new(text).shortcut(keys),
        None => Tip::new(text),
    }
}

/// The run button of the dock on screen, `open` or collapsed.
pub(super) fn run_button(
    view: &DockView,
    facts: &DockFacts,
    open: bool,
    cx: &Context<'_, DockView>,
) -> AnyElement {
    let workspace = facts.workspace;
    let (main, offered) = match dock::run_button(facts) {
        RunButton::SetUp => {
            let app = view.app.clone();
            // 24 px like every control in the bar; its hit target the floor.
            return ensemblr_ui::nested::hit_zone(
                "dock-set-up-scripts-zone",
                ensemblr_ui::nested::BAR_CONTROL,
            )
            .on_click(move |_, window, cx| configure(&app, workspace, window, cx))
            .child(
                Button::new("dock-set-up-scripts")
                    .ghost()
                    .in_bar()
                    .icon(IconName::Settings)
                    .label(words::SET_UP_SCRIPTS)
                    .debug_selector(|| "dock-set-up-scripts".to_owned()),
            )
            .into_any_element();
        }
        RunButton::Stop { script } => (
            Button::new("dock-run")
                .icon(IconName::Square)
                .label(words::STOP)
                .tip(with_keys(words::stop_script(&script))),
            true,
        ),
        RunButton::Run { script, offered } => {
            let name = script_label(&script.name);
            let button = Button::new("dock-run")
                .icon(Icon::default().path(run_icon(script.icon)))
                .label(name.clone())
                .disabled(!offered)
                .tip(if offered {
                    with_keys(words::run_script(&name))
                } else {
                    Tip::new(words::NOT_AVAILABLE_HERE)
                });
            (button, offered)
        }
    };
    let main = main
        .outline()
        .probe("dock-run")
        .debug_selector(|| "dock-run".to_owned());
    // Each half's click is on its zone, which reaches the 28 px floor round
    // the 24 px button (`ensemblr_ui::split_button::compact_half`).
    let main =
        split_button::compact_half("dock-run-zone", main, Half::Main).when(offered, |zone| {
            zone.on_click(|_, window, cx| {
                window.dispatch_action(Box::new(RunOrStopDefaultScript), cx);
            })
        });
    let more = Button::new("dock-run-more")
        .outline()
        .icon(IconName::ChevronDown)
        .tip(words::RUN_SCRIPTS)
        .debug_selector(|| "dock-run-more".to_owned())
        .probe("dock-run-more");
    let more = split_button::compact_half("dock-run-more-zone", more, Half::More)
        // The open menu closes itself on this press, before the click
        // lands: note that it was open, so the click closes it rather than
        // reopening.
        .capture_any_mouse_down(cx.listener(|this, _, _, _| {
            this.run_menu_was_open = this.run_menu.is_some();
        }))
        .on_click(cx.listener(|this, _, window, cx| {
            if std::mem::take(&mut this.run_menu_was_open) {
                this.run_menu = None;
                cx.notify();
            } else {
                this.toggle_run_menu(window, cx);
            }
        }));
    div()
        .relative()
        .flex_none()
        .child(split_button::compact(main, more))
        .when_some(view.run_menu.as_ref(), |button, menu| {
            button.child(menu_at(menu, open))
        })
        .into_any_element()
}

/// The menu, drawn over everything from the button's right edge: under it
/// when the dock is open, over it when the bar sits at the window's foot.
fn menu_at(menu: &RunMenu, open: bool) -> impl IntoElement {
    let (place, anchor) = if open {
        (div().absolute().top_full().right_0(), Anchor::TopRight)
    } else {
        (div().absolute().top_0().right_0(), Anchor::BottomRight)
    };
    place.child(
        deferred(
            anchored()
                .anchor(anchor)
                .snap_to_window_with_margin(px(ensemblr_ui::menu::EDGE))
                .child(div().my_1().child(menu.menu.clone())),
        )
        .with_priority(POPUP),
    )
}

impl DockView {
    /// Opens the run scripts' menu with the keyboard in it, or closes it.
    pub(crate) fn toggle_run_menu(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.run_menu.take().is_some() {
            cx.notify();
            return;
        }
        let Some((facts, _)) = self.shown(cx) else {
            return;
        };
        let app = self.app.clone();
        let back = window.focused(cx);
        // The keyboard's place before the menu opened, so the menu finds the
        // chord the run button's command is bound to there.
        let context = back.clone();
        let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
            let menu = match &context {
                Some(focus) => menu.action_context(focus.clone()),
                None => menu,
            };
            items(menu.min_w(px(MENU_WIDTH)), &facts, &app, window, cx)
        });
        let dismissed = cx.subscribe_in(
            &menu,
            window,
            move |this, _, _: &DismissEvent, window, cx| {
                if let Some(back) = &back {
                    window.focus(back, cx);
                }
                this.run_menu = None;
                cx.notify();
            },
        );
        menu.focus_handle(cx).focus(window, cx);
        self.run_menu = Some(RunMenu {
            menu,
            _dismissed: dismissed,
        });
        cx.notify();
    }
}

/// Every run script with its icon, the one the button runs checked with
/// its chord, then Configure.
/// The daemon runs one run script at a time, so while one runs, its row
/// shows the running dot and every other waits and says why.
fn items(
    menu: PopupMenu,
    facts: &DockFacts,
    app: &Entity<AppState>,
    window: &Window,
    cx: &App,
) -> PopupMenu {
    let running = match dock::run_actions(facts) {
        dock::RunActions::Running { script, .. } => Some(script),
        _ => None,
    };
    // The script the button runs: checked, with its chord on the right.
    let default = facts
        .scripts
        .default_script()
        .or_else(|| facts.scripts.run.first())
        .map(|script| script.name.clone());
    let rows = facts.scripts.run.iter().fold(Menu::new(), |rows, script| {
        let name = script.name.clone();
        let offered = offered_locally(script);
        let row = Row::new(script_label(&script.name))
            .icon(Icon::default().path(run_icon(script.icon)))
            .disabled(running.is_some())
            .on_click(move |_, window, cx| {
                let run = RunScript {
                    script: name.clone(),
                };
                // Once the menu has closed and given the keyboard back.
                window.defer(cx, move |window, cx| {
                    window.dispatch_action(Box::new(run), cx);
                });
            });
        let row = if running.as_deref() == Some(script.name.as_str()) {
            row.mark(Mark::Running)
        } else if default.as_ref() == Some(&script.name) {
            row.checked(true).shortcut(Box::new(RunOrStopDefaultScript))
        } else {
            row
        };
        rows.row(
            match words::run_unavailable(&script.name, offered, running.as_deref()) {
                Some(reason) => row.unavailable(reason),
                None => row,
            },
        )
    });
    let (app, workspace) = (app.clone(), facts.workspace);
    rows.separator()
        .row(
            Row::new(words::CONFIGURE)
                .icon(IconName::Settings)
                .on_click(move |_, window, cx| configure(&app, workspace, window, cx)),
        )
        .build(menu, window, cx)
}

/// Shows the Repository's Scripts pane for `workspace`'s Project.
fn configure(app: &Entity<AppState>, workspace: WorkspaceId, window: &mut Window, cx: &mut App) {
    let app = app.clone();
    window.defer(cx, move |_, cx| {
        open_repo(&app, workspace, SettingsPane::RepoScripts, cx);
    });
}
