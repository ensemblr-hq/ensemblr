//! "Remove <name> from the Fleet?": the confirmation, which names the
//! Machines that one added, and what to replace if it is lost, since a lost
//! one keeps its copies of what the Fleet shares (ADR 0259).

use ensemblr_client::integrations::IntegrationsInfo;
use ensemblr_core::fleet::MachineKey;
use ensemblr_ui::dialog::{self, Kind, Size};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{App, Entity, ParentElement as _, Styled as _, Window, div};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{WindowExt as _, v_flex};

use crate::state::app::AppState;
use crate::strings::fleet as words;

/// Returns what to replace if the Machine `name` is lost, a line each: every
/// account `info` lists and its shared Secret rows. Empty when there is
/// nothing shared.
fn lost_lines(name: &str, info: Option<&IntegrationsInfo>) -> Vec<String> {
    let Some((info, fleet)) = info.and_then(|info| Some((info, info.fleet?))) else {
        return Vec::new();
    };
    let linear = info
        .linear
        .iter()
        .map(|account| words::remove_lost_linear(&account.organization_name));
    let kaneo = info.kaneo.iter().map(|account| {
        words::remove_lost_kaneo(&crate::strings::integrations::kaneo::account_name(
            account,
            &info.kaneo,
        ))
    });
    let infisical = info
        .infisical
        .iter()
        .map(|account| words::remove_lost_infisical(&account.label));
    let rows = (fleet.shared_rows > 0).then(|| words::remove_lost_rows(fleet.shared_rows));
    let lines: Vec<String> = linear.chain(kaneo).chain(infisical).chain(rows).collect();
    if lines.is_empty() {
        return lines;
    }
    std::iter::once(words::remove_lost(name))
        .chain(lines)
        .collect()
}

/// Asks before removing `key`, `name` to the user, naming the Machines it
/// `added` and what to replace if it is lost, from `app`'s integrations.
/// Opens the dialog in `window` through `cx`.
pub(crate) fn confirm(
    app: &Entity<AppState>,
    key: MachineKey,
    name: &str,
    added: &[String],
    window: &mut Window,
    cx: &mut App,
) {
    let lost = lost_lines(name, app.read(cx).issues().info.as_ref());
    let (app, title, body) = (
        app.clone(),
        words::remove_title(name),
        words::remove_body(name, added),
    );
    dialog::open(
        Kind::Confirm,
        Size::Small,
        window,
        cx,
        move |dialog, _, _| {
            let app = app.clone();
            let remove = Button::new("fleet-remove-ok")
                .dense()
                .danger()
                .label(words::REMOVE_OK)
                .on_click(move |_, window, cx| {
                    app.update(cx, |app, cx| app.remove_from_fleet(key, cx));
                    window.close_dialog(cx);
                });
            (
                title.clone().into(),
                dialog
                    .child(
                        v_flex()
                            .gap_2()
                            .text_body()
                            .child(div().child(body.clone()))
                            .children(lost.iter().map(|line| div().child(line.clone()))),
                    )
                    .footer(dialog::footer(words::CANCEL, remove, false)),
            )
        },
    );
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

    use super::lost_lines;

    #[test]
    fn the_removal_dialog_lists_the_accounts_and_the_shared_rows() {
        let account = InfisicalAccountInfo {
            id: InfisicalAccountId::from_uuid(uuid::Uuid::from_u128(1)),
            label: "Build identity".to_owned(),
            site_url: "https://app.infisical.com".to_owned(),
            client_id: "client".to_owned(),
            checked_at: None,
            problem: None,
        };
        let linear = LinearAccountInfo {
            capabilities: IssueCapabilities {
                label_filter: true,
                assignee_filter: true,
                search: true,
                create: true,
                update_state: true,
                container_filter: true,
                update_assignee: true,
                update_priority: true,
                comments: true,
                assets: true,
            },
            id: LinearAccountId::from_uuid(uuid::Uuid::from_u128(2)),
            organization: LinearOrganizationId::new("org"),
            organization_name: "Acme".to_owned(),
            url_key: "acme".to_owned(),
            viewer_id: "user".to_owned(),
            viewer_name: "Alex".to_owned(),
            state: TrackerAccountState::Connected,
        };
        let mut info = IntegrationsInfo {
            keyring: KeyringState::Memory,
            linear_client_id: true,
            linear: vec![linear],
            kaneo: Vec::new(),
            infisical: vec![account],
            fleet: Some(FleetSharing {
                shared_rows: 3,
                synced: true,
            }),
        };
        let lines = lost_lines("studio", Some(&info)).join("\n");
        for named in ["studio", "Acme", "Build identity", "3"] {
            assert!(lines.contains(named), "{named} is missing from {lines}");
        }
        info.fleet = None;
        assert_eq!(lost_lines("studio", Some(&info)), Vec::<String>::new());
    }
}
