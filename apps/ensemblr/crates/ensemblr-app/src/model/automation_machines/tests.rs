//! The runner, the line under Runs on, what a runner lacks, each Machine's
//! limit, the default Machine's card and the choosing dialog's plan.

use std::collections::{BTreeMap, BTreeSet};

use ensemblr_client::integrations::SourceProblem;
use ensemblr_client::{
    AutomationHost, FleetList, FleetMember, GiveUpScope, MachineGiveUp, PickupNotice,
    RepositoryHost, Stopping,
};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::fleet::automations::{Duties, Duty, Held, Pick, TakesFrom, select};
use ensemblr_core::integrations::IssueSource;
use ensemblr_core::{EnvironmentId, ProjectId};

use super::card::{Exception, card};
use super::choice::{Moving, Plan, Repo, Survey, plan};
use super::lack::{Lack, lack, sign_in_command};
use super::limits::{Limit, limits};
use super::page::{PageLine, RunsOn, runs_on};
use super::scope::{Clash, Scope, clash};
use super::testing::{all_say, env, fleet, host, key, machine, named, project};
use super::{Connection, Machine, Off, runner};

/// The plan of the default's move of every repository, each run now on
/// `selected`.
fn planned_from(target: &Survey, others: &[Survey], selected: Option<EnvironmentId>) -> Plan {
    let moving = Moving {
        includes: &|_| true,
        selected: &|_| selected,
    };
    plan(target, others, &moving)
}

#[test]
fn the_runner_of_a_fleet_pane_is_the_selected_machine() {
    let found = runner(env(1), &fleet(), None);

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
        host: Some(AutomationHost {
            repositories: Vec::new(),
            give_up: Vec::new(),
            fleet: false,
            held: None,
            turned_away: Vec::new(),
            ..host(4, None, Vec::new())
        }),
        ..machine(4, "rented")
    });

    let found = runner(env(4), &machines, None);

    assert_eq!(found.env, env(4));
    assert_eq!(found.off, None);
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
    let ticked = |other: Survey| {
        planned_from(&target, &[other], Some(env(1))).offers[0].automations[0].ticked
    };

    assert!(ticked(survey(1, "just audit", AutomationState::On)));
    assert!(!ticked(survey(1, "just other", AutomationState::On)));
    assert!(!ticked(survey(1, "just audit", AutomationState::Off)));
}

/// `survey` with its automation a pickup that goes by the links `rows`, whose
/// fingerprint is `print`.
fn picking_up(survey: Survey, rows: &[&str], print: u8) -> Survey {
    use crate::model::automations::testing::{declared, link, picked, pickup};
    use ensemblr_core::integrations::{LinkKind, LinkTracker};
    let block = pickup("Ready", "/go", "15m");
    let list = &survey.lists[0];
    let teams = rows.iter().map(|name| link(LinkKind::Container, name, &[]));
    let next = ensemblr_client::AutomationList {
        automations: vec![declared("audit", &block, list.automations[0].state)],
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
    let planned = |other| {
        planned_from(&target, &[other], Some(env(1)))
            .offers
            .remove(0)
    };

    let other_links = planned(picking_up(on.clone(), &["Website"], 2));
    assert_eq!(other_links.links, target.lists[0].links);
    assert!(!other_links.automations[0].ticked);
    assert!(planned(picking_up(on, &["Platform"], 1)).automations[0].ticked);
}

#[test]
fn a_changed_automation_is_never_ticked() {
    let target = survey(2, "just audit", AutomationState::Changed);
    let other = survey(1, "just audit", AutomationState::On);

    let planned = planned_from(&target, &[other], Some(env(1)));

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

    let planned = planned_from(&target, &[other], None);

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
    planned_from(&target, &[], None)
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

/// The repository the pane shows.
const WEBSITE: &str = "github.com/acme/website";

/// What Runs on shows for a pane of `pane` over the repository `key`.
fn shown(pane: u8, machines: &[Machine], key: Option<&str>) -> RunsOn {
    let runner = runner(env(pane), machines, key);
    runs_on(env(pane), machines, &runner, key)
}

/// The line under Runs on of a pane of `pane`.
fn line(pane: u8, machines: &[Machine]) -> PageLine {
    shown(pane, machines, Some(WEBSITE)).line
}

#[test]
fn the_line_under_runs_on_is_the_first_that_applies() {
    let followed = fleet();
    assert_eq!(line(1, &followed), PageLine::Follows);

    let mut away = fleet();
    away[1].contact = Connection::Unreachable;
    assert_eq!(line(1, &away), PageLine::Unreachable("Studio".to_owned()));
    away[1].contact = Connection::Incompatible;
    assert_eq!(line(1, &away), PageLine::Outdated("Studio".to_owned()));

    let mut cloneless = fleet();
    cloneless[1].checkout = None;
    assert_eq!(
        line(1, &cloneless),
        PageLine::NotCloned {
            machine: "Studio".to_owned(),
            env: env(2)
        }
    );

    let none = all_say(fleet(), None, &[]);
    assert_eq!(line(1, &none), PageLine::NoneChosen);
}

#[test]
fn a_stopping_machine_that_cannot_be_reached_offers_to_give_up_on_it() {
    let mut machines = all_say(fleet(), Some(&named(2, "Studio")), &[named(3, "Box")]);
    assert!(matches!(line(1, &machines), PageLine::Stopping { .. }));

    if let Some(gone) = machines.iter_mut().find(|machine| machine.env == env(3)) {
        gone.contact = Connection::Unreachable;
    }

    assert!(matches!(
        line(1, &machines),
        PageLine::StoppingUnreachable { waited, shared: false } if waited.name == "Box"
    ));
}

#[test]
fn a_machine_outside_the_fleet_and_one_with_no_fleet_say_so() {
    let mut machines = fleet();
    machines.push(Machine {
        key: None,
        host: None,
        ..machine(4, "rented")
    });
    assert_eq!(line(4, &machines), PageLine::Outside("rented".to_owned()));

    let alone = vec![Machine {
        key: None,
        own: true,
        host: None,
        ..machine(1, "laptop")
    }];
    assert_eq!(line(1, &alone), PageLine::NoFleet);
}

#[test]
fn the_first_thing_a_machine_lacks_is_the_one_told() {
    let unread = |tracker, problem| PickupNotice::Unread { tracker, problem };
    let notices = [
        unread(IssueSource::Github, SourceProblem::GhNotAuthenticated),
        PickupNotice::NotConnected {
            tracker: IssueSource::Linear,
        },
    ];

    assert_eq!(
        lack(&notices, Some("github.acme.dev")),
        Some(Lack::Forge {
            source: IssueSource::Github,
            host: Some("github.acme.dev".to_owned())
        })
    );
    assert_eq!(
        lack(&notices[1..], None),
        Some(Lack::Tracker(IssueSource::Linear))
    );
}

#[test]
fn a_missing_cli_is_not_a_missing_sign_in() {
    for (tracker, problem) in [
        (IssueSource::Github, SourceProblem::GhMissing),
        (IssueSource::Gitlab, SourceProblem::GlabMissing),
    ] {
        let notices = [PickupNotice::Unread { tracker, problem }];

        assert_eq!(lack(&notices, None), Some(Lack::Cli(tracker)));
    }
}

#[test]
fn the_sign_in_command_names_a_host_that_needs_naming() {
    assert_eq!(
        sign_in_command(IssueSource::Github, Some("github.com")),
        "gh auth login"
    );
    assert_eq!(
        sign_in_command(IssueSource::Github, Some("github.acme.dev")),
        "gh auth login --hostname github.acme.dev"
    );
    assert_eq!(
        sign_in_command(IssueSource::Gitlab, Some("gitlab.acme.dev")),
        "glab auth login --hostname gitlab.acme.dev"
    );
}

#[test]
fn issues_at_once_lists_this_machine_first_and_holds_one_that_is_away() {
    let mut machines = fleet();
    machines[1].contact = Connection::Unreachable;

    let rows = limits(&machines);

    assert_eq!(rows[0].env, env(1));
    let studio = rows.iter().find(|row| row.env == env(2)).expect("a row");
    assert!(matches!(studio.limit, Limit::Held(_, Off::Unreachable)));
}

/// A list with one command automation in each of `states`.
fn listed(states: &[AutomationState]) -> ensemblr_client::AutomationList {
    let views = states
        .iter()
        .enumerate()
        .map(|(n, state)| {
            crate::model::automations::testing::view(&format!("job-{n}"), "just job", *state)
        })
        .collect();
    crate::model::automations::testing::list(views, false)
}

/// A dialog keeps the displayed scope snapshot when a newer host changes the same stopping pick.
#[test]
fn a_give_up_card_keeps_the_displayed_scope_set() {
    use ensemblr_client::{GiveUpScope, MachineGiveUp};
    let build = named(3, "build-box");
    let machines = all_say(
        fleet(),
        Some(&named(2, "Studio")),
        std::slice::from_ref(&build),
    );
    let scope = GiveUpScope {
        repository: None,
        stopping: super::testing::pick(),
        newest: super::testing::pick(),
    };
    let displayed: Vec<_> = machines
        .into_iter()
        .map(|machine| Machine {
            host: machine.host.map(|host| AutomationHost {
                give_up: vec![MachineGiveUp {
                    machine: build.clone(),
                    scopes: vec![scope.clone()],
                }],
                ..host
            }),
            ..machine
        })
        .collect();
    let dialog = card(&displayed).waiting[0].clone();
    let next = GiveUpScope {
        repository: Some("git.test/acme/website".to_owned()),
        ..scope.clone()
    };
    let changed: Vec<_> = displayed
        .into_iter()
        .map(|machine| Machine {
            host: machine.host.map(|host| AutomationHost {
                give_up: vec![MachineGiveUp {
                    machine: build.clone(),
                    scopes: vec![next.clone()],
                }],
                ..host
            }),
            ..machine
        })
        .collect();
    assert_eq!(dialog.pick, card(&changed).waiting[0].pick);
    assert_eq!(dialog.scopes, vec![scope]);
    assert_eq!(card(&changed).waiting[0].scopes, vec![next]);
}

/// `machines` where every member lists `website` as `row` says.
fn with_row(machines: Vec<Machine>, row: &RepositoryHost) -> Vec<Machine> {
    machines
        .into_iter()
        .map(|machine| Machine {
            host: machine.host.map(|host| AutomationHost {
                repositories: vec![row.clone()],
                ..host
            }),
            ..machine
        })
        .collect()
}

/// `website` on the build box, with a choice of its own.
fn on_the_build_box() -> RepositoryHost {
    RepositoryHost {
        repository: WEBSITE.to_owned(),
        selected: Some(named(3, "build-box")),
        follows: false,
        stopping: Vec::new(),
        held: None,
    }
}

#[test]
fn a_repository_with_a_machine_of_its_own_runs_there() {
    let machines = with_row(fleet(), &on_the_build_box());

    let found = runner(env(1), &machines, Some(WEBSITE));
    let pane = shown(1, &machines, Some(WEBSITE));

    assert_eq!((found.env, found.own), (env(3), true));
    assert_eq!(
        pane.line,
        PageLine::Own {
            default: Some("Studio".to_owned())
        }
    );
    let picker = pane.picker.expect("a picker");
    assert_eq!(picker.shown.as_deref(), Some("build-box"));
    assert!(!picker.follows && !picker.off);
    let chosen: Vec<&str> = picker
        .offers
        .iter()
        .filter(|offer| offer.chosen)
        .map(|offer| offer.name.as_str())
        .collect();
    assert_eq!(chosen, ["build-box"]);
}

/// `website`, whose own Machine was removed from the Fleet.
fn on_a_removed_machine() -> RepositoryHost {
    RepositoryHost {
        selected: None,
        held: Some(Held::NoSelection),
        ..on_the_build_box()
    }
}

/// What picking a Machine for `website` on the page of This Mac moves.
fn moved_by_a_pick(machines: &[Machine]) -> Scope {
    let picker = shown(1, machines, Some(WEBSITE)).picker.expect("a picker");
    picker.moves(Some(WEBSITE.to_owned()))
}

#[test]
fn a_pick_for_a_repository_whose_own_machine_left_moves_only_it() {
    let own = Scope::one(WEBSITE.to_owned(), false);
    let removed = with_row(fleet(), &on_a_removed_machine());
    assert_eq!(moved_by_a_pick(&removed), own);
    let no_default = all_say(fleet(), None, &[]);
    let removed = with_row(no_default.clone(), &on_a_removed_machine());
    assert_eq!(moved_by_a_pick(&removed), own, "with no default either");
    let elsewhere = with_row(no_default.clone(), &on_the_build_box());
    assert_eq!(moved_by_a_pick(&elsewhere), own, "with only its own");
    assert_eq!(moved_by_a_pick(&no_default), Scope::Default);
    assert_eq!(moved_by_a_pick(&fleet()), own);
}

#[test]
fn the_picker_marks_a_machine_without_a_clone_and_follows_by_default() {
    let mut machines = fleet();
    machines[2].checkout = None;

    let picker = shown(1, &machines, Some(WEBSITE)).picker.expect("a picker");

    assert!(picker.follows);
    assert_eq!(picker.default, Some((env(2), "Studio".to_owned())));
    let cloned: Vec<bool> = picker.offers.iter().map(|offer| offer.cloned).collect();
    assert_eq!(cloned, [true, true, false]);
    assert!(picker.offers.iter().all(|offer| !offer.chosen));
}

#[test]
fn a_repository_without_a_git_remote_cannot_pick_and_says_why() {
    let pane = shown(1, &fleet(), None);

    assert_eq!(pane.line, PageLine::NoRemote { lacking: None });
    assert!(pane.picker.expect("a picker").off);

    let mut elsewhere = fleet();
    elsewhere[1].checkout = None;
    assert_eq!(
        shown(1, &elsewhere, None).line,
        PageLine::NoRemote {
            lacking: Some("Studio".to_owned())
        }
    );

    let nothing = shown(1, &all_say(fleet(), None, &[]), None);

    assert_eq!(nothing.line, PageLine::NoneChosen);
    assert!(!nothing.picker.expect("a picker").off);
}

#[test]
fn a_repository_held_for_shared_issues_names_the_other_one() {
    let other = "github.com/acme/api";
    let row = RepositoryHost {
        held: Some(Held::SharedIssues {
            repository: other.to_owned(),
            machine: key(2),
            from: Box::new(TakesFrom::Forge {
                repository: WEBSITE.to_owned(),
            }),
        }),
        ..on_the_build_box()
    };

    assert_eq!(
        line(1, &with_row(fleet(), &row)),
        PageLine::SameIssues {
            other: other.to_owned(),
            machine: "Studio".to_owned(),
        }
    );
}

#[test]
fn a_wait_for_work_of_another_repository_says_so() {
    let build = named(3, "build-box");
    let waiting = Stopping {
        machine: named(1, "This Mac"),
        pick: super::testing::pick(),
    };
    let row = RepositoryHost {
        stopping: vec![waiting],
        ..on_the_build_box()
    };
    let owing = |repository: Option<String>| {
        with_row(fleet(), &row)
            .into_iter()
            .map(|machine| Machine {
                host: machine.host.map(|host| AutomationHost {
                    give_up: vec![MachineGiveUp {
                        machine: named(1, "This Mac"),
                        scopes: vec![GiveUpScope {
                            repository: repository.clone(),
                            stopping: super::testing::pick(),
                            newest: super::testing::pick(),
                        }],
                    }],
                    ..host
                }),
                ..machine
            })
            .collect::<Vec<_>>()
    };

    let elsewhere = line(1, &owing(Some("github.com/acme/api".to_owned())));
    let own = line(1, &owing(Some(WEBSITE.to_owned())));

    assert_eq!(
        elsewhere,
        PageLine::Stopping {
            to: build.name.clone(),
            from: "This Mac".to_owned(),
            shared: true,
        }
    );
    assert!(matches!(own, PageLine::Stopping { shared: false, .. }));
}

#[test]
fn a_fleet_lists_the_repositories_the_default_does_not_move() {
    let machines = with_row(fleet(), &on_the_build_box());

    assert_eq!(
        card(&machines).exceptions,
        [Exception {
            repository: WEBSITE.to_owned(),
            machine: Some(named(3, "build-box")),
        }]
    );
    let left = card(&with_row(fleet(), &on_a_removed_machine())).exceptions;
    assert_eq!(
        left,
        [Exception {
            repository: WEBSITE.to_owned(),
            machine: None,
        }]
    );
}

#[test]
fn a_repository_whose_own_machine_left_says_so_and_stops() {
    let line = line(1, &with_row(fleet(), &on_a_removed_machine()));

    assert_eq!(line, PageLine::OwnRemoved);
    assert!(line.stops());
}

/// The Fleet where `website` runs on the build box and `api` on Studio, each
/// taking the team Web.
fn split_list() -> FleetList {
    let team = TakesFrom::LinearTeam {
        organization: "acme".to_owned(),
        id: "web".to_owned(),
        name: "Web".to_owned(),
    };
    let members = [1, 2, 3].map(|n| {
        let member = FleetMember {
            key: key(n),
            environment: env(n),
            name: format!("Machine {n}"),
            added_by: key(1),
            revision: 1,
            addresses: Vec::new(),
            hostnames: Vec::new(),
            port: 0,
        };
        (key(n), member)
    });
    let row = |repository: &str| {
        let sources = BTreeSet::from([team.clone()]);
        BTreeMap::from([(repository.to_owned(), sources)])
    };
    let mut list = FleetList {
        members: members.into_iter().collect(),
        takes: BTreeMap::from([(key(2), (1, row(API))), (key(3), (1, row(WEBSITE)))]),
        ..FleetList::default()
    };
    list = select(&list, &[], Some(key(2)), key(1)).expect("a default");
    list.repositories.insert(
        WEBSITE.to_owned(),
        Duties::from_iter([(
            key(3),
            Duty {
                picked: Pick {
                    revision: 2,
                    by: key(1),
                },
                stopped: None,
            },
        )]),
    );
    list
}

/// The repository that shares issues with `website`.
const API: &str = "github.com/acme/api";

#[test]
fn a_choice_that_splits_shared_issues_is_refused_and_names_both() {
    let list = split_list();
    let follower = Scope::Default;

    let found = clash(&list, &follower, key(1), key(1)).expect("refused");

    assert_eq!(
        (found.moving.as_str(), found.staying.as_str()),
        (API, WEBSITE)
    );
    let together = follower.together(&found).expect("both have an origin");
    assert_eq!(
        together,
        Scope::Repositories {
            keys: vec![API.to_owned(), WEBSITE.to_owned()],
            follow: false
        }
    );
    assert_eq!(clash(&list, &together, key(1), key(1)), None);
}

#[test]
fn one_repository_moved_away_from_the_other_is_refused() {
    let list = split_list();
    let scope = Scope::one(API.to_owned(), false);

    let found = clash(&list, &scope, key(1), key(1)).expect("refused");

    assert_eq!(
        (found.moving.as_str(), found.staying.as_str()),
        (API, WEBSITE)
    );
}

#[test]
fn a_repository_without_a_remote_offers_no_shared_move() {
    let found = Clash {
        machine: key(2),
        moving: String::new(),
        staying: WEBSITE.to_owned(),
        from: TakesFrom::Forge {
            repository: WEBSITE.to_owned(),
        },
    };

    assert_eq!(Scope::Default.together(&found), None);
}

#[test]
fn one_repositorys_plan_offers_only_its_own_automations() {
    let mut target = survey(2, "just audit", AutomationState::Off);
    target.repos.push(Repo {
        project: project(9),
        key: API.to_owned(),
        label: "acme/api".to_owned(),
    });
    target.lists.push(ensemblr_client::AutomationList {
        project: project(9),
        ..listed(&[AutomationState::Off])
    });
    let scope = Scope::one(API.to_owned(), false);
    let includes = |key: &str| scope.moves(key, None);
    let moving = Moving {
        includes: &includes,
        selected: &|_| None,
    };

    let planned = plan(&target, &[], &moving);

    let offered: Vec<ProjectId> = planned.offers.iter().map(|offer| offer.project).collect();
    assert_eq!(offered, [project(9)]);
}

#[test]
fn a_new_default_leaves_the_repositories_with_their_own_machine() {
    let list = split_list();

    assert!(Scope::Default.moves(API, Some(&list)));
    assert!(!Scope::Default.moves(WEBSITE, Some(&list)));
}
