//! Linear accounts in Settings → Integrations.

use ensemblr_client::integrations::TrackerAccountState;
use ensemblr_core::integrations::LinearAccountId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{alert, group, row, section as settings_section};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, IntoElement, ParentElement as _, SharedString, Styled as _, Window,
    div, px,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex, v_flex};

use crate::model::issues::IssuesModel;
use crate::model::linear::LinearModel;
use crate::state::app::AppState;
use crate::strings::integrations::linear as words;

/// Renders every signed-in organization and the connect action.
///
/// `app` holds the accounts and `cx` reads the theme. Returns the section.
///
/// Why Connect and Reconnect are off is said on each row that has one. A
/// failure reads above the card as one; a notice stays a quiet row in it.
pub(crate) fn section(app: &Entity<AppState>, cx: &App) -> AnyElement {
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
                    blocked,
                    signing_in: linear.sign_in_starting || linear.sign_in.is_some(),
                },
                cx,
            )
        })
        .collect();
    let quiet = model
        .notice
        .as_ref()
        .filter(|_| model.linear_failure.is_none());
    if let Some(notice) = quiet {
        rows.push(
            div()
                .px(px(ensemblr_ui::space::CARD))
                .py_2()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(notice.clone())
                .into_any_element(),
        );
    }
    rows.push(connect_row(app, model, linear, blocked, cx));
    rows.push(super::script::script_row(app, cx));
    let shared = crate::ui::integrations::in_fleet(model.info.as_ref());
    settings_section(
        words::ACCOUNTS.get(),
        Some(words::ACCOUNTS_LINE.get()),
        v_flex()
            .gap_2()
            .children(shared.then(|| crate::ui::integrations::fleet_line(cx)))
            .children(
                model
                    .linear_failure
                    .clone()
                    .map(|failure| alert(IconName::CircleX, cx.theme().danger, failure, cx)),
            )
            .child(group(rows, cx)),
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
    /// Why signing in can't start now.
    blocked: Option<&'static str>,
    signing_in: bool,
}

/// Renders the organization described by `row_data`: Disconnect, and before
/// it Reconnect when the account asks for one, or Connect again while it
/// waits for the Fleet, which the row explains. Both start the normal
/// sign-in and disconnect nothing. Actions update `app` and rendering uses
/// `cx`. A blocked sign-in says why in the row. Returns the Settings row.
fn account_row(app: &Entity<AppState>, row_data: AccountRow<'_>, cx: &App) -> AnyElement {
    let AccountRow {
        id,
        state,
        organization,
        viewer,
        blocked,
        signing_in,
    } = row_data;
    let waiting = state == TrackerAccountState::WaitingForFleet;
    let reconnect = waiting || state == TrackerAccountState::ReconnectRequired;
    let blocked = blocked.filter(|_| reconnect);
    let renew = reconnect.then(|| {
        let action = app.clone();
        let name = organization.to_owned();
        Button::new(SharedString::from(format!("linear-reconnect-{id}")))
            .outline()
            .dense()
            .label(if waiting {
                words::CONNECT_AGAIN
            } else {
                words::RECONNECT
            })
            .disabled(signing_in || blocked.is_some())
            .on_click(move |_, _, cx| {
                action.update(cx, |app, cx| app.reconnect_linear(name.clone(), cx));
            })
    });
    let action = app.clone();
    let disconnect = crate::ui::destructive::quiet_ghost(
        Button::new(SharedString::from(format!("linear-account-{id}"))),
        cx,
    )
    .dense()
    .label(words::DISCONNECT)
    .on_click(move |_, window, cx| disconnect_confirm(action.clone(), id, window, cx));
    let state_label = match state {
        TrackerAccountState::WaitingForFleet => words::WAITING,
        TrackerAccountState::Connected => words::CONNECTED,
        TrackerAccountState::ReconnectRequired => words::RECONNECT_REQUIRED,
    };
    row(
        organization.to_owned(),
        Some(words::account_line(viewer, state_label.get(), blocked).into()),
        h_flex()
            .gap_2()
            .children(renew)
            .child(disconnect)
            .into_any_element(),
        waiting.then(|| {
            ensemblr_ui::settings_parts::note(words::WAITING_LINE, cx)
                .whitespace_normal()
                .text_color(cx.theme().warning)
                .probe("linear-waiting")
                .into_any_element()
        }),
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
    let listed = model
        .info
        .as_ref()
        .is_some_and(|info| !info.linear.is_empty());
    let reconnect = linear
        .reconnect_organization
        .as_deref()
        .filter(|_| sign_in.is_some())
        .map(words::waiting_for_organization);
    row(
        if listed {
            words::ANOTHER_ORGANIZATION
        } else {
            words::NOT_CONNECTED
        },
        reconnect
            .map(SharedString::from)
            .or_else(|| blocked.map(SharedString::from)),
        Button::new("linear-connect-settings")
            .outline()
            .disabled(starting || (blocked.is_some() && sign_in.is_none()))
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
    let body = crate::ui::integrations::fleet_words(
        app.read(cx).issues().info.as_ref(),
        words::DISCONNECT_BODY,
        words::DISCONNECT_BODY_FLEET,
    );
    ensemblr_ui::dialog::confirm(
        ensemblr_ui::dialog::Question {
            title: words::DISCONNECT_TITLE.into(),
            description: body.into(),
            ok: words::DISCONNECT.into(),
            variant: gpui_component::button::ButtonVariant::Danger,
        },
        move |cx| app.update(cx, |app, cx| app.disconnect_linear(account, cx)),
        window,
        cx,
    );
}
