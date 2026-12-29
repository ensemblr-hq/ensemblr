//! Phase 14A's deterministic scenes: Secret storage and Machine
//! Identities, then a repository's Infisical link and write-only rows.

use std::collections::BTreeMap;

use ensemblr_client::integrations::{
    AccountMatch, InfisicalAccountInfo, InfisicalEnvironment, InfisicalLinkStatus,
    InfisicalNarrowed, InfisicalProblem, InfisicalProject, IntegrationsInfo, KeyringProblem,
    KeyringState, LinkOrigin, SecretRow, SecretRowReach,
};
use ensemblr_core::integrations::InfisicalAccountId;
use ensemblr_core::settings::Infisical;
use ensemblr_ui::snapshots::{FROZEN_AT, SIZES};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::environments::settings::on_route;
use super::fixtures::crowded;
use super::{Chromes, Scene};
use crate::model::secrets::RowScope;
use crate::model::settings::{Pane, Route};
use crate::model::workspaces::testing::project_id;
use crate::state::secrets::Fixture;

const PROJECT: u128 = 2;

pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("integrations-secrets", integrations),
        scene("repo-secrets-detected", repository_detected),
        scene("repo-secrets-committed-ambiguous", repository_committed),
        scene("repo-secrets-no-identity", repository_no_identity),
    ]
}

/// Settings' Integrations pane with a detected link, drawn with `chrome` in
/// `window` through `cx`. Returns the view.
pub(super) fn integrations(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    framed(
        Pane::Integrations,
        None,
        LinkOrigin::Detected,
        chrome,
        window,
        cx,
    )
}

fn repository_detected(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    framed(
        Pane::RepoSecrets,
        Some(project_id(PROJECT)),
        LinkOrigin::Detected,
        chrome,
        window,
        cx,
    )
}

fn repository_committed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    framed(
        Pane::RepoSecrets,
        Some(project_id(PROJECT)),
        LinkOrigin::Committed,
        chrome,
        window,
        cx,
    )
}

/// A committed link no Machine Identity on this computer reads.
fn repository_no_identity(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut fixture = fixture(LinkOrigin::Committed);
    fixture.link.account = AccountMatch::None;
    fixture.narrowed.clear();
    cx.set_global(fixture);
    shown(
        Pane::RepoSecrets,
        Some(project_id(PROJECT)),
        chrome,
        window,
        cx,
    )
}

fn framed(
    pane: Pane,
    project: Option<ensemblr_core::ProjectId>,
    origin: LinkOrigin,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    cx.set_global(fixture(origin));
    shown(pane, project, chrome, window, cx)
}

/// Returns `pane` about `project` in a Main window, over the fixture already
/// set; `chrome`, `window` and `cx` build it.
fn shown(
    pane: Pane,
    project: Option<ensemblr_core::ProjectId>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    on_route(
        crowded(),
        Route {
            pane,
            project,
            env: None,
        },
        None,
        chrome,
        window,
        cx,
    )
    .0
}

/// Returns the accounts, Infisical link and rows the scenes show, the link
/// read from `origin`.
pub(super) fn fixture(origin: LinkOrigin) -> Fixture {
    let frozen_at = i64::try_from(FROZEN_AT).unwrap_or(i64::MAX);
    let first = account_id(1);
    let second = account_id(2);
    let info = IntegrationsInfo {
        kaneo: Vec::new(),
        keyring: KeyringState::Unavailable {
            problem: KeyringProblem::NoKeyring,
        },
        linear_client_id: true,
        linear: Vec::new(),
        infisical: vec![
            InfisicalAccountInfo {
                id: first,
                label: "Production".to_owned(),
                site_url: "https://app.infisical.com".to_owned(),
                client_id: "identity-prod".to_owned(),
                checked_at: Some(frozen_at - 8 * 60_000),
                problem: None,
            },
            InfisicalAccountInfo {
                id: second,
                label: "Platform EU".to_owned(),
                site_url: "https://app.infisical.com".to_owned(),
                client_id: "identity-platform".to_owned(),
                checked_at: Some(frozen_at - 18 * 60_000),
                problem: Some(InfisicalProblem::AuthFailed),
            },
        ],
        fleet: None,
    };
    let projects = vec![InfisicalProject {
        account: first,
        id: "project-web".to_owned(),
        name: "Web production".to_owned(),
        environments: environments(),
    }];
    let link = InfisicalLinkStatus {
        link: Some(Infisical {
            project_id: "project-web".to_owned(),
            environment: "prod".to_owned(),
            path: Some("/concierge".to_owned()),
            recursive: Some(true),
            site_url: Some("https://app.infisical.com".to_owned()),
            project_name: Some("Web production".to_owned()),
        }),
        origin: Some(origin),
        account: AccountMatch::Ambiguous {
            accounts: vec![first, second],
        },
        names: vec!["API_KEY".to_owned(), "DATABASE_URL".to_owned()],
    };
    let row = |name: &str, minutes: i64| SecretRow {
        name: name.to_owned(),
        length: 24,
        updated_at: chrono::DateTime::from_timestamp_millis(frozen_at - minutes * 60_000)
            .map_or_else(String::new, |time| time.to_rfc3339()),
        reach: SecretRowReach::Alone,
    };
    Fixture {
        info,
        projects,
        narrowed: vec![InfisicalNarrowed {
            account: second,
            label: "Platform EU".to_owned(),
            problem: InfisicalProblem::AuthFailed,
        }],
        link,
        rows: BTreeMap::from([
            (RowScope::App, vec![row("SENTRY_AUTH_TOKEN", 44)]),
            (
                RowScope::Repository,
                vec![row("GITHUB_TOKEN", 12), row("NPM_TOKEN", 21)],
            ),
            (RowScope::Workspace, vec![row("PREVIEW_TOKEN", 5)]),
        ]),
    }
}

fn environments() -> Vec<InfisicalEnvironment> {
    vec![
        InfisicalEnvironment {
            slug: "dev".to_owned(),
            name: "Development".to_owned(),
        },
        InfisicalEnvironment {
            slug: "prod".to_owned(),
            name: "Production".to_owned(),
        },
    ]
}

fn account_id(n: u128) -> InfisicalAccountId {
    InfisicalAccountId::from_uuid(uuid::Uuid::from_u128(
        0x0194_0000_0000_7000_8000_0000_0000_0000 + n,
    ))
}
