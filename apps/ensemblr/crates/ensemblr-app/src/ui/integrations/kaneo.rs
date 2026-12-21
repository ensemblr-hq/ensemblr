//! Kaneo accounts and the connect form in Settings and the Setup wizard.
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::Styled as _;
use gpui::prelude::FluentBuilder as _;
use gpui_component::ActiveTheme as _;
use gpui_component::button::ButtonVariants as _;
mod dialog;
#[cfg(test)]
mod tests;

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) use dialog::invalid_fixture;
pub(crate) use dialog::open;

use crate::state::app::AppState;
use crate::strings::integrations::kaneo as words;
use crate::strings::integrations::linear as linear_words;
use ensemblr_client::integrations::{KaneoAccountInfo, KaneoAccountState};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::{alert, group, row, section as settings_section};
use gpui::ParentElement as _;
use gpui::{AnyElement, App, Entity, IntoElement as _, SharedString};
use gpui_component::{IconName, button::Button, h_flex, v_flex};

/// Validates the web `address` and optional `api` address; returns whether both are safe.
fn valid_addresses(address: &str, api: &str) -> bool {
    valid_address(address) && (api.trim().is_empty() || valid_address(api))
}

/// Checks `address` for a secure origin without credentials, queries or fragments.
fn valid_address(address: &str) -> bool {
    let Ok(url) = url::Url::parse(address.trim()) else {
        return false;
    };
    let local = url.host_str().is_some_and(|host| {
        host == "localhost"
            || host
                .trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    });
    (url.scheme() == "https" || url.scheme() == "http" && local)
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
}

/// How long before its session ends an account offers Reconnect: 7 days.
const RENEW_WINDOW_MS: u64 = 7 * 24 * 60 * 60 * 1000;

/// Returns whether an account in `state`, its session ending at `expires_at`
/// (none for an API key), offers Reconnect at `now_ms`. An instance that is
/// unreachable or refused doesn't: signing in again mends neither.
fn offers_reconnect(state: &KaneoAccountState, expires_at: Option<i64>, now_ms: u64) -> bool {
    let soon = now_ms.saturating_add(RENEW_WINDOW_MS);
    *state == KaneoAccountState::ReconnectRequired
        || expires_at.is_some_and(|end| u64::try_from(end).map_or(true, |end| end <= soon))
}

/// Renders Kaneo accounts from `app` using `cx` and returns their Settings
/// section. A failure reads above the card; any other notice is a quiet row.
pub(crate) fn section(app: &Entity<AppState>, cx: &App) -> AnyElement {
    let issues = app.read(cx).issues();
    let mut rows = issues
        .info
        .as_ref()
        .into_iter()
        .flat_map(|info| &info.kaneo)
        .map(|account| account_row(app, account, cx))
        .collect::<Vec<_>>();
    let listed = !rows.is_empty();
    let (failure, quiet) = if issues.kaneo_notice_fails {
        (issues.kaneo_notice.clone(), None)
    } else {
        (None, issues.kaneo_notice.clone())
    };
    if let Some(notice) = quiet {
        rows.push(
            gpui::div()
                .probe("kaneo-notice")
                .px(gpui::px(ensemblr_ui::space::CARD))
                .py_2()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(notice)
                .into_any_element(),
        );
    }
    let action = app.clone();
    rows.push(row(
        if listed {
            linear_words::ANOTHER_ORGANIZATION
        } else {
            words::NOT_CONNECTED
        },
        None,
        Button::new("kaneo-connect")
            .probe("kaneo-connect")
            .icon(gpui_component::Icon::default().path("icons/kaneo.svg"))
            .outline()
            .dense()
            .label(words::CONNECT)
            .on_click(move |_, window, cx| open(&action, None, window, cx))
            .into_any_element(),
        None,
        cx,
    ));
    let shared = super::in_fleet(issues.info.as_ref());
    settings_section(
        words::NAME.get(),
        Some(words::DESCRIPTION.get()),
        v_flex()
            .gap_2()
            .children(shared.then(|| super::fleet_line(cx)))
            .children(
                failure.map(|failure| alert(IconName::CircleX, cx.theme().danger, failure, cx)),
            )
            .child(group(rows, cx)),
        cx,
    )
    .probe("kaneo-accounts")
    .into_any_element()
}

/// Renders `account` with its state and actions against `app`, using `cx` for
/// styling and the time. Returns the Settings row.
fn account_row(app: &Entity<AppState>, account: &KaneoAccountInfo, cx: &App) -> AnyElement {
    let now = ensemblr_ui::clock::now_ms(cx);
    let renew = offers_reconnect(&account.state, account.expires_at, now);
    gpui::div()
        .probe(SharedString::from(format!(
            "kaneo-account-row-{}",
            account.id
        )))
        .child(row(
            account.label().to_owned(),
            Some(words::account_line(account).into()),
            h_flex()
                .gap_2()
                .when(super::copy_sign_in::takes_shared(app, cx), |actions| {
                    actions.child(copy_button(app, account, cx))
                })
                .children(renew.then(|| reconnect_button(app, account)))
                .child(disconnect_button(app, account.id, cx))
                .into_any_element(),
            None,
            cx,
        ))
        .into_any_element()
}

/// Returns the copy button for `account` on `app`; the existing dialog chooses the Environment.
fn copy_button(app: &Entity<AppState>, account: &KaneoAccountInfo, cx: &App) -> Button {
    let action = app.clone();
    let id = account.id;
    let label = app.read(cx).issues().info.as_ref().map_or_else(
        || account.label().to_owned(),
        |info| words::account_name(account, &info.kaneo),
    );
    let expires_at = account.expires_at;
    Button::new(SharedString::from(format!("kaneo-copy-{id}")))
        .ghost()
        .dense()
        .label(crate::strings::copy::SIGN_IN_OK)
        .on_click(move |_, window, cx| {
            if let Some(view) = super::copy_sign_in::open(&action, window, cx) {
                view.update(cx, |view, cx| {
                    view.prefer_kaneo(id, label.clone(), expires_at, cx);
                });
            }
        })
}

/// Returns a reconnect button prefilled from `account` for `app`.
fn reconnect_button(app: &Entity<AppState>, account: &KaneoAccountInfo) -> Button {
    let app = app.clone();
    let account = account.clone();
    Button::new(SharedString::from(format!(
        "kaneo-reconnect-{}",
        account.id
    )))
    .outline()
    .dense()
    .label(words::RECONNECT)
    .on_click(move |_, window, cx| open(&app, Some(&account), window, cx))
}

/// Returns the destructive action for `id` on `app`, confirmed before the
/// request, in the theme of `cx`.
fn disconnect_button(
    app: &Entity<AppState>,
    id: ensemblr_core::integrations::KaneoAccountId,
    cx: &App,
) -> Button {
    let app = app.clone();
    let button = Button::new(SharedString::from(format!("kaneo-disconnect-{id}")));
    crate::ui::destructive::quiet_ghost(button, cx)
        .dense()
        .label(words::DISCONNECT)
        .on_click(move |_, window, cx| disconnect_confirm(&app, id, window, cx))
}

/// Confirms removal of `id` from `app` in `window` and `cx`, reporting any daemon refusal.
fn disconnect_confirm(
    app: &Entity<AppState>,
    id: ensemblr_core::integrations::KaneoAccountId,
    window: &mut gpui::Window,
    cx: &mut App,
) {
    let app = app.clone();
    let target = window.window_handle();
    let body = super::fleet_words(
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
        move |cx| {
            let done = app.clone();
            crate::state::ask::ask(
                &app,
                move |client| async move { client.kaneo_sign_out(id).await },
                cx,
                move |answer, cx| match answer {
                    Ok(info) => {
                        done.update(cx, |app, cx| app.kaneo_info(info, cx));
                    }
                    Err(error) => {
                        crate::state::toast::push(target, crate::state::toast::refusal(&error), cx);
                    }
                },
            );
        },
        window,
        cx,
    );
}

/// Returns the localized state of `account` for a Settings row.
pub(crate) fn state(account: &KaneoAccountInfo) -> &'static str {
    match account.state {
        KaneoAccountState::Connected => words::CONNECTED.get(),
        KaneoAccountState::ReconnectRequired => words::RECONNECT_REQUIRED.get(),
        KaneoAccountState::Unreachable => words::UNREACHABLE.get(),
        KaneoAccountState::SpecRefused { .. } => words::SPEC_REFUSED.get(),
    }
}
