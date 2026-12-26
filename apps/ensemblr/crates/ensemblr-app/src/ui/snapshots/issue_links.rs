//! Repository → Issues (ADR 0276): links of both trackers, none, no account,
//! what can go wrong, long names, and the dialog that adds a link.

use ensemblr_client::settings::{IssueLinksView, RepoFile, TrackerLinks};
use ensemblr_core::integrations::{
    IssueLink, KaneoAccountId, LinearAccountId, LinkKind, TrackerAccountRef, file_links,
};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::Chromes;
use super::fixtures::crowded;
use super::repo_settings::{checkout, framed};
use super::surface::{Act, Surface};
use crate::model::settings::Pane;
use crate::model::settings::issue_links::{AccountList, IssueChoice, Listed};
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
        surface("repo-issues-dialog", linked, Some(add)),
        surface("repo-issues-dialog-kaneo", linked, Some(add_kaneo)),
        surface("repo-issues-dialog-long", long, Some(add)),
        surface("repo-issues-dialog-loading", loading, Some(add)),
        surface("repo-issues-dialog-no-match", linked, Some(search)),
        surface("repo-issues-dialog-failed", failed, Some(add)),
    ]
}

/// Returns the pane with links of both trackers, in a Fleet.
fn linked(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let links = IssueLinksView {
        linear: picked(&[&anvil()[0], &walrus()[2]]),
        kaneo: picked(&[&acme()[0]]),
        origin: None,
    };
    pane(links, Some(accounts()), true, chrome, window, cx)
}

/// Returns the pane with accounts and no link.
fn unlinked(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    pane(
        IssueLinksView::default(),
        Some(accounts()),
        false,
        chrome,
        window,
        cx,
    )
}

/// Returns the pane with no account, for a repository with no remote: a Linear
/// link that stays, and no Kaneo one.
fn unconnected(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let links = IssueLinksView {
        linear: picked(&[&anvil()[0]]),
        kaneo: TrackerLinks::default(),
        origin: None,
    };
    set(Vec::new(), true, cx);
    let mut view = checkout();
    view.issue_links = links;
    framed(
        Pane::RepoIssues,
        crowded(),
        view,
        Merge::Idle,
        chrome,
        window,
        cx,
    )
}

/// Returns the pane with a settings file that doesn't parse, a Linear account
/// that couldn't be read and one to reconnect, and a Kaneo link nothing has.
fn problems(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut accounts = accounts();
    accounts[1].listed = Listed::Failed("Linear could not be reached.".to_owned());
    accounts.push(AccountList {
        account: linear(3),
        name: "Fjord Robotics Research".to_owned(),
        listed: Listed::Reconnect,
    });
    let gone = choice(LinkKind::Container, "gone", "OLD", "Old website", "Acme");
    let links = IssueLinksView {
        linear: picked(&[&anvil()[0], &walrus()[2]]),
        kaneo: picked(&[&acme()[0], &gone]),
        origin: None,
    };
    set(accounts, true, cx);
    let mut view = checkout();
    view.issue_links = links;
    view.file = RepoFile::Unparseable {
        line: 12,
        column: 4,
    };
    framed(
        Pane::RepoIssues,
        crowded(),
        view,
        Merge::Idle,
        chrome,
        window,
        cx,
    )
}

/// Returns the pane over links the settings file names, one tracker's picked
/// over them.
fn from_file(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let links = IssueLinksView {
        linear: TrackerLinks {
            picked: None,
            file: file_links(&["DES".to_owned(), "PLAT".to_owned()]),
            unreadable: false,
        },
        kaneo: TrackerLinks {
            file: file_links(&["OPS".to_owned()]),
            ..picked(&[&acme()[0]])
        },
        origin: None,
    };
    pane(links, Some(accounts()), false, chrome, window, cx)
}

/// Returns the pane with a Linear pick that can't be read, and a Kaneo key two
/// projects have.
fn unsettled(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut accounts = accounts();
    let twin = choice(LinkKind::Container, "k-web-2", "WEB", "Web shop", "Globex");
    accounts[2].listed = ready([acme(), vec![twin]].concat());
    let links = IssueLinksView {
        linear: TrackerLinks {
            unreadable: true,
            ..TrackerLinks::default()
        },
        kaneo: TrackerLinks {
            file: file_links(&["WEB".to_owned(), "OPS".to_owned()]),
            ..TrackerLinks::default()
        },
        origin: None,
    };
    pane(links, Some(accounts), false, chrome, window, cx)
}

/// Returns the pane with long names, many links and a repository in a Fleet.
fn long(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let accounts = crowd();
    let Listed::Ready { choices, .. } = &accounts[0].listed else {
        unreachable!("the crowd's first account has answered");
    };
    let held: Vec<&IssueChoice> = choices.iter().take(6).collect();
    let links = IssueLinksView {
        linear: TrackerLinks {
            file: file_links(&["ENG".to_owned()]),
            ..picked(&held)
        },
        kaneo: picked(&[&choice(
            LinkKind::Container,
            "k-long",
            "NLIP",
            "Customer portal and warehouse planning for the northern region",
            "Northstar Logistics International Planning",
        )]),
        origin: None,
    };
    pane(links, Some(accounts), true, chrome, window, cx)
}

/// Returns the pane while the accounts are still asked for.
fn loading(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    pane(IssueLinksView::default(), None, false, chrome, window, cx)
}

/// Returns the pane when no Linear account could be read.
fn failed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut accounts = accounts();
    accounts[0].listed = Listed::Reconnect;
    accounts[1].listed = Listed::Failed("Linear could not be reached.".to_owned());
    pane(
        IssueLinksView::default(),
        Some(accounts),
        false,
        chrome,
        window,
        cx,
    )
}

/// Returns the pane over `links` and `accounts` for a repository with a remote,
/// inside a Fleet or not as `fleet` says.
fn pane(
    links: IssueLinksView,
    accounts: Option<Vec<AccountList>>,
    fleet: bool,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    cx.set_global(Fixture { accounts, fleet });
    let mut view = checkout();
    view.issue_links = IssueLinksView {
        origin: Some("github.com/you/concierge".to_owned()),
        ..links
    };
    framed(
        Pane::RepoIssues,
        crowded(),
        view,
        Merge::Idle,
        chrome,
        window,
        cx,
    )
}

/// Makes `accounts` what the next pane shows, in a Fleet as `fleet` says.
fn set(accounts: Vec<AccountList>, fleet: bool, cx: &mut App) {
    cx.set_global(Fixture {
        accounts: Some(accounts),
        fleet,
    });
}

/// Returns a pick of `choices`, with nothing in the settings file.
fn picked(choices: &[&IssueChoice]) -> TrackerLinks {
    TrackerLinks {
        picked: Some(
            choices
                .iter()
                .map(|choice| IssueLink {
                    kind: choice.kind,
                    id: choice.id.clone(),
                    name: choice.name.clone(),
                })
                .collect(),
        ),
        file: Vec::new(),
        unreadable: false,
    }
}

/// Returns the thing `id` of `kind`, with its `key`, `name` and `organization`.
fn choice(kind: LinkKind, id: &str, key: &str, name: &str, organization: &str) -> IssueChoice {
    IssueChoice {
        kind,
        id: id.to_owned(),
        key: key.to_owned(),
        name: name.to_owned(),
        organization: organization.to_owned(),
    }
}

/// A Linear thing's kind, id, key and name.
type Named = (LinkKind, &'static str, &'static str, &'static str);

/// What the Linear account Anvil Garden has.
const ANVIL: [Named; 4] = [
    (LinkKind::Project, "p-next", "", "Ensemblr Next"),
    (LinkKind::Project, "p-concierge", "", "Concierge"),
    (LinkKind::Project, "p-cobvik", "", "Cobvik"),
    (LinkKind::Container, "t-platform", "PLAT", "Platform"),
];

/// What the Linear account Walrus Pantry has.
const WALRUS: [Named; 4] = [
    (LinkKind::Project, "p-site", "", "Website refresh"),
    (LinkKind::Project, "p-brand", "", "Brand guidelines"),
    (LinkKind::Container, "t-design", "DES", "Design"),
    (LinkKind::Container, "t-growth", "GRO", "Growth"),
];

/// Returns `things` as `organization` offers them.
fn offered(things: &[Named], organization: &str) -> Vec<IssueChoice> {
    things
        .iter()
        .map(|&(kind, id, key, name)| choice(kind, id, key, name, organization))
        .collect()
}

/// Returns what the Linear account Anvil Garden offers.
fn anvil() -> Vec<IssueChoice> {
    offered(&ANVIL, "Anvil Garden")
}

/// Returns what the Linear account Walrus Pantry offers.
fn walrus() -> Vec<IssueChoice> {
    offered(&WALRUS, "Walrus Pantry")
}

/// Returns what the Kaneo account offers.
fn acme() -> Vec<IssueChoice> {
    vec![
        choice(LinkKind::Container, "k-web", "WEB", "Website", "Acme"),
        choice(LinkKind::Container, "k-ops", "OPS", "Operations", "Acme"),
        choice(LinkKind::Container, "k-app", "APP", "Mobile app", "Globex"),
    ]
}

/// Returns an answer with `choices` and nothing cut short.
fn ready(choices: Vec<IssueChoice>) -> Listed {
    Listed::Ready {
        choices,
        more_projects: false,
        more_teams: false,
    }
}

/// Returns the local id of the Linear account numbered `n`.
fn linear(n: u128) -> TrackerAccountRef {
    LinearAccountId::from_uuid(uuid::Uuid::from_u128(n)).into()
}

/// Returns two Linear accounts and one Kaneo account, all answered.
fn accounts() -> Vec<AccountList> {
    vec![
        AccountList {
            account: linear(1),
            name: "Anvil Garden".to_owned(),
            listed: ready(anvil()),
        },
        AccountList {
            account: linear(2),
            name: "Walrus Pantry".to_owned(),
            listed: ready(walrus()),
        },
        AccountList {
            account: KaneoAccountId::from_uuid(uuid::Uuid::from_u128(4)).into(),
            name: "kaneo.acme.example".to_owned(),
            listed: ready(acme()),
        },
    ]
}

/// Returns accounts with long names, one of them with more projects than it
/// lists and one that couldn't be read.
fn crowd() -> Vec<AccountList> {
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
    let of = "Northstar Logistics International";
    let mut choices: Vec<IssueChoice> = PROJECTS
        .iter()
        .enumerate()
        .map(|(at, name)| choice(LinkKind::Project, &format!("p-{at}"), "", name, of))
        .collect();
    choices.push(choice(
        LinkKind::Container,
        "t-long",
        "NLI",
        "Municipal water authority integration team",
        of,
    ));
    vec![
        AccountList {
            account: linear(1),
            name: of.to_owned(),
            listed: Listed::Ready {
                choices,
                more_projects: true,
                more_teams: false,
            },
        },
        AccountList {
            account: linear(2),
            name: "Old Harbour Printing Cooperative".to_owned(),
            listed: Listed::Failed("Linear is limiting requests. Try again shortly.".to_owned()),
        },
        AccountList {
            account: KaneoAccountId::from_uuid(uuid::Uuid::from_u128(4)).into(),
            name: "Northstar Logistics International Planning".to_owned(),
            listed: ready(vec![choice(
                LinkKind::Container,
                "k-long",
                "NLIP",
                "Customer portal and warehouse planning for the northern region",
                "Northstar Logistics International Planning",
            )]),
        },
    ]
}
