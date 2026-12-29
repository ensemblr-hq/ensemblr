//! "Remove <name> from the Fleet?": the confirmation, which names the
//! Machines that one added, and what to replace if it is lost, since a lost
//! one keeps its copies of what the Fleet shares (ADR 0259).

use ensemblr_client::integrations::IntegrationsInfo;
use ensemblr_core::fleet::MachineKey;
use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::settings_parts::{card, note};
use ensemblr_ui::space;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    App, AppContext as _, Context, Div, Entity, FontWeight, IntoElement, ParentElement as _,
    Render, SharedString, Styled as _, Task, Window, div, px,
};
use gpui_component::button::ButtonVariant;
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};

use crate::model::automation_machines::card::{Card, card as automation_card};
use crate::state::app::AppState;
use crate::strings::automation_machines as automation_words;
use crate::strings::fleet as words;
use crate::strings::{copy, integrations::kaneo};

/// What one service shares with the Machine, and what to do there if the
/// Machine is lost.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LostRow {
    /// The service's icon, a path in the bundled assets.
    icon: &'static str,
    /// The service and its accounts' names, or the shared Secret rows counted.
    name: SharedString,
    /// The step that makes the lost copies useless.
    step: SharedString,
}

/// Returns the row of the service `name` with `icon` and `step`, naming its
/// `accounts`; `None` when it has none.
fn service_row(
    icon: &'static str,
    name: &'static str,
    accounts: &[String],
    step: &'static str,
) -> Option<LostRow> {
    (!accounts.is_empty()).then(|| LostRow {
        icon,
        name: format!("{name} · {}", accounts.join(", ")).into(),
        step: step.into(),
    })
}

/// Returns what to do if the Machine is lost: a row for each service `info`
/// lists an account of, then its shared Secret rows. Empty outside a Fleet
/// and when nothing is shared.
fn lost_rows(info: Option<&IntegrationsInfo>) -> Vec<LostRow> {
    let Some((info, fleet)) = info.and_then(|info| Some((info, info.fleet?))) else {
        return Vec::new();
    };
    let linear: Vec<String> = info
        .linear
        .iter()
        .map(|account| account.organization_name.clone())
        .collect();
    let kaneo: Vec<String> = info
        .kaneo
        .iter()
        .map(|account| kaneo::account_name(account, &info.kaneo))
        .collect();
    let infisical: Vec<String> = info
        .infisical
        .iter()
        .map(|account| account.label.clone())
        .collect();
    let count = fleet.shared_rows;
    let secrets = (count > 0).then(|| LostRow {
        icon: "icons/key.svg",
        name: words::remove_lost_rows(count).into(),
        step: words::remove_lost_rows_step(count).into(),
    });
    [
        service_row(
            "icons/linear.svg",
            copy::LINEAR,
            &linear,
            words::REMOVE_LOST_LINEAR.get(),
        ),
        service_row(
            "icons/kaneo.svg",
            kaneo::NAME.get(),
            &kaneo,
            words::REMOVE_LOST_KANEO.get(),
        ),
        service_row(
            "icons/infisical.svg",
            copy::INFISICAL,
            &infisical,
            words::REMOVE_LOST_INFISICAL.get(),
        ),
        secrets,
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Renders `row` in the theme of `cx`: its icon, its name, cut after two
/// lines, and its step under it.
fn lost_row(row: &LostRow, cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    h_flex()
        .items_start()
        .gap(px(space::INLINE))
        .child(
            div()
                .flex_none()
                .pt_1()
                .child(Icon::default().path(row.icon).small().text_color(muted)),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_body()
                        .line_clamp(2)
                        .text_ellipsis()
                        .child(row.name.clone()),
                )
                .child(note(row.step.clone(), cx)),
        )
}

/// Renders the block about losing the Machine `name` in the theme of `cx`:
/// its heading, why it matters, and `rows`.
fn lost_block(name: &str, rows: &[LostRow], cx: &App) -> Div {
    card(
        v_flex()
            .p(px(space::CARD))
            .gap(px(space::STACK))
            .child(
                v_flex()
                    .child(
                        div()
                            .text_body()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(words::remove_lost(name)),
                    )
                    .child(note(words::REMOVE_LOST_LINE, cx)),
            )
            .children(rows.iter().map(|row| lost_row(row, cx))),
        cx,
    )
}

/// What removing `key`, called `name`, does to the automations of the Fleet
/// `card` shows: what stops, for the default and for the repositories with
/// `key` as their own Machine, which `named` names; what it can still start;
/// and who hears of it later.
fn automations(
    card: &Card,
    key: MachineKey,
    name: &str,
    named: impl Fn(&str) -> String,
) -> Vec<SharedString> {
    let selected_env = card.selected.as_ref().map(|(env, _)| *env);
    let selected = card
        .members
        .iter()
        .any(|member| member.key == key && Some(member.env) == selected_env);
    let stopping = card.waiting.iter().any(|waited| waited.key == key);
    let own: Vec<String> = card
        .exceptions
        .iter()
        .filter(|exception| {
            exception
                .machine
                .as_ref()
                .is_some_and(|machine| machine.key == key)
        })
        .map(|exception| named(&exception.repository))
        .collect();
    let default = if selected {
        Some(automation_words::REMOVE_SELECTED.get().to_owned())
    } else {
        let selected = card
            .selected
            .as_ref()
            .map(|(_, selected)| selected.as_str());
        stopping.then(|| automation_words::give_up_body(selected))
    };
    let own = (!own.is_empty()).then(|| automation_words::remove_repositories(&own.join(", ")));
    let about: Vec<String> = default.into_iter().chain(own).collect();
    if about.is_empty() {
        return Vec::new();
    }
    let unreached = card.unreached(key);
    let later = (!unreached.is_empty()).then(|| automation_words::unheard(&unreached));
    about
        .into_iter()
        .chain([automation_words::still_on(name)])
        .chain(later)
        .map(SharedString::from)
        .collect()
}

/// Asks before removing `key`, `name` to the user, naming the Machines it
/// `added` and what to do if it is lost, from `app`'s integrations.
/// Opens the dialog in `window` through `cx`.
pub(crate) fn confirm(
    app: &Entity<AppState>,
    key: MachineKey,
    name: &str,
    added: &[String],
    window: &mut Window,
    cx: &mut App,
) {
    let lost = lost_rows(app.read(cx).issues().info.as_ref());
    let automations = automations(
        &automation_card(&app.read(cx).automation_machines(None)),
        key,
        name,
        |repository| app.read(cx).repository_name(repository),
    );
    let view = cx.new(|_| Remove {
        app: app.clone(),
        key,
        name: name.to_owned(),
        body: words::remove_body(name, !lost.is_empty(), added).into(),
        automations,
        lost,
    });
    dialog::open(Size::Small, &view, window, cx);
}

/// The question before a Machine leaves the Fleet.
struct Remove {
    app: Entity<AppState>,
    key: MachineKey,
    name: String,
    body: SharedString,
    /// What removing it does to the automations, when it runs them or is
    /// still waited for.
    automations: Vec<SharedString>,
    /// What to do if the Machine is lost.
    lost: Vec<LostRow>,
}

impl Render for Remove {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .gap(px(space::CARD))
            .child(div().text_body().child(self.body.clone()))
            .children(
                self.automations
                    .iter()
                    .enumerate()
                    .map(|(at, paragraph)| match at {
                        0 => div().text_body().child(paragraph.clone()),
                        _ => note(paragraph.clone(), cx),
                    }),
            )
            .children((!self.lost.is_empty()).then(|| lost_block(&self.name, &self.lost, cx)))
    }
}

impl Dialog for Remove {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::remove_title(&self.name).into())
    }

    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::REMOVE_OK.into())
    }

    fn variant(&self, _cx: &Context<'_, Self>) -> ButtonVariant {
        ButtonVariant::Danger
    }

    fn submit(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let key = self.key;
        self.app
            .update(cx, |app, cx| app.remove_from_fleet(key, cx));
        Task::ready(Ok(true))
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::integrations::{
        FleetSharing, InfisicalAccountInfo, IntegrationsInfo, KeyringState, LinearAccountInfo,
        TrackerAccountState,
    };
    use ensemblr_core::integrations::{
        InfisicalAccountId, IssueCapabilities, LinearAccountId, LinearOrganizationId,
    };

    use super::lost_rows;

    #[test]
    fn removing_the_selected_or_a_stopping_machine_says_what_the_automations_do() {
        use crate::model::automation_machines::card::card;
        use crate::model::automation_machines::testing::{all_say, fleet, key, named};
        use crate::strings::automation_machines as words;

        let stopping = [named(3, "build-box")];
        let shown = card(&all_say(fleet(), Some(&named(2, "Studio")), &stopping));

        let selected = super::automations(&shown, key(2), "Studio", str::to_owned);
        let waited = super::automations(&shown, key(3), "build-box", str::to_owned);
        let other = super::automations(&shown, key(1), "This Mac", str::to_owned);

        assert_eq!(
            selected,
            [
                words::REMOVE_SELECTED.get().to_owned(),
                words::still_on("Studio")
            ]
        );
        assert_eq!(
            waited,
            [
                words::give_up_body(Some("Studio")),
                words::still_on("build-box")
            ]
        );
        assert_eq!(other.len(), 0);

        let none = card(&all_say(fleet(), None, &stopping));
        assert_eq!(
            super::automations(&none, key(3), "build-box", str::to_owned),
            [words::give_up_body(None), words::still_on("build-box")],
            "a Machine still waited for is warned about with nothing selected"
        );
    }

    #[test]
    fn removing_a_repositorys_own_machine_says_its_automations_stop() {
        use crate::model::automation_machines::card::{Exception, card};
        use crate::model::automation_machines::testing::{fleet, key, named};
        use crate::strings::automation_machines as words;

        let mut shown = card(&fleet());
        shown.exceptions = vec![Exception {
            repository: "api".to_owned(),
            machine: Some(named(3, "build-box")),
        }];

        assert_eq!(
            super::automations(&shown, key(3), "build-box", str::to_owned),
            [
                words::remove_repositories("api"),
                words::still_on("build-box")
            ]
        );
    }

    #[test]
    fn the_removal_dialog_has_a_row_for_each_service_and_the_shared_rows() {
        let account = InfisicalAccountInfo {
            id: InfisicalAccountId::from_uuid(uuid::Uuid::from_u128(1)),
            label: "Build identity".to_owned(),
            site_url: "https://app.infisical.com".to_owned(),
            client_id: "client".to_owned(),
            checked_at: None,
            problem: None,
        };
        let linear = |name: &str| LinearAccountInfo {
            capabilities: IssueCapabilities::LINEAR,
            id: LinearAccountId::from_uuid(uuid::Uuid::from_u128(2)),
            organization: LinearOrganizationId::new("org"),
            organization_name: name.to_owned(),
            url_key: "acme".to_owned(),
            viewer_id: "user".to_owned(),
            viewer_name: "Alex".to_owned(),
            state: TrackerAccountState::Connected,
        };
        let mut info = IntegrationsInfo {
            keyring: KeyringState::Memory,
            linear_client_id: true,
            linear: vec![linear("Acme"), linear("Northstar")],
            kaneo: Vec::new(),
            infisical: vec![account],
            fleet: Some(FleetSharing {
                shared_rows: 3,
                synced: true,
            }),
        };
        let rows = lost_rows(Some(&info));
        let names: Vec<&str> = rows.iter().map(|row| row.name.as_ref()).collect();
        assert_eq!(
            names,
            [
                "Linear · Acme, Northstar",
                "Infisical · Build identity",
                "3 shared Secret rows",
            ]
        );
        info.fleet = None;
        assert_eq!(lost_rows(Some(&info)), Vec::new());
    }
}
