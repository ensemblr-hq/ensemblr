//! Repository → Issues (ADR 0278): links of both trackers, none, no account,
//! what can go wrong, a pick only this clone has, long names, and the dialog
//! that adds a link.

use ensemblr_client::integrations::{
    IntegrationsFailure, IssueLinksInfo, LinkAccount, LinkChoice, LinkReach, LinkRow, LinkSource,
    LinkState, Listed, TrackerLinksInfo,
};
use ensemblr_client::settings::RepoFile;
use ensemblr_client::{AutomationList, Failure, WorkspacesEvent};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::integrations::{IssueLink, LinkKind};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::Chromes;
use super::automations::fixtures::{listed, ready};
use super::fixtures::crowded;
use super::repo_settings::{PROJECT, checkout, framed};
use super::surface::{Act, Surface};
use crate::model::settings::Pane;
use crate::model::workspaces::testing::project_id;
use crate::state::app::{AppState, Feed};
use crate::state::issue_links::Fixture;
use crate::state::repo_settings::Merge;

/// Returns the scenes, the dialog's opened by their section's button.
pub(super) fn surfaces() -> Vec<Surface> {
    let surface = |name, build, act| Surface {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
        act,
    };
    let add: Act = |driver| driver.click("issue-links-add-linear");
    let add_kaneo: Act = |driver| driver.click("issue-links-add-kaneo");
    let search: Act = |driver| {
        driver.click("issue-links-add-linear");
        driver.keys("q u a r t z");
    };
    vec![
        surface("repo-issues", linked, None),
        surface("repo-issues-empty", unlinked, None),
        surface("repo-issues-no-account", unconnected, None),
        surface("repo-issues-problems", problems, None),
        surface("repo-issues-long", long, None),
        surface("repo-issues-file", from_file, None),
        surface("repo-issues-unsettled", unsettled, None),
        surface("repo-issues-this-clone", this_clone, None),
        surface("repo-issues-loading", loading, None),
        surface("repo-issues-stopped", stopped, None),
        surface(
            "repo-issues-remove-last",
            this_clone,
            Some(|driver| {
                driver.click("issue-links-remove-linear-0");
                driver.expect_dialog();
            }),
        ),
        surface("repo-issues-dialog", linked, Some(add)),
        surface("repo-issues-dialog-kaneo", linked, Some(add_kaneo)),
        surface("repo-issues-dialog-long", long, Some(add)),
        surface("repo-issues-dialog-no-match", linked, Some(search)),
        surface("repo-issues-dialog-failed", failed, Some(add)),
    ]
}

/// Returns the pane with links of both trackers, in a Fleet.
fn linked(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let info = IssueLinksInfo {
        file: RepoFile::Parsed,
        reach: LinkReach::Shared,
        linear: over_linear(
            LinkSource::Picked,
            vec![found(&ANVIL, 0), found(&WALRUS, 2)],
        ),
        kaneo: over_kaneo(LinkSource::Picked, vec![found(&KANEO, 0)]),
    };
    pane(Some(info), chrome, window, cx)
}

/// Returns the pane while two pickups are stopped for their changed links.
fn stopped(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let changed = |text| ready(text, AutomationState::LinksChanged, Vec::new());
    let list = AutomationList {
        project: project_id(PROJECT),
        ..listed(vec![changed("explore"), changed("implement")])
    };
    let mut app = crowded();
    app.fold(Feed::Event(WorkspacesEvent::AutomationsChanged(list)));
    let info = IssueLinksInfo {
        file: RepoFile::Parsed,
        reach: LinkReach::OutsideFleet,
        linear: over_linear(LinkSource::Picked, vec![found(&ANVIL, 0)]),
        kaneo: over_kaneo(LinkSource::Nowhere, Vec::new()),
    };
    pane_over(app, Some(info), chrome, window, cx)
}

/// Returns the pane with accounts and no link.
fn unlinked(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let info = IssueLinksInfo {
        file: RepoFile::Parsed,
        reach: LinkReach::OutsideFleet,
        linear: over_linear(LinkSource::Nowhere, Vec::new()),
        kaneo: over_kaneo(LinkSource::Nowhere, Vec::new()),
    };
    pane(Some(info), chrome, window, cx)
}

/// Returns the pane with no account, for a repository with no remote: a Linear
/// link that stays, and no Kaneo one.
fn unconnected(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let nothing = |source, rows| tracker(source, rows, Vec::new(), Vec::new());
    let kept = LinkRow {
        organizations: Vec::new(),
        state: LinkState::Unknown,
        ..found(&ANVIL, 0)
    };
    let info = IssueLinksInfo {
        file: RepoFile::Parsed,
        reach: LinkReach::NoRemote,
        linear: nothing(LinkSource::Picked, vec![kept]),
        kaneo: nothing(LinkSource::Nowhere, Vec::new()),
    };
    pane(Some(info), chrome, window, cx)
}

/// Returns the pane with a settings file that doesn't parse, a Linear account
/// that couldn't be read and one to reconnect, and a Kaneo link nothing has.
fn problems(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut linear = over_linear(
        LinkSource::Picked,
        vec![found(&ANVIL, 0), found(&WALRUS, 2)],
    );
    linear.accounts = vec![
        account("Anvil Garden", Listed::Listed),
        account("Walrus Pantry", unreachable()),
        account("Fjord Robotics Research", Listed::Reconnect),
    ];
    let gone = LinkRow {
        organizations: Vec::new(),
        key: String::new(),
        state: LinkState::Missing,
        ..row(LinkKind::Container, "gone", "OLD", "Old website", "Acme")
    };
    let info = IssueLinksInfo {
        file: RepoFile::Unparseable {
            line: 12,
            column: 4,
        },
        reach: LinkReach::Shared,
        linear,
        kaneo: over_kaneo(LinkSource::Picked, vec![found(&KANEO, 0), gone]),
    };
    pane(Some(info), chrome, window, cx)
}

/// Returns the pane over links the settings file names, one tracker's picked
/// over them.
fn from_file(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let info = IssueLinksInfo {
        file: RepoFile::Parsed,
        reach: LinkReach::OutsideFleet,
        linear: over_linear(LinkSource::File, vec![found(&WALRUS, 2), found(&ANVIL, 3)]),
        kaneo: over_kaneo(LinkSource::Picked, vec![found(&KANEO, 0)]),
    };
    pane(Some(info), chrome, window, cx)
}

/// Returns the pane with a Linear pick that can't be read, and a Kaneo key two
/// projects have.
fn unsettled(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let twins = LinkRow {
        name: Some("WEB".to_owned()),
        key: String::new(),
        organizations: vec!["Acme".to_owned(), "Globex".to_owned()],
        state: LinkState::Ambiguous,
        ..found(&KANEO, 0)
    };
    let info = IssueLinksInfo {
        file: RepoFile::Parsed,
        reach: LinkReach::OutsideFleet,
        linear: over_linear(LinkSource::Unreadable, Vec::new()),
        kaneo: over_kaneo(LinkSource::File, vec![twins, found(&KANEO, 1)]),
    };
    pane(Some(info), chrome, window, cx)
}

/// Returns the pane with links from before the repository had a remote: Linear's
/// alone, and Kaneo's over the settings file's list too.
fn this_clone(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let only_here = |part| TrackerLinksInfo {
        this_clone: true,
        ..part
    };
    let info = IssueLinksInfo {
        file: RepoFile::Parsed,
        reach: LinkReach::ThisClone,
        linear: only_here(over_linear(LinkSource::Picked, vec![found(&ANVIL, 0)])),
        kaneo: only_here(over_kaneo(LinkSource::Picked, vec![found(&KANEO, 0)])),
    };
    pane(Some(info), chrome, window, cx)
}

/// Returns the pane with long names, many links and a repository in a Fleet.
fn long(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    const OF: &str = "Northstar Logistics International";
    let mut rows: Vec<LinkRow> = PROJECTS
        .iter()
        .enumerate()
        .map(|(at, name)| row(LinkKind::Project, &format!("p-{at}"), "", name, OF))
        .collect();
    let team = "Municipal water authority integration team";
    rows.push(row(LinkKind::Container, "t-long", "NLI", team, OF));
    let choices = rows.iter().map(choice).collect();
    rows.truncate(6);
    let limited =
        Failure::Integrations(IntegrationsFailure::LinearRateLimited { reset_at_ms: None });
    let accounts = vec![
        account(OF, Listed::Listed),
        account(
            "Old Harbour Printing Cooperative",
            Listed::Failed { failure: limited },
        ),
    ];
    let planning = "Northstar Logistics International Planning";
    let portal = row(
        LinkKind::Container,
        "k-long",
        "NLIP",
        "Customer portal and warehouse planning for the northern region",
        planning,
    );
    let info = IssueLinksInfo {
        file: RepoFile::Parsed,
        reach: LinkReach::Shared,
        linear: TrackerLinksInfo {
            more_projects: true,
            ..tracker(LinkSource::Picked, rows, choices, accounts)
        },
        kaneo: tracker(
            LinkSource::Picked,
            vec![portal.clone()],
            vec![choice(&portal)],
            vec![account(planning, Listed::Listed)],
        ),
    };
    pane(Some(info), chrome, window, cx)
}

/// Returns the pane before the daemon has answered.
fn loading(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    pane(None, chrome, window, cx)
}

/// Returns the pane when no Linear account could be read.
fn failed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let accounts = vec![
        account("Anvil Garden", Listed::Reconnect),
        account("Walrus Pantry", unreachable()),
    ];
    let info = IssueLinksInfo {
        file: RepoFile::Parsed,
        reach: LinkReach::OutsideFleet,
        linear: tracker(LinkSource::Nowhere, Vec::new(), Vec::new(), accounts),
        kaneo: over_kaneo(LinkSource::Nowhere, Vec::new()),
    };
    pane(Some(info), chrome, window, cx)
}

/// Returns the pane over `info`, or before there is any.
fn pane(
    info: Option<IssueLinksInfo>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    pane_over(crowded(), info, chrome, window, cx)
}

/// Returns the pane over `info`, or before there is any, in `app`.
fn pane_over(
    app: AppState,
    info: Option<IssueLinksInfo>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    cx.set_global(Fixture(info));
    framed(
        Pane::RepoIssues,
        app,
        checkout(),
        Merge::Idle,
        chrome,
        window,
        cx,
    )
}

/// Returns a tracker's part with `rows` in effect from `source`, over what
/// `accounts` offer in `choices`, those of the rows linked, in the daemon's order.
pub(crate) fn tracker(
    source: LinkSource,
    rows: Vec<LinkRow>,
    choices: Vec<LinkChoice>,
    accounts: Vec<LinkAccount>,
) -> TrackerLinksInfo {
    let mut choices: Vec<_> = choices
        .into_iter()
        .map(|choice| LinkChoice {
            linked: rows
                .iter()
                .any(|row| row.state == LinkState::Found && row.id == choice.link.id),
            ..choice
        })
        .collect();
    choices.sort_by_key(|choice| {
        (
            choice.link.kind == LinkKind::Container,
            choice.link.name.to_lowercase(),
        )
    });
    TrackerLinksInfo {
        source,
        this_clone: false,
        rows,
        choices,
        accounts,
        more_projects: false,
    }
}

/// Returns Linear's part with `rows` in effect from `source`, over two accounts.
fn over_linear(source: LinkSource, rows: Vec<LinkRow>) -> TrackerLinksInfo {
    let things = [offered(&ANVIL), offered(&WALRUS)].concat();
    let accounts = ["Anvil Garden", "Walrus Pantry"];
    let accounts = accounts.map(|name| account(name, Listed::Listed));
    tracker(source, rows, things, accounts.to_vec())
}

/// Returns Kaneo's part with `rows` in effect from `source`, over one account.
fn over_kaneo(source: LinkSource, rows: Vec<LinkRow>) -> TrackerLinksInfo {
    let accounts = vec![account("kaneo.acme.example", Listed::Listed)];
    tracker(source, rows, offered(&KANEO), accounts)
}

/// Returns the account `name` that went as `listed` says.
pub(crate) fn account(name: &str, listed: Listed) -> LinkAccount {
    LinkAccount {
        name: name.to_owned(),
        listed,
    }
}

/// Returns how an account goes that Linear doesn't answer for.
const fn unreachable() -> Listed {
    Listed::Failed {
        failure: Failure::Integrations(IntegrationsFailure::LinearUnreachable),
    }
}

/// Returns the row of the thing `id` of `kind`, with its `key`, `name` and
/// `organization`.
pub(crate) fn row(kind: LinkKind, id: &str, key: &str, name: &str, organization: &str) -> LinkRow {
    LinkRow {
        kind,
        id: id.to_owned(),
        name: Some(name.to_owned()),
        key: key.to_owned(),
        teams: Vec::new(),
        organizations: vec![organization.to_owned()],
        state: LinkState::Found,
    }
}

/// Returns what `row` names as something to link.
pub(crate) fn choice(row: &LinkRow) -> LinkChoice {
    LinkChoice {
        link: IssueLink {
            kind: row.kind,
            id: row.id.clone(),
            name: row.name.clone().unwrap_or_default(),
            teams: Vec::new(),
        },
        key: row.key.clone(),
        organization: row.organizations.concat(),
        linked: false,
    }
}

/// Returns the row of the thing at `at` among `things`.
fn found(things: &[Named], at: usize) -> LinkRow {
    let (kind, id, key, name, organization) = things[at];
    row(kind, id, key, name, organization)
}

/// Returns `things` as their accounts offer them.
fn offered(things: &[Named]) -> Vec<LinkChoice> {
    (0..things.len())
        .map(|at| choice(&found(things, at)))
        .collect()
}

/// A thing's kind, id, key, name and organization.
type Named = (
    LinkKind,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

/// What the Linear account Anvil Garden has.
const ANVIL: [Named; 4] = [
    (
        LinkKind::Project,
        "p-next",
        "",
        "Ensemblr Next",
        "Anvil Garden",
    ),
    (
        LinkKind::Project,
        "p-concierge",
        "",
        "Concierge",
        "Anvil Garden",
    ),
    (LinkKind::Project, "p-demo", "", "Demo Shop", "Anvil Garden"),
    (
        LinkKind::Container,
        "t-platform",
        "PLAT",
        "Platform",
        "Anvil Garden",
    ),
];

/// What the Linear account Walrus Pantry has.
const WALRUS: [Named; 4] = [
    (
        LinkKind::Project,
        "p-site",
        "",
        "Website refresh",
        "Walrus Pantry",
    ),
    (
        LinkKind::Project,
        "p-brand",
        "",
        "Brand guidelines",
        "Walrus Pantry",
    ),
    (
        LinkKind::Container,
        "t-design",
        "DES",
        "Design",
        "Walrus Pantry",
    ),
    (
        LinkKind::Container,
        "t-growth",
        "GRO",
        "Growth",
        "Walrus Pantry",
    ),
];

/// What the Kaneo account has.
const KANEO: [Named; 3] = [
    (LinkKind::Container, "k-web", "WEB", "Website", "Acme"),
    (LinkKind::Container, "k-ops", "OPS", "Operations", "Acme"),
    (LinkKind::Container, "k-app", "APP", "Mobile app", "Globex"),
];

/// Linear projects with long names among short ones.
const PROJECTS: [&str; 9] = [
    "Customer portal",
    "Warehouse planning and dispatch for the northern region, second phase",
    "Accessibility review",
    "Donaudampfschifffahrtsgesellschaftskapitänsmützenverwaltung",
    "Billing",
    "Driver app",
    "Migration of the reporting pipeline to the new data platform",
    "Observability",
    "Support inbox",
];
