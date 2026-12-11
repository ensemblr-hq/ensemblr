//! The forges section of Git: GitHub and GitLab as equals, one card each with
//! where it stands, what its CLI found (version, executable, git protocol),
//! each host signed in to with its user and where the token comes from, and
//! the Install and Sign-in the Setup rows offer. Either forge alone is
//! enough, so a forge nothing uses reads quiet, never red. The checks are
//! this computer's; behaviour stays in the daemon.

use ensemblr_core::forge::Forge;
use ensemblr_core::setup::{CheckState, HostAccount, SetupReport, TokenSource};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::pill::{Tone, pill};
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::settings_parts::{fact, group, section};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, FontWeight, IntoElement as _, ParentElement as _, SharedString, Styled as _,
    div, px,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::diagnostics::setup_report;
use crate::model::forges::{self, Facts};
use crate::model::onboarding::{forge_passes, forge_unused};
use crate::state::prefs::Prefs;
use crate::strings::forge::name;
use crate::strings::settings_rows::forges as words;
use crate::strings::setup as setup_words;
use crate::ui::forge_mark::forge_icon;
use crate::ui::setup::{DIMMED, check_recovery};

/// The size of a forge's mark in its card's head, in px.
const MARK: f32 = 20.;

/// The forges section: both cards, or a line while no report has come.
///
/// # Arguments
///
/// * `own`: whether the checks are for this computer's Environment, where an
///   Install and a Sign-in run by their buttons.
/// * `cx`: the app, for the report and the theme.
pub(super) fn forges(own: bool, cx: &App) -> AnyElement {
    let rows = match setup_report(cx) {
        Some(report) => forges::BOTH
            .into_iter()
            .filter_map(|forge| card(forge, &report, own, cx))
            .collect(),
        None => vec![
            div()
                .px_4()
                .py_2()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(words::CHECKING)
                .into_any_element(),
        ],
    };
    section(
        words::FORGES.get(),
        Some(words::LINE.get()),
        group(rows, cx),
        cx,
    )
    .into_any_element()
}

/// One forge's card: head, what it found and, when it isn't ready, what to
/// do about it. `None` before the daemon reported its checks.
fn card(forge: Forge, report: &SetupReport, own: bool, cx: &App) -> Option<AnyElement> {
    let lead = forges::lead(report, forge)?;
    let quiet = forge_unused(forge, report);
    let ready = forge_passes(report, forge);
    let state = setup_words::stand_in_state(&lead.state);
    let facts = forges::facts(report, forge);
    let recovery = (!ready).then(|| {
        div()
            .px_4()
            .py_2()
            .child(check_recovery(lead, state, own, cx))
            .into_any_element()
    });
    let rows = facts_rows(forge, &facts, cx);
    Some(
        v_flex()
            .w_full()
            .child(head(forge, report, quiet, cx))
            .children(rows)
            .children(recovery)
            .into_any_element(),
    )
}

/// A card's head: the forge's mark and name, its state and Check again.
fn head(forge: Forge, report: &SetupReport, quiet: bool, cx: &App) -> AnyElement {
    let lead = forges::lead(report, forge);
    let state = lead.map_or(&CheckState::Pending, |check| &check.state);
    let tone = match state {
        CheckState::Passed => Tone::Finished,
        CheckState::Failed(_) if !quiet => Tone::Failed,
        _ => Tone::Neutral,
    };
    let running = forges::ids(forge).iter().any(|id| {
        crate::model::onboarding::check(report, *id)
            .is_some_and(|check| check.state == CheckState::Running)
    });
    h_flex()
        .w_full()
        .gap_2()
        .items_center()
        .px(px(ensemblr_ui::space::CARD))
        .py_2()
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap_2()
                .items_center()
                .when(quiet, |name| name.opacity(DIMMED))
                .child(forge_icon(Some(forge)).size(px(MARK)))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .child(name(forge)),
                ),
        )
        .child(pill(tone, setup_words::stand_in_state(state), cx))
        .child(check_again(forge, running))
        .into_any_element()
}

/// The forge's Check again: both of its checks run again; it spins while
/// either runs.
fn check_again(forge: Forge, running: bool) -> AnyElement {
    let ids = forges::ids(forge).to_vec();
    div()
        .flex_none()
        .child(
            Refresh::new(
                SharedString::from(format!("retry-forge-{forge:?}")),
                running,
            )
            .map(|button| button.ghost().dense().tip(setup_words::RETRY))
            .on_click(move |_, _, cx| {
                if let Some(setup) = Prefs::get(cx).map(|prefs| prefs.setup.clone()) {
                    setup.update(cx, |setup, cx| setup.recheck(Some(ids.clone()), cx));
                }
            }),
        )
        .into_any_element()
}

/// What the CLI found, one fact row each: version, executable, git protocol,
/// then every host signed in to. Empty when it found nothing yet.
fn facts_rows(forge: Forge, facts: &Facts, cx: &App) -> Option<AnyElement> {
    let mono = |text: String| {
        div()
            .text_small()
            .font_family(cx.theme().mono_font_family.clone())
            .child(text)
    };
    let mut rows = Vec::new();
    if let Some(version) = &facts.version {
        rows.push(fact(
            words::VERSION,
            SharedString::from(version.clone()),
            cx,
        ));
    }
    if let Some(program) = &facts.program {
        rows.push(fact(
            words::PROGRAM,
            mono(program.display().to_string()),
            cx,
        ));
    }
    if let Some(protocol) = &facts.protocol {
        rows.push(fact(
            words::PROTOCOL,
            SharedString::from(protocol.to_uppercase()),
            cx,
        ));
    }
    rows.extend(
        facts
            .accounts
            .iter()
            .map(|account| fact(account.host.clone(), account_value(forge, account, cx), cx)),
    );
    (!rows.is_empty()).then(|| v_flex().py_1().children(rows).into_any_element())
}

/// A signed-in host's value: its user, and under it where the token comes
/// from, the CLI's own store or a variable of the login shell by name.
fn account_value(forge: Forge, account: &HostAccount, cx: &App) -> AnyElement {
    let user = account
        .user
        .clone()
        .unwrap_or_else(|| words::SIGNED_IN.get().to_owned());
    let token = match &account.source {
        TokenSource::Stored => words::token_stored(forges::cli(forge)),
        TokenSource::Environment { variable } => words::token_environment(variable),
    };
    v_flex()
        .gap_1()
        .child(div().text_body().child(user))
        .child(
            div()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(token),
        )
        .into_any_element()
}
