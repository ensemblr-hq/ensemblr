//! Linear accounts in Settings → Integrations.

use ensemblr_client::integrations::LinearAccountState;
use ensemblr_core::integrations::{LinearAccountId, SignInId};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::{group, row, section as settings_section};
use gpui::{
    AnyElement, App, Entity, FontWeight, IntoElement, ParentElement as _, SharedString,
    Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, WindowExt as _, h_flex};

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
    let can_connect = model.has_client_id() && model.has_secret_store();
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
                    can_connect,
                },
                cx,
            )
        })
        .collect();
    if rows.is_empty() {
        rows.push(
            div()
                .px_3()
                .py_2p5()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(words::NOT_CONNECTED)
                .into_any_element(),
        );
    }
    if let Some(message) = model.failure.as_ref().or(model.notice.as_ref()) {
        rows.push(
            div()
                .px_3()
                .py_2p5()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(message.clone())
                .into_any_element(),
        );
    }
    let reason = if !model.has_client_id() {
        Some("Set app.linear.clientId in config.json when this build has no shared Linear app.")
    } else if !model.has_secret_store() {
        Some("Choose a secret store above before connecting Linear.")
    } else {
        None
    };
    rows.push(connect_row(
        app,
        model.sign_in,
        model.sign_in_starting,
        reason,
        cx,
    ));
    settings_section(
        words::ACCOUNTS,
        Some(words::ACCOUNTS_LINE),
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
    can_connect: bool,
}

fn account_row(app: &Entity<AppState>, row_data: AccountRow<'_>, cx: &App) -> AnyElement {
    let AccountRow {
        id,
        state,
        organization,
        viewer,
        armed,
        can_connect,
    } = row_data;
    let action = app.clone();
    let label = if state == LinearAccountState::ReconnectRequired {
        words::RECONNECT
    } else if armed == Some(id) {
        words::CONFIRM_DISCONNECT
    } else {
        words::DISCONNECT
    };
    let state_label = match state {
        LinearAccountState::Connected => "Connected",
        LinearAccountState::ReconnectRequired => "Reconnect required",
    };
    row(
        organization.to_owned(),
        Some(format!("Signed in as {viewer} · {state_label}").into()),
        Button::new(SharedString::from(format!("linear-account-{id}")))
            .ghost()
            .dense()
            .label(label)
            .disabled(state == LinearAccountState::ReconnectRequired && !can_connect)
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
    row(
        if starting || sign_in.is_some() {
            "Linear sign-in"
        } else {
            words::CONNECT
        },
        blocked.map(SharedString::from),
        Button::new("linear-connect-settings")
            .primary()
            .dense()
            .label(if starting {
                "Starting…"
            } else if sign_in.is_some() {
                "Cancel sign-in"
            } else {
                words::CONNECT
            })
            .disabled(starting || (blocked.is_some() && sign_in.is_none()))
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
    window.open_dialog(cx, move |dialog, _, cx| {
        let app = app.clone();
        dialog
            .width(px(440.))
            .title(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Disconnect this Linear organization?"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("Its token and cached issues are removed from this machine."),
            )
            .footer(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("linear-disconnect-cancel")
                            .outline()
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("linear-disconnect-confirm")
                            .danger()
                            .label(words::DISCONNECT)
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                app.update(cx, |app, cx| app.disconnect_linear(account, cx));
                            }),
                    ),
            )
    });
}
