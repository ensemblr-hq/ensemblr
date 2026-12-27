//! The automations Machine (ADR 0276): Where automations run
//! (`automation-machines-`), the Fleet's card (`runs-on-`), the dialog that
//! chooses a Machine (`choose-machine-`) and what removing a Machine says of
//! it. The hosts and lists come through the stores as the daemons push them.

mod fixtures;

use ensemblr_client::{AutomationList, AutomationView, PickupLinks, PickupRepository};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::integrations::{LinkKind, LinkTracker};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use fixtures::{Fleet, audit, long_fleet, pickup, sweep};

use super::Chromes;
use super::environments::settings::{env, on_pane};
use super::fleet_scenes::{key, scroll_to_fleet};
use super::surface::{Act, Surface};
use crate::model::Connection;
use crate::model::automation_machines::choice::{Plan, Repo, Survey, plan};
use crate::model::pickup::testing::{link, long_links, picked};
use crate::model::settings::Pane;
use crate::ui::fleet::{choose_machine, remove};

const SECTION: &str = "automation-machines-section";
const PANE: &str = "settings-pane";

const TO_SECTION: Act = |driver| driver.scroll_to_top(SECTION, PANE);

/// The scenes of the automations Machine, each with its sizes, chromes, builder and the act that reaches it.
pub(super) fn surfaces() -> Vec<Surface> {
    let surface = |name, build, act: Option<Act>| Surface {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
        act,
    };
    let section = |name, build| surface(name, build, Some(TO_SECTION));
    let card = |name, build| surface(name, build, Some(scroll_to_fleet as Act));
    let dialog = |name, build| surface(name, build, None);
    vec![
        section("automation-machines-alone", alone),
        section("automation-machines-selected", selected),
        section("automation-machines-none", none),
        section("automation-machines-waiting", waiting),
        section("automation-machines-stopping-unreachable", stopping_away),
        section("automation-machines-unreachable", unreachable),
        section("automation-machines-no-repository", no_repository),
        section("automation-machines-older", older),
        section("automation-machines-lacks", lacks),
        section("automation-machines-ssh-only", ssh_only),
        section("automation-machines-asking", asking),
        section("automation-machines-turned-away", turned_away),
        section("automation-machines-long", long),
        dialog("automation-machines-notice", notice),
        card("runs-on-selected", card_selected),
        card("runs-on-none", card_none),
        card("runs-on-waiting", card_waiting),
        card("runs-on-waiting-unreachable", card_away),
        card("runs-on-older", card_older),
        card("runs-on-turned-away", card_turned_away),
        surface(
            "runs-on-menu",
            card_selected,
            Some(|driver| {
                scroll_to_fleet(driver);
                driver.click("fleet-runs-on-picker");
            }),
        ),
        surface(
            "runs-on-limits",
            card_selected,
            Some(|driver| {
                scroll_to_fleet(driver);
                driver.click("fleet-runs-on-limits");
            }),
        ),
        surface(
            "runs-on-give-up",
            card_away,
            Some(|driver| {
                scroll_to_fleet(driver);
                driver.click("fleet-give-up");
            }),
        ),
        card("runs-on-long", card_long),
        dialog("choose-machine-move", choose_move),
        dialog("choose-machine-first", choose_first),
        dialog("choose-machine-reading", choose_reading),
        dialog("choose-machine-empty", choose_empty),
        dialog("choose-machine-failed", choose_failed),
        dialog("choose-machine-unread", choose_unread),
        dialog("choose-machine-changed", choose_changed),
        dialog("choose-machine-long", choose_long),
        surface(
            "choose-machine-long-links",
            choose_long_links,
            Some(|driver| {
                let project = crate::model::workspaces::testing::project_id(1);
                driver.click(&format!("choose-machine-links-{project}"));
            }),
        ),
        dialog("fleet-remove-selected", remove_selected),
        dialog("fleet-remove-stopping", remove_stopping),
    ]
}

/// Studio selected and on, this Machine and the build box beside it.
fn usual() -> Fleet {
    Fleet::new()
        .selected(2)
        .list(2, vec![sweep(AutomationState::On), audit()])
}

/// The automations Machine outside a Fleet, with one pickup. Takes the chrome, window and app and returns the scene's view.
fn alone(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    Fleet::new()
        .not_joined()
        .list(1, vec![pickup(AutomationState::On, Vec::new())])
        .scripts(chrome, window, cx)
}

/// The usual Fleet with a limit of six pickups. Takes the chrome, window and app and returns the scene's view.
fn selected(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual().limit(2, 6).scripts(chrome, window, cx)
}

/// A Fleet with no Machine selected, where this Machine lists its sweep and audit. Takes the chrome, window and app and returns the scene's view.
fn none(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    Fleet::new()
        .list(1, vec![sweep(AutomationState::On), audit()])
        .scripts(chrome, window, cx)
}

/// The usual Fleet with ci-mac stopping, so Studio, selected, waits on it. Takes the chrome, window and app and returns the scene's view.
fn waiting(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual().stopping(1).scripts(chrome, window, cx)
}

/// The usual Fleet with a stopping Machine 3 that is unreachable. Takes the chrome, window and app and returns the scene's view.
fn stopping_away(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual()
        .stopping(3)
        .contact(3, Connection::Unreachable)
        .scripts(chrome, window, cx)
}

/// The usual Fleet with a limit of six pickups and Studio unreachable. Takes the chrome, window and app and returns the scene's view.
fn unreachable(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual()
        .limit(2, 6)
        .contact(2, Connection::Unreachable)
        .scripts(chrome, window, cx)
}

/// The usual Fleet whose selected Studio build-box doesn't let in. Takes the chrome, window and app and returns the scene's view.
fn turned_away(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual().turned_away_by(3).scripts(chrome, window, cx)
}

/// The usual Fleet with Studio holding no clone and this Machine's sweep off. Takes the chrome, window and app and returns the scene's view.
fn no_repository(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual()
        .without_repository(2)
        .list(1, vec![sweep(AutomationState::Off), audit()])
        .scripts(chrome, window, cx)
}

/// The usual Fleet with Studio running an incompatible, older daemon. Takes the chrome, window and app and returns the scene's view.
fn older(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual()
        .contact(2, Connection::Incompatible)
        .scripts(chrome, window, cx)
}

/// Studio selected with a pickup whose Linear and GitHub sign-ins are missing. Takes the chrome, window and app and returns the scene's view.
fn lacks(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let notices = fixtures::signed_out();
    Fleet::new()
        .selected(2)
        .list(
            2,
            vec![
                sweep(AutomationState::On),
                pickup(AutomationState::On, notices),
            ],
        )
        .scripts(chrome, window, cx)
}

/// The usual Fleet with an extra Machine reached over SSH only. Takes the chrome, window and app and returns the scene's view.
fn ssh_only(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual().rented().scripts(chrome, window, cx)
}

/// The usual Fleet with Studio asking, which holds its automations unasked. Takes the chrome, window and app and returns the scene's view.
fn asking(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual().asking(2).scripts(chrome, window, cx)
}

/// Eight Machines with long names, from `long_fleet`. Takes the chrome, window and app and returns the scene's view.
fn long(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    long_fleet().scripts(chrome, window, cx)
}

/// The Environments pane with the stopped-Machine notice pushed once it opens. Takes the chrome, window and app and returns the scene's view.
fn notice(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = Fleet::new().build();
    let (view, _) = on_pane(app, Pane::Environments, chrome, window, cx);
    window.defer(cx, |window, cx| {
        use gpui_component::WindowExt as _;
        window.push_notification(crate::state::automation_machines::stopped_notice(), cx);
    });
    view
}

/// The Environments pane over `fleet`.
fn environments(fleet: &Fleet, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    on_pane(fleet.build(), Pane::Environments, chrome, window, cx).0
}

/// The Environments pane over the usual Fleet, with Studio selected. Takes the chrome, window and app and returns the scene's view.
fn card_selected(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    environments(&usual(), chrome, window, cx)
}

/// The Environments pane over a Fleet that needs a selection. Takes the chrome, window and app and returns the scene's view.
fn card_none(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    environments(&Fleet::new().needs_selection(), chrome, window, cx)
}

/// The Environments pane over the usual Fleet with ci-mac stopping and Studio waiting. Takes the chrome, window and app and returns the scene's view.
fn card_waiting(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    environments(&usual().stopping(1), chrome, window, cx)
}

/// The Environments pane with Machine 3 stopping and unreachable. Takes the chrome, window and app and returns the scene's view.
fn card_away(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let away = usual().stopping(3).contact(3, Connection::Unreachable);
    environments(&away, chrome, window, cx)
}

/// The Environments pane while Machine 3 doesn't let the selected one in. Takes the chrome, window and app and returns the scene's view.
fn card_turned_away(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    environments(&usual().turned_away_by(3), chrome, window, cx)
}

/// The Environments pane with Machine 3 running an incompatible daemon. Takes the chrome, window and app and returns the scene's view.
fn card_older(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    environments(
        &usual().contact(3, Connection::Incompatible),
        chrome,
        window,
        cx,
    )
}

/// The Environments pane over the long Fleet, with Machines 3 and 4 stopping. Takes the chrome, window and app and returns the scene's view.
fn card_long(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    environments(&long_fleet().stopping(3).stopping(4), chrome, window, cx)
}

/// The repository `label` as Project `n`.
fn repo(n: u128, label: &str) -> Repo {
    Repo {
        project: crate::model::workspaces::testing::project_id(n),
        key: label.to_owned(),
        label: label.to_owned(),
    }
}

/// What the dialog plans over `repos`, each with its automations, when this
/// Machine runs `here` of the first one and also has `elsewhere`.
///
/// The first repository goes by `links`.
fn planned(
    repos: Vec<(&str, Vec<AutomationView>)>,
    links: &[PickupLinks],
    elsewhere: &[&str],
) -> Plan {
    let mut target = Survey {
        env: env(2),
        repos: Vec::new(),
        lists: Vec::new(),
    };
    for (n, (label, automations)) in (1..).zip(repos) {
        let project = repo(n, label);
        target.lists.push(AutomationList {
            project: project.project,
            links: links.iter().filter(|_| n == 1).cloned().collect(),
            repository: (n == 1).then(|| PickupRepository::Read {
                name: Some("github.com/acme/website".to_owned()),
            }),
            ..fixtures::list_of(automations)
        });
        target.repos.push(project);
    }
    let others: Vec<Repo> = (100..)
        .zip(elsewhere)
        .map(|(n, label)| repo(n, label))
        .collect();
    let here = Survey {
        env: env(1),
        lists: others
            .iter()
            .map(|project| AutomationList {
                project: project.project,
                ..fixtures::list_of(vec![audit()])
            })
            .collect(),
        repos: others,
    };
    plan(&target, &[here], Some(env(1)))
}

/// Two repositories on Studio and two it doesn't have.
fn usual_plan() -> Plan {
    planned(
        vec![
            (
                "acme/website",
                vec![pickup(AutomationState::On, Vec::new()), audit()],
            ),
            ("acme/docs", vec![sweep(AutomationState::Off)]),
        ],
        &[
            picked(
                LinkTracker::Linear,
                vec![
                    link(LinkKind::Container, "API Platform", &[]),
                    link(LinkKind::Project, "Website relaunch", &["WEB", "API"]),
                ],
            ),
            picked(LinkTracker::Kaneo, Vec::new()),
        ],
        &["acme/api", "acme/tools"],
    )
}

/// The dialog for Studio over `fleet`, showing `loaded`.
fn choose(
    fleet: &Fleet,
    loaded: choose_machine::Loaded,
    changed: Option<&'static str>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let (view, app) = on_pane(fleet.build(), Pane::Environments, chrome, window, cx);
    window.defer(cx, move |window, cx| {
        let dialog = choose_machine::open(&app, env(2), window, cx);
        let project = crate::model::workspaces::testing::project_id(1);
        let changed = changed.map(|name| (project, fixtures::named(name)));
        dialog.update(cx, |dialog, cx| dialog.shows(loaded, changed, cx));
    });
    view
}

/// The Machine chooser for a move, with the first Machine selected and the usual plan loaded. Takes the chrome, window and app and returns the scene's view.
fn choose_move(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let loaded = choose_machine::Loaded::Read(usual_plan());
    choose(&Fleet::new().selected(1), loaded, None, chrome, window, cx)
}

/// The Machine chooser for a first pick, with no Machine selected and the usual plan loaded. Takes the chrome, window and app and returns the scene's view.
fn choose_first(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let loaded = choose_machine::Loaded::Read(usual_plan());
    choose(&Fleet::new(), loaded, None, chrome, window, cx)
}

/// The Machine chooser while its plan is still being read, with the first Machine selected. Takes the chrome, window and app and returns the scene's view.
fn choose_reading(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let loaded = choose_machine::Loaded::Reading;
    choose(&Fleet::new().selected(1), loaded, None, chrome, window, cx)
}

/// The Machine chooser over a plan with no repositories of its own. Takes the chrome, window and app and returns the scene's view.
fn choose_empty(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let loaded = choose_machine::Loaded::Read(planned(Vec::new(), &[], &["acme/api"]));
    choose(&Fleet::new(), loaded, None, chrome, window, cx)
}

/// The Machine chooser after its plan failed to load, with the first Machine selected. Takes the chrome, window and app and returns the scene's view.
fn choose_failed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let loaded = choose_machine::Loaded::Failed;
    choose(&Fleet::new().selected(1), loaded, None, chrome, window, cx)
}

/// The dialog on a move whose selected Machine didn't answer, so nothing is
/// ticked from it.
fn choose_unread(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let plan = Plan {
        unread: true,
        ..usual_plan()
    };
    let loaded = choose_machine::Loaded::Read(plan);
    choose(&Fleet::new().selected(1), loaded, None, chrome, window, cx)
}

/// The Machine chooser over the usual plan, with the audit's tick changed under it. Takes the chrome, window and app and returns the scene's view.
fn choose_changed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let project = crate::model::workspaces::testing::project_id(1);
    let plan = usual_plan().ticked(project, fixtures::named("audit"), false);
    let loaded = choose_machine::Loaded::Read(plan);
    choose(
        &Fleet::new().selected(1),
        loaded,
        Some("audit"),
        chrome,
        window,
        cx,
    )
}

/// The Machine chooser over the long Fleet and a long repository list. Takes the chrome, window and app and returns the scene's view.
fn choose_long(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let repos: Vec<(&str, Vec<AutomationView>)> = fixtures::LONG_REPOSITORIES
        .iter()
        .map(|label| (*label, vec![fixtures::long_pickup(), audit()]))
        .collect();
    let loaded = choose_machine::Loaded::Read(planned(
        repos,
        &[],
        &["a-rather-long-organisation-name/and-an-even-longer-repository-name"],
    ));
    choose(&long_fleet().selected(1), loaded, None, chrome, window, cx)
}

/// The Machine chooser over one repository linked to eleven teams and projects with
/// long names.
fn choose_long_links(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let repos = vec![(
        "acme/website",
        vec![pickup(AutomationState::Off, Vec::new())],
    )];
    let links = [picked(LinkTracker::Linear, long_links())];
    let loaded = choose_machine::Loaded::Read(planned(repos, &links, &[]));
    choose(&Fleet::new(), loaded, None, chrome, window, cx)
}

/// The removal of member `n`, called `name`, over `fleet`.
fn removal(
    fleet: &Fleet,
    n: u8,
    name: &'static str,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let (view, app) = on_pane(fleet.build(), Pane::Environments, chrome, window, cx);
    window.defer(cx, move |window, cx| {
        remove::confirm(&app, key(n), name, &[], window, cx);
    });
    view
}

/// The removal confirmation for the selected Machine, Studio. Takes the chrome, window and app and returns the scene's view.
fn remove_selected(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    removal(&usual(), 2, "studio", chrome, window, cx)
}

/// The removal confirmation for stopping Machine 3, build-box. Takes the chrome, window and app and returns the scene's view.
fn remove_stopping(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    removal(&usual().stopping(3), 3, "build-box", chrome, window, cx)
}
