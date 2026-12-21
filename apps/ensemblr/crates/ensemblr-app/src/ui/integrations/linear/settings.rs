//! Linear accounts in Settings → Integrations.

use ensemblr_client::integrations::TrackerAccountState;
use ensemblr_core::integrations::LinearAccountId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::settings_parts::{group, row, section as settings_section};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, IntoElement, ParentElement as _, SharedString, Styled as _, Window,
    div, px,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon};

use crate::model::issues::IssuesModel;
use crate::model::linear::LinearModel;
use crate::state::app::AppState;
use crate::strings::integrations::linear as words;

/// Renders every signed-in organization and the connect action.
///
/// `app` holds the accounts, `armed` is the account whose Disconnect waits
/// for a second click, and `cx` reads the theme. Returns the section.
///
/// Why Connect and Reconnect are off is said on each row that has one. The
/// empty line sits on the card's inset, as the rows under it. A failure
/// reads as one; a notice stays quiet.
pub(crate) fn section(
    app: &Entity<AppState>,
    armed: Option<LinearAccountId>,
    cx: &App,
) -> AnyElement {
    let shown = app.read(cx);
    let model = shown.issues();
    let linear = shown.linear();
    let blocked = if !model.has_client_id() {
        Some(words::NO_CLIENT_ID.get())
    } else if !model.has_secret_store() {
        Some(words::STORE_FIRST.get())
    } else {
        None
    };
    let mut rows: Vec<AnyElement> = model
        .info
        .as_ref()
        .into_iter()
        .flat_map(|info| info.linear.iter())
        .map(|account| {
            account_row(
                app,
                AccountRow {
                    id: account.id,
                    state: account.state,
                    organization: &account.organization_name,
                    viewer: &account.viewer_name,
                    armed,
                    blocked,
                    signing_in: linear.sign_in_starting || linear.sign_in.is_some(),
                },
                cx,
            )
        })
        .collect();
    if rows.is_empty() {
        rows.push(
            div()
                .px(px(ensemblr_ui::space::CARD))
                .py_2()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(words::NOT_CONNECTED)
                .into_any_element(),
        );
    }
    if let Some(message) = model.linear_failure.as_ref().or(model.notice.as_ref()) {
        let ink = if model.linear_failure.is_some() {
            cx.theme().danger
        } else {
            cx.theme().muted_foreground
        };
        rows.push(
            div()
                .px(px(ensemblr_ui::space::CARD))
                .py_2()
                .text_body()
                .text_color(ink)
                .child(message.clone())
                .into_any_element(),
        );
    }
    rows.push(connect_row(app, model, linear, blocked, cx));
    rows.push(super::script::script_row(app, cx));
    settings_section(
        words::ACCOUNTS.get(),
        Some(words::ACCOUNTS_LINE.get()),
        group(rows, cx),
        cx,
    )
    .into_any_element()
}

#[derive(Clone, Copy)]
struct AccountRow<'a> {
    id: LinearAccountId,
    state: TrackerAccountState,
    organization: &'a str,
    viewer: &'a str,
    armed: Option<LinearAccountId>,
    /// Why signing in can't start now.
    blocked: Option<&'static str>,
    signing_in: bool,
}

/// Renders the connected organization described by `row_data`; actions update
/// `app` and rendering uses `cx`. A blocked reconnect says why in the row.
fn account_row(app: &Entity<AppState>, row_data: AccountRow<'_>, cx: &App) -> AnyElement {
    let AccountRow {
        id,
        state,
        organization,
        viewer,
        armed,
        blocked,
        signing_in,
    } = row_data;
    let reconnect = state == TrackerAccountState::ReconnectRequired;
    let blocked = blocked.filter(|_| reconnect);
    let action = app.clone();
    let name = organization.to_owned();
    let label = if state == TrackerAccountState::ReconnectRequired {
        words::RECONNECT
    } else if armed == Some(id) {
        words::CONFIRM_DISCONNECT
    } else {
        words::DISCONNECT
    };
    let state_label = match state {
        TrackerAccountState::Connected => words::CONNECTED,
        TrackerAccountState::ReconnectRequired => words::RECONNECT_REQUIRED,
    };
    row(
        organization.to_owned(),
        Some(words::account_line(viewer, state_label.get(), blocked).into()),
        // Reconnect is what the row asks for, so it looks like a button;
        // Disconnect destroys the token: neutral at rest, the danger tint
        // under the pointer.
        Button::new(SharedString::from(format!("linear-account-{id}")))
            .when_else(
                reconnect,
                |button: Button| button.outline(),
                |button| crate::ui::destructive::quiet_ghost(button, cx),
            )
            .dense()
            .label(label)
            .disabled(reconnect && (signing_in || blocked.is_some()))
            .on_click(move |_, window, cx| {
                if reconnect {
                    action.update(cx, |app, cx| app.reconnect_linear(name.clone(), cx));
                } else {
                    disconnect_confirm(action.clone(), id, window, cx);
                }
            })
            .into_any_element(),
        None,
        cx,
    )
}

/// Renders the connect or cancel action for `model` and `linear` in `app`. The subtitle
/// names the reconnect target or the reason signing in is `blocked`.
/// `cx` provides the theme. Returns the Settings row.
fn connect_row(
    app: &Entity<AppState>,
    model: &IssuesModel,
    linear: &LinearModel,
    blocked: Option<&'static str>,
    cx: &App,
) -> AnyElement {
    let connect = app.clone();
    let sign_in = linear.sign_in;
    let starting = linear.sign_in_starting;
    let connected = model.info.as_ref().is_some_and(|info| {
        info.linear
            .iter()
            .any(|account| account.state == TrackerAccountState::Connected)
    });
    let reconnect = linear
        .reconnect_organization
        .as_deref()
        .filter(|_| sign_in.is_some())
        .map(words::waiting_for_organization);
    row(
        if connected {
            words::ANOTHER_ORGANIZATION
        } else {
            words::SIGN_IN
        },
        reconnect
            .map(SharedString::from)
            .or_else(|| blocked.map(SharedString::from)),
        Button::new("linear-connect-settings")
            .primary_action(!(starting || (blocked.is_some() && sign_in.is_none())), cx)
            .dense()
            .when(!starting && sign_in.is_none(), |button| {
                button.icon(Icon::default().path("icons/linear.svg"))
            })
            .label(if starting {
                words::STARTING
            } else if sign_in.is_some() {
                words::CANCEL_SIGN_IN
            } else {
                words::CONNECT
            })
            .on_click(move |_, window, cx| {
                connect.update(cx, |app, cx| {
                    if let Some(attempt) = sign_in {
                        app.cancel_linear_sign_in(attempt, cx);
                    } else {
                        app.connect_linear(Some(window.window_handle()), cx);
                    }
                });
            })
            .into_any_element(),
        None,
        cx,
    )
}

/// Confirms before deleting an account and its cached issues.
pub(crate) fn disconnect_confirm(
    app: Entity<AppState>,
    account: LinearAccountId,
    window: &mut Window,
    cx: &mut App,
) {
    ensemblr_ui::dialog::confirm(
        ensemblr_ui::dialog::Question {
            title: words::DISCONNECT_TITLE.into(),
            description: words::DISCONNECT_BODY.into(),
            ok: words::DISCONNECT.into(),
            variant: gpui_component::button::ButtonVariant::Danger,
        },
        move |cx| app.update(cx, |app, cx| app.disconnect_linear(account, cx)),
        window,
        cx,
    );
}
