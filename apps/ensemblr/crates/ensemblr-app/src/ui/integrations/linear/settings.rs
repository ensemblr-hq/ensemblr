//! Linear accounts in Settings → Integrations.

use ensemblr_client::integrations::LinearAccountState;
use ensemblr_core::integrations::{LinearAccountId, SignInId};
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
use gpui_component::{ActiveTheme as _, Disableable as _};

use crate::command::integrations::IntegrationsCommand;
use crate::state::app::AppState;
use crate::strings::integrations::linear as words;

/// Renders every signed-in organization and the connect action.
pub(crate) fn section(
    app: &Entity<AppState>,
    armed: Option<LinearAccountId>,
    cx: &App,
) -> AnyElement {
    let shown = app.read(cx);
    let model = shown.linear();
    // Why Connect and Reconnect are off, said on each row that has one.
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
                },
                cx,
            )
        })
        .collect();
    if rows.is_empty() {
        rows.push(
            // On the card's inset, as the rows under it.
            div()
                .px(px(ensemblr_ui::space::CARD))
                .py_2()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(words::NOT_CONNECTED)
                .into_any_element(),
        );
    }
    if let Some(message) = model.failure.as_ref().or(model.notice.as_ref()) {
        // A failure reads as one; a notice stays quiet.
        let ink = if model.failure.is_some() {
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
    rows.push(connect_row(
        app,
        model.sign_in,
        model.sign_in_starting,
        blocked,
        cx,
    ));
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
    state: LinearAccountState,
    organization: &'a str,
    viewer: &'a str,
    armed: Option<LinearAccountId>,
    /// Why signing in can't start now.
    blocked: Option<&'static str>,
}

fn account_row(app: &Entity<AppState>, row_data: AccountRow<'_>, cx: &App) -> AnyElement {
    let AccountRow {
        id,
        state,
        organization,
        viewer,
        armed,
        blocked,
    } = row_data;
    let reconnect = state == LinearAccountState::ReconnectRequired;
    // A Reconnect that can't run says why on its own row.
    let blocked = blocked.filter(|_| reconnect);
    let action = app.clone();
    let label = if state == LinearAccountState::ReconnectRequired {
        words::RECONNECT
    } else if armed == Some(id) {
        words::CONFIRM_DISCONNECT
    } else {
        words::DISCONNECT
    };
    let state_label = match state {
        LinearAccountState::Connected => words::CONNECTED,
        LinearAccountState::ReconnectRequired => words::RECONNECT_REQUIRED,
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
            .disabled(blocked.is_some())
            .on_click(move |_, window, cx| {
                if state == LinearAccountState::ReconnectRequired {
                    window.dispatch_action(
                        crate::command::integrations::action(IntegrationsCommand::ConnectLinear),
                        cx,
                    );
                } else {
                    disconnect_confirm(action.clone(), id, window, cx);
                }
            })
            .into_any_element(),
        None,
        cx,
    )
}

fn connect_row(
    app: &Entity<AppState>,
    sign_in: Option<SignInId>,
    starting: bool,
    blocked: Option<&'static str>,
    cx: &App,
) -> AnyElement {
    let connect = app.clone();
    // The row names what it is; the button says what it does.
    row(
        words::SIGN_IN,
        blocked.map(SharedString::from),
        Button::new("linear-connect-settings")
            .primary_action(!(starting || (blocked.is_some() && sign_in.is_none())), cx)
            .dense()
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
