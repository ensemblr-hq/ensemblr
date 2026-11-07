//! General: the composer, the timeline, the language, notifications,
//! power, updates, the compute queue, the default Permission mode, the
//! root directory, open at login, and the version (phase 15 §1.2, Builder
//! C).

use ensemblr_ui::type_ramp::TypeRamp as _;
use std::path::PathBuf;

use ensemblr_desktop::login::DecidedBy;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{fact, group, locked_value, note, section};
use gpui::{
    Action as _, AnyElement, AnyView, App, Context, Entity, FontWeight, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex};

use super::confirm_root;
use super::pane::PaneContext;
use super::row::form::{Form, pane_view, stack};
use super::row::{RowState, badge_pill, setting_row};
use crate::command::OpenAtLogin;
use crate::model::settings::panes::GroupId;
use crate::model::settings::{Pane, root};
use crate::state::config::ConfigModel;
use crate::strings::settings_rows::{self as words, Install};

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = context;
    pane_view(window, cx, |config, window, cx| GeneralPane {
        form: Form::new(Pane::General, config, window, cx),
    })
}

/// General, while it shows.
struct GeneralPane {
    form: Form,
}

impl std::fmt::Debug for GeneralPane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GeneralPane").finish_non_exhaustive()
    }
}

impl Render for GeneralPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let skip = [GroupId::Storage, GroupId::Startup, GroupId::Version];
        let mut sections = self.form.groups(&skip, window, cx);
        sections.push(storage(self.form.config(), cx));
        sections.push(startup(cx));
        sections.push(version(cx));
        stack(sections)
    }
}

/// Storage: the root folder, in `mono.small`, and Change….
fn storage(config: &Entity<ConfigModel>, cx: &App) -> AnyElement {
    let model = config.read(cx);
    let Some(snapshot) = model.snapshot() else {
        return div().into_any_element();
    };
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let row = root::row(&snapshot.root, home.as_deref(), model.connected());
    let config = config.clone();
    let change = Button::new("root-change")
        .outline()
        .dense()
        .label(words::CHANGE)
        .disabled(row.off.is_some())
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
        words::ROOT_LINE.to_owned()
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

/// How this program was installed.
fn install() -> Install {
    let exe = std::env::current_exe().unwrap_or_default();
    if std::env::var_os("APPIMAGE").is_some() {
        Install::AppImage
    } else if exe.starts_with("/nix/store") {
        Install::Nix
    } else if exe.to_string_lossy().contains(".app/Contents/MacOS") {
        Install::MacApp
    } else {
        Install::Source
    }
}

/// Version: the version, the build, how it was installed and the licence,
/// with Copy.
fn version(cx: &App) -> AnyElement {
    let version = env!("CARGO_PKG_VERSION");
    let debug = cfg!(debug_assertions);
    let kind = install();
    let line = words::version_line(version, debug, kind);
    let copy = Button::new("version-copy")
        .ghost()
        .dense()
        .label(words::COPY)
        .on_click(move |_, window, cx| {
            crate::state::toast::copy(window.window_handle(), line.clone(), cx);
        });
    let facts = gpui_component::v_flex()
        .py_1()
        .child(fact(
            words::VERSION,
            h_flex()
                .gap_2()
                .child(div().font_weight(FontWeight::MEDIUM).child(version))
                .child(copy),
            cx,
        ))
        .child(fact(
            words::BUILD,
            SharedString::from(words::build(debug)),
            cx,
        ))
        .child(fact(
            words::INSTALLED,
            SharedString::from(words::installed(kind)),
            cx,
        ))
        .child(fact(words::LICENSE, SharedString::from("Apache-2.0"), cx))
        .child(div().px_4().pb_2().child(note(words::NOTICES, cx)));
    section(
        words::group(GroupId::Version),
        None,
        group(vec![facts.into_any_element()], cx),
        cx,
    )
    .into_any_element()
}
