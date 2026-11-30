//! General: the composer, the timeline, the language, notifications,
//! power, updates, the compute queue, the default Permission mode, the
//! root directory and open at login (phase 15 §1.2, Builder
//! C).

use ensemblr_ui::type_ramp::TypeRamp as _;
use std::path::PathBuf;

use ensemblr_desktop::login::DecidedBy;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{group, locked_value, section};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Action as _, AnyElement, AnyView, App, Context, Entity, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, Window, div,
};
use gpui_component::button::Button;
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex};

use super::confirm_root;
use super::pane::PaneContext;
use super::row::form::{Form, pane_view, stack};
use super::row::{Badge, Off, RowState, badge_pill, setting_row, setting_row_over};
use crate::command::OpenAtLogin;
use crate::model::settings::panes::GroupId;
use crate::model::settings::{Pane, root};
use crate::state::config::ConfigModel;
use crate::strings::environments as env_words;
use crate::strings::settings_rows as words;

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let app = context.app.clone();
    pane_view(context, window, cx, |config, window, cx| GeneralPane {
        form: Form::new(Pane::General, config, window, cx),
        _app_changes: cx.observe(&app, |_, _, cx| cx.notify()),
        app,
    })
}

/// General, while it shows.
struct GeneralPane {
    form: Form,
    app: Entity<crate::state::app::AppState>,
    _app_changes: Subscription,
}

impl std::fmt::Debug for GeneralPane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GeneralPane").finish_non_exhaustive()
    }
}

impl Render for GeneralPane {
    /// Draws General for this Environment, with local-only update and startup controls.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let skip = [GroupId::Updates, GroupId::Storage, GroupId::Startup];
        let mut sections = self.form.groups(&skip, window, cx);
        let elsewhere = self.form.config().read(cx).is_elsewhere();
        if !elsewhere {
            sections.push(self.updates(cx));
        }
        sections.push(storage(self.form.config(), cx));
        if !elsewhere {
            sections.push(startup(cx));
        }
        stack(sections)
    }
}

impl GeneralPane {
    /// Shows the local updater in the normal configuration row, preserving its managed lock.
    fn updates(&self, cx: &App) -> AnyElement {
        let managed = self
            .form
            .row(ensemblr_core::config::spec::SettingId::AutomaticUpdates, cx)
            .is_some_and(|row| row.locked);
        let state = if managed {
            RowState {
                badge: Some(Badge::Locked),
                off: Some(Off::Locked),
                ..RowState::default()
            }
        } else {
            RowState::default()
        };
        ensemblr_ui::updates::settings_with(
            self.app.read(cx).updates(),
            managed,
            cx,
            |label, line, control, below, _, cx| {
                setting_row_over(label, line, control, &state, below, cx)
            },
        )
    }
}

/// Storage: the root folder, in `mono.small`, and Change….
fn storage(config: &Entity<ConfigModel>, cx: &App) -> AnyElement {
    let model = config.read(cx);
    let Some(snapshot) = model.snapshot() else {
        return div().into_any_element();
    };
    // This computer's home and folder picker mean nothing for another's
    // root: its path shows whole, and Change… waits for that computer.
    let elsewhere = model.is_elsewhere();
    let home = (!elsewhere)
        .then(|| std::env::var_os("HOME").map(PathBuf::from))
        .flatten();
    let row = root::row(&snapshot.root, home.as_deref(), model.connected());
    let config = config.clone();
    let change = Button::new("root-change")
        .outline()
        .dense()
        .label(words::CHANGE)
        .disabled(row.off.is_some() || elsewhere)
        .when(elsewhere, |button| button.tip(env_words::PICK_ELSEWHERE))
        .on_click(move |_, window, cx| confirm_root::change(config.clone(), window, cx));
    let path = div()
        .text_small()
        .font_family(cx.theme().mono_font_family.clone())
        .text_color(cx.theme().muted_foreground)
        .child(row.shown);
    let control = h_flex()
        .gap_2()
        .children(row.badge.map(|badge| badge_pill(badge, cx)))
        .child(change)
        .into_any_element();
    let description = if row.badge.is_some() {
        words::root_from_environment()
    } else {
        words::ROOT_LINE.to_string()
    };
    let rows = vec![
        setting_row(
            words::ROOT,
            Some(description.into()),
            control,
            &RowState {
                off: row.off,
                ..RowState::default()
            },
            cx,
        ),
        div().px_4().pb_3().child(path).into_any_element(),
    ];
    let body = gpui_component::v_flex()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .children(rows);
    section(words::group(GroupId::Storage), None, body, cx).into_any_element()
}

/// Startup: open at login, as the system says: a switch where the app
/// decides it, and what it is behind a lock where a Nix configuration does
/// (ADR 0143).
fn startup(cx: &App) -> AnyElement {
    let login = crate::app::login::state(cx);
    let (control, description) = if login.decided_by == DecidedBy::Nix {
        let value = if login.on { words::ON } else { words::OFF };
        (locked_value(value, cx), words::LOGIN_MANAGED_BY_NIX)
    } else {
        let switch = Switch::new("open-at-login")
            .checked(login.on)
            .disabled(!login.switchable())
            .on_click(|_, window, cx| window.dispatch_action(OpenAtLogin.boxed_clone(), cx))
            .into_any_element();
        let description = match login.decided_by {
            DecidedBy::App | DecidedBy::Nothing => words::OPEN_AT_LOGIN_LINE,
            _ => words::LOGIN_DECIDED_ELSEWHERE,
        };
        (switch, description)
    };
    let row = setting_row(
        words::OPEN_AT_LOGIN,
        Some(description.into()),
        div()
            .probe("open-at-login")
            .child(control)
            .into_any_element(),
        &RowState::default(),
        cx,
    );
    section(
        words::group(GroupId::Startup),
        None,
        group(vec![row], cx),
        cx,
    )
    .into_any_element()
}
