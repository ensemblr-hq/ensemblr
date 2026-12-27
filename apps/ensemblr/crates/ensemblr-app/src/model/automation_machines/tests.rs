//! The runner, the Machine rows with one state each, the Fleet's card and the
//! choosing dialog's plan.

use ensemblr_client::PickupNotice;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::fleet::automations::Held;
use ensemblr_core::integrations::IssueSource;

use super::card::card;
use super::choice::{Plan, Repo, Survey, plan};
use super::rows::{Lack, Limit, Line, State, rows, sign_in_command};
use super::testing::{all_say, env, fleet, host, listed, machine, named, project};
use super::{Above, Connection, Machine, Off, above, runner};

/// The names and states of the rows of a pane of `pane`.
fn shown(pane: u8, machines: &[Machine]) -> Vec<(String, Option<State>)> {
    rows(env(pane), true, machines)
        .into_iter()
        .map(|row| (row.name, row.state))
        .collect()
}

#[test]
fn every_member_shows_the_same_rows() {
    let from = |own: u8| {
        let machines: Vec<Machine> = fleet()
            .into_iter()
            .map(|machine| Machine {
                own: machine.env == env(own),
                ..machine
            })
            .collect();
        let mut rows = shown(own, &machines);
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        (above(env(own), &machines), rows)
    };

    assert_eq!(from(1), from(2));
    assert_eq!(from(2), from(3));
}

#[test]
fn the_selected_machine_comes_first_then_this_one_then_the_rest_by_name() {
    let names: Vec<String> = shown(1, &fleet())
        .into_iter()
        .map(|(name, _)| name)
        .collect();

    assert_eq!(names, ["Studio", "This Mac", "build-box"]);
}

#[test]
fn the_selected_machine_has_a_row_without_the_repository() {
    let mut machines = fleet();
    machines[1].checkout = None;
    machines[1].list = None;

    assert_eq!(
        shown(1, &machines)[0],
        ("Studio".to_owned(), Some(State::NoRepository))
    );
    assert_eq!(runner(env(1), &machines).off, Some(Off::NoRepository));
}

#[test]
fn a_member_without_the_repository_that_is_not_selected_has_no_row() {
    let mut machines = fleet();
    machines[2].checkout = None;

    assert_eq!(shown(1, &machines).len(), 2);
}

#[test]
fn the_runner_of_a_fleet_pane_is_the_selected_machine() {
    let found = runner(env(1), &fleet());

    assert_eq!(found.env, env(2));
    assert_eq!(found.name, "Studio");
    assert_eq!(found.project, Some(project(2)));
    assert_eq!(found.off, None);
}

#[test]
fn an_ssh_environment_is_its_own_runner() {
    let mut machines = fleet();
    machines.push(Machine {
        key: None,
        host: Some(ensemblr_client::AutomationHost {
            fleet: false,
            held: None,
            turned_away: Vec::new(),
            ..host(4, None, Vec::new())
        }),
        ..machine(4, "rented")
    });

    let found = runner(env(4), &machines);
    let pane = rows(env(4), true, &machines);

    assert_eq!(found.env, env(4));
    assert_eq!(found.off, None);
    assert_eq!(pane.len(), 1);
    assert!(pane[0].outside);
    assert_eq!(pane[0].state, Some(State::On));
    assert_eq!(above(env(4), &machines), None);
    let fleet_pane = rows(env(1), true, &machines);
    assert!(
        fleet_pane
            .iter()
            .any(|row| row.name == "rented" && row.outside && row.state == Some(State::On))
    );
}

#[test]
fn a_row_has_one_state() {
    let with = |edit: fn(&mut Machine)| {
        let mut machines = fleet();
        edit(&mut machines[1]);
        rows(env(1), true, &machines).remove(0)
    };

    let older = with(|studio| {
        studio.contact = Connection::Incompatible;
        studio.list = Some(listed(&[AutomationState::Changed]));
    });
    let away = with(|studio| studio.contact = Connection::Unreachable);
    let asking = with(|studio| {
        if let Some(host) = &mut studio.host {
            host.held = Some(Held::Unasked);
        }
    });
    let changed = with(|studio| {
        studio.list = Some(listed(&[
            AutomationState::On,
            AutomationState::Failing,
            AutomationState::Changed,
        ]));
    });
    let failing = with(|studio| {
        studio.list = Some(listed(&[AutomationState::On, AutomationState::Failing]));
    });
    let off = with(|studio| studio.list = Some(listed(&[AutomationState::Off])));
    let empty = with(|studio| studio.list = Some(listed(&[])));

    assert_eq!(older.state, Some(State::NeedsUpdate));
    assert_eq!(older.limit, Limit::Unknown);
    assert_eq!(away.state, Some(State::Unreachable { stops: true }));
    assert_eq!(away.line, Some(Line::Unreached));
    assert_eq!(away.limit, Limit::Held(None, Off::Unreachable));
    assert_eq!(asking.state, Some(State::Checking));
    assert_eq!(changed.state, Some(State::Changed));
    assert_eq!(failing.state, Some(State::Failing));
    assert_eq!(off.state, Some(State::Off));
    assert_eq!(empty.state, None);
}

#[test]
fn the_selected_machine_a_member_turns_away_says_by_whom() {
    let mut machines = fleet();
    if let Some(host) = &mut machines[1].host {
        let by = named(3, "build-box");
        host.held = Some(Held::TurnedAway {
            machines: vec![by.key],
        });
        host.turned_away = vec![by];
    }
    let names = vec!["build-box".to_owned()];

    let row = rows(env(1), true, &machines).remove(0);

    assert_eq!(row.state, Some(State::Waiting));
    assert_eq!(row.line, Some(Line::TurnedAway(names.clone())));
    assert_eq!(card(&machines).turned_away, names);
    assert_eq!(runner(env(1), &machines).turned_away, names);
}

#[test]
fn a_machine_that_has_not_stopped_is_waited_for() {
    let build = named(3, "build-box");
    let machines = all_say(
        fleet(),
        Some(&named(2, "Studio")),
        std::slice::from_ref(&build),
    );

    let rows = rows(env(1), true, &machines);

    assert_eq!(rows[0].state, Some(State::Waiting));
    assert_eq!(rows[0].line, None, "the line over the rows says it");
    assert_eq!(rows[1].name, "build-box");
    assert_eq!(rows[1].state, Some(State::Stopping));
    assert_eq!(rows[1].line, None);
    assert_eq!(
        above(env(1), &machines),
        Some(Above::Moving {
            to: "Studio".to_owned(),
            stopping: vec!["build-box".to_owned()],
        })
    );
}

#[test]
fn a_fleet_with_nothing_selected_holds_every_switch() {
    let machines = all_say(fleet(), None, &[]);

    assert_eq!(above(env(1), &machines), Some(Above::NoneChosen));
    assert_eq!(runner(env(1), &machines).off, Some(Off::NoSelection));
    assert!(
        rows(env(1), true, &machines)
            .iter()
            .all(|row| row.state.is_none())
    );
}

#[test]
fn a_repository_without_an_origin_has_its_own_row_alone() {
    assert_eq!(rows(env(1), false, &fleet()).len(), 1);
}

#[test]
fn a_machine_says_what_it_lacks_once_per_kind() {
    let mut machines = fleet();
    let mut list = listed(&[AutomationState::On, AutomationState::On]);
    for view in &mut list.automations {
        view.pickup = Some(ensemblr_client::PickupStatus {
            scope: ensemblr_core::automation::pickup::PickupScope::default(),
            limit: ensemblr_core::automation::pickup::PickupLimit::DEFAULT,
            notices: vec![
                PickupNotice::NotConnected {
                    tracker: IssueSource::Linear,
                },
                PickupNotice::NotConnected {
                    tracker: IssueSource::Github,
                },
                PickupNotice::ForgeUnknown,
            ],
        });
    }
    machines[1].list = Some(list);

    let studio = rows(env(1), true, &machines).remove(0);

    assert_eq!(
        studio.lacks,
        [
            Lack::Tracker(IssueSource::Linear),
            Lack::Forge {
                source: IssueSource::Github,
                host: Some("github.com".to_owned()),
            },
        ]
    );
}

#[test]
fn the_sign_in_command_names_a_host_that_needs_naming() {
    assert_eq!(
        sign_in_command(IssueSource::Github, Some("github.com")),
        "gh auth login"
    );
    assert_eq!(
        sign_in_command(IssueSource::Github, Some("git.acme.dev")),
        "gh auth login --hostname git.acme.dev"
    );
    assert_eq!(
        sign_in_command(IssueSource::Gitlab, Some("git.example.com")),
        "glab auth login --hostname git.example.com"
    );
}

#[test]
fn the_card_lists_this_machine_first_and_offers_to_give_up_only_the_unreachable() {
    let build = named(3, "build-box");
    let mut machines = all_say(
        fleet(),
        Some(&named(2, "Studio")),
        std::slice::from_ref(&build),
    );

    let reachable = card(&machines);
    machines[2].contact = Connection::Unreachable;
    let away = card(&machines);

    let names: Vec<&str> = reachable
        .members
        .iter()
        .map(|member| member.name.as_str())
        .collect();
    assert_eq!(names, ["This Mac", "Studio", "build-box"]);
    assert_eq!(reachable.waiting[0].contact, Connection::Ready);
    assert_eq!(away.waiting[0].contact, Connection::Unreachable);
    assert_eq!(away.unreached(build.key), Vec::<String>::new());
}

#[test]
fn the_card_says_automations_stopped_only_when_something_was_on() {
    let mut machines = all_say(fleet(), None, &[]);

    assert!(!card(&machines).stopped);
    if let Some(host) = &mut machines[2].host {
        host.needs_selection = true;
    }
    assert!(card(&machines).stopped);
}

/// A Machine's repository `website` as Project `n` of Environment `n`,
/// declaring one automation in `state` that runs `command`.
fn survey(n: u8, command: &str, state: AutomationState) -> Survey {
    Survey {
        env: env(n),
        repos: vec![Repo {
            project: project(n),
            key: "github.com/acme/website".to_owned(),
            label: "acme/website".to_owned(),
        }],
        lists: vec![ensemblr_client::AutomationList {
            project: project(n),
            ..crate::model::automations::testing::list(
                vec![crate::model::automations::testing::view(
                    "audit", command, state,
                )],
                false,
            )
        }],
    }
}

#[test]
fn what_runs_on_the_selected_machine_with_the_same_text_is_ticked() {
    let target = survey(2, "just audit", AutomationState::Off);
    let ticked =
        |other: Survey| plan(&target, &[other], Some(env(1))).offers[0].automations[0].ticked;

    assert!(ticked(survey(1, "just audit", AutomationState::On)));
    assert!(!ticked(survey(1, "just other", AutomationState::On)));
    assert!(!ticked(survey(1, "just audit", AutomationState::Off)));
}

/// `survey` with its automation a pickup that goes by the links `rows`, whose
/// fingerprint is `print`.
fn picking_up(survey: Survey, rows: &[&str], print: u8) -> Survey {
    use crate::model::pickup::testing::{link, picked, pickup, view};
    use ensemblr_core::integrations::{LinkKind, LinkTracker};
    let block = pickup("Ready", "/go", "15m");
    let list = &survey.lists[0];
    let teams = rows.iter().map(|name| link(LinkKind::Container, name, &[]));
    let next = ensemblr_client::AutomationList {
        automations: vec![view(
            "audit",
            &block,
            list.automations[0].state,
            ensemblr_core::automation::pickup::PickupScope::default(),
        )],
        links: vec![picked(LinkTracker::Linear, teams.collect())],
        links_shown: [print; 32],
        repository: None,
        ..list.clone()
    };
    Survey {
        lists: vec![next],
        ..survey
    }
}

#[test]
fn a_pickup_is_offered_with_the_targets_links_and_ticked_only_when_they_are_the_same() {
    let off = survey(2, "", AutomationState::Off);
    let on = survey(1, "", AutomationState::On);
    let target = picking_up(off, &["Platform"], 1);
    let planned = |other| plan(&target, &[other], Some(env(1))).offers.remove(0);

    let other_links = planned(picking_up(on.clone(), &["Website"], 2));
    assert_eq!(other_links.links, target.lists[0].links);
    assert!(!other_links.automations[0].ticked);
    assert!(planned(picking_up(on, &["Platform"], 1)).automations[0].ticked);
}

#[test]
fn a_changed_automation_is_never_ticked() {
    let target = survey(2, "just audit", AutomationState::Changed);
    let other = survey(1, "just audit", AutomationState::On);

    let planned = plan(&target, &[other], Some(env(1)));

    assert!(!planned.offers[0].automations[0].ticked);
    assert_eq!(planned.changes(), Vec::new());
}

#[test]
fn a_repository_the_target_lacks_is_named_and_unticking_turns_off() {
    let target = survey(2, "just audit", AutomationState::On);
    let mut other = survey(1, "just audit", AutomationState::On);
    other.repos.push(Repo {
        project: project(9),
        key: "github.com/acme/api".to_owned(),
        label: "acme/api".to_owned(),
    });
    other.lists.push(ensemblr_client::AutomationList {
        project: project(9),
        ..listed(&[AutomationState::On])
    });

    let planned = plan(&target, &[other], None);

    assert_eq!(planned.missing, ["acme/api"]);
    assert_eq!(planned.changes(), Vec::new());
    let name = planned.offers[0].automations[0].view.name;
    let unticked = planned.ticked(project(2), name, false);
    assert!(matches!(unticked.changes().as_slice(), [(_, offered)] if !offered.ticked));
    assert_eq!(unticked.carrying(&unticked), unticked);
    assert_eq!(planned.carrying(&unticked), unticked);
}

/// The plan of two repositories that each declare `audit`, running `command`,
/// off.
fn two_repositories(command: &str) -> Plan {
    let mut target = survey(2, command, AutomationState::Off);
    target.repos.push(Repo {
        project: project(9),
        key: "github.com/acme/api".to_owned(),
        label: "acme/api".to_owned(),
    });
    target.lists.push(ensemblr_client::AutomationList {
        project: project(9),
        ..target.lists[0].clone()
    });
    plan(&target, &[], None)
}

#[test]
fn a_tick_is_carried_by_repository_and_name_while_the_text_is_the_same() {
    let shown = two_repositories("just audit");
    let name = shown.offers[0].automations[0].view.name;
    let chosen = shown.ticked(project(9), name, true);
    let ticks = |plan: &Plan| {
        plan.offers
            .iter()
            .map(|offer| (offer.project, offer.automations[0].ticked))
            .collect::<Vec<_>>()
    };

    assert_eq!(
        ticks(&shown.carrying(&chosen)),
        [(project(9), true), (project(2), false)]
    );
    assert_eq!(
        ticks(&two_repositories("just audit --fix").carrying(&chosen)),
        [(project(9), false), (project(2), false)]
    );
}

#[test]
fn a_dialed_machine_says_connecting_not_unreachable() {
    let mut machines = all_say(fleet(), Some(&named(2, "Studio")), &[]);
    machines[1].contact = Connection::Connecting;

    let rows = rows(env(1), true, &machines);

    assert_eq!(rows[0].limit, Limit::Held(None, Off::Connecting));
}

#[test]
fn with_nothing_selected_a_stopping_machine_names_no_successor() {
    let build = named(3, "build-box");
    let mut machines = all_say(fleet(), None, std::slice::from_ref(&build));

    let stopping = |machines: &[Machine]| {
        let rows = rows(env(1), true, machines);
        let row = rows.into_iter().find(|row| row.env == env(3));
        row.map(|row| (row.state, row.line))
    };

    assert_eq!(stopping(&machines), Some((Some(State::Stopping), None)));
    machines[2].contact = Connection::Unreachable;
    assert_eq!(
        stopping(&machines),
        Some((Some(State::Unreachable { stops: true }), None))
    );
}

#[test]
fn a_stopping_member_of_another_version_is_told_apart_from_an_unreachable_one() {
    let build = named(3, "build-box");
    let mut machines = all_say(
        fleet(),
        Some(&named(2, "Studio")),
        std::slice::from_ref(&build),
    );
    machines[2].contact = Connection::Incompatible;

    assert_eq!(card(&machines).waiting[0].contact, Connection::Incompatible);
}

#[test]
fn a_pane_of_a_machine_that_dropped_off_follows_the_fleets_word() {
    let mut machines = all_say(fleet(), Some(&named(1, "This Mac")), &[]);
    machines[2].contact = Connection::Unreachable;
    if let Some(host) = &mut machines[2].host {
        host.selected = Some(named(2, "Studio"));
    }

    assert_eq!(runner(env(3), &machines).env, env(1));
    assert_eq!(
        above(env(3), &machines),
        Some(Above::Runs("This Mac".to_owned()))
    );

    machines[0].contact = Connection::Unreachable;
    if let Some(host) = &mut machines[0].host {
        host.selected = Some(named(3, "build-box"));
    }
    assert_eq!(
        runner(env(3), &machines).env,
        env(1),
        "Studio still answers"
    );
}

#[test]
fn nothing_is_changed_on_the_word_of_a_machine_that_does_not_answer() {
    let mut machines = all_say(fleet(), Some(&named(2, "Studio")), &[]);
    machines[2].key = None;
    machines[2].contact = Connection::Unreachable;

    let outside = runner(env(3), &machines);

    assert_eq!(outside.env, env(2), "its own last word still names it");
    assert_eq!(outside.off, Some(Off::Connecting));
}
