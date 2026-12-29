//! Issue pickup and the automations Machine as the CLI shows and sets them.

use ensemblr_core::EnvironmentId;
use ensemblr_core::automation::pickup::{PickupLimit, PickupScope};
use ensemblr_core::fleet::automations::{Held, Pick};
use ensemblr_core::fleet::{FleetList, FleetMember, MachineKey};
use ensemblr_core::integrations::{IssueSource, LinkKind, LinkTracker};
use ensemblr_protocol::{
    AutomationHost, FleetRequest, FleetResponse, FleetView, LeftOut, LeftOutReason, ListenSetting,
    MachineRef, PickupIssue, PickupLinks, PickupNotice, PickupReport, PickupStatus, ProjectInfo,
    RepositoryHost, Stopping,
};
use ensemblr_protocol::{LinkRow, LinkState};

use super::*;

/// An Environment id.
const ENVIRONMENT: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";

/// The Machine `byte` names, as a host answer refers to it.
fn machine(byte: u8, name: &str) -> MachineRef {
    MachineRef {
        key: MachineKey([byte; 32]),
        environment: ENVIRONMENT.parse::<EnvironmentId>().unwrap(),
        name: name.to_owned(),
    }
}

/// This Machine in a Fleet that runs automations on `studio` and waits for
/// `macbook`.
fn host(limit: Option<u8>) -> AutomationHost {
    AutomationHost {
        repositories: Vec::new(),
        give_up: vec![ensemblr_protocol::MachineGiveUp {
            machine: machine(0xbb, "macbook"),
            scopes: vec![ensemblr_protocol::GiveUpScope {
                repository: None,
                stopping: Pick {
                    revision: 2,
                    by: MachineKey([0xaa; 32]),
                },
                newest: Pick {
                    revision: 3,
                    by: MachineKey([0xaa; 32]),
                },
            }],
        }],
        environment: ENVIRONMENT.parse().unwrap(),
        fleet: true,
        selected: Some(machine(0xaa, "studio")),
        stopping: vec![Stopping {
            machine: machine(0xbb, "macbook"),
            pick: Pick {
                revision: 2,
                by: MachineKey([0xaa; 32]),
            },
        }],
        held: Some(Held::Elsewhere {
            machine: MachineKey([0xaa; 32]),
        }),
        turned_away: Vec::new(),
        limit: limit.and_then(PickupLimit::new),
        needs_selection: false,
    }
}

/// The pickup `implement`, off, with `latest` as its last run.
fn implement(latest: Option<AutomationRunView>) -> AutomationView {
    AutomationView {
        name: "implement".parse().unwrap(),
        action: Action::Pickup {
            issues: "Ready for agent".to_owned(),
            prompt: "/go".to_owned(),
            max_active: PickupLimit::DEFAULT,
            batch: false,
        },
        every: Span::parse("15m").unwrap(),
        state: AutomationState::Off,
        enabled_at: None,
        last_fired_at: None,
        next_due_at: None,
        latest,
        pickup: Some(PickupStatus {
            scope: PickupScope {
                linear_teams: vec!["WEB".to_owned()],
                ..PickupScope::default()
            },
            limit: PickupLimit::new(6).unwrap(),
            notices: Vec::new(),
        }),
    }
}

/// [`implement`] taking its issues as a batch.
fn batching() -> AutomationView {
    let mut view = implement(None);
    if let Action::Pickup { batch, .. } = &mut view.action {
        *batch = true;
    }
    view
}

/// A list of [`implement`] that takes the issues of the Linear project `name` in
/// one team, picked in the app.
fn taking(name: &str) -> AutomationList {
    AutomationList {
        links: vec![PickupLinks {
            tracker: LinkTracker::Linear,
            picked: true,
            rows: Some(vec![LinkRow {
                kind: LinkKind::Project,
                id: "project-1".to_owned(),
                name: Some(name.to_owned()),
                key: String::new(),
                teams: vec!["WEB".to_owned()],
                organizations: vec!["Acme".to_owned()],
                state: LinkState::Found,
            }]),
        }],
        links_shown: [7; 32],
        ..list(implement(None))
    }
}

/// An issue of Linear's.
fn issue(identifier: &str) -> PickupIssue {
    PickupIssue {
        source: IssueSource::Linear,
        identifier: identifier.to_owned(),
        url: format!("https://linear.app/x/issue/{identifier}"),
    }
}

/// A scripted daemon in a folder of its own, with its socket's path.
fn serve(answer: Answer) -> (tempfile::TempDir, PathBuf, JoinHandle<Vec<Request>>) {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("d.sock");
    let daemon = scripted(&socket, answer);
    (directory, socket, daemon)
}

#[tokio::test]
async fn list_names_each_kind_and_says_where_automations_run() {
    let (_directory, socket, _daemon) = serve(answer_with(|request| {
        if matches!(request, Request::Automation(AutomationRequest::Host)) {
            return ok(AutomationResponse::Host(host(None)));
        }
        let mut both = list(view(AutomationState::Off, None));
        both.automations.push(implement(None));
        ok(AutomationResponse::Listed(both))
    }));

    let output = ensemblr(&socket, &["automation", "list", "--project", "demo"]).await;

    let text = stdout(&output);
    for expected in ["KIND", "command", "pickup", "implement"] {
        assert!(text.contains(expected), "{expected} missing from {text}");
    }
    assert!(
        stderr(&output).contains("Automations run on studio, not on this Machine."),
        "{}",
        stderr(&output)
    );
}

/// What `automation list` and `automation enable` say of `demo` on `build-box`,
/// where the default's Machine is held for `default` and `demo`, on
/// `selected` by a choice of its own, for `own`.
async fn said_of_its_own(
    default: Option<Held>,
    own: Option<Held>,
    selected: MachineRef,
) -> [String; 2] {
    let answered = AutomationHost {
        held: default,
        stopping: Vec::new(),
        repositories: vec![RepositoryHost {
            repository: ORIGIN.to_owned(),
            selected: Some(selected),
            follows: false,
            stopping: Vec::new(),
            held: own,
        }],
        ..host(None)
    };
    let mut said = Vec::new();
    for arguments in [
        vec!["automation", "list", "--project", "demo"],
        vec!["automation", "enable", "implement", "--project", "demo"],
    ] {
        let answered = answered.clone();
        let (_directory, socket, _daemon) = serve(Box::new(move |request| match request {
            Request::ListProjects => Outcome::Ok(Response::Projects {
                projects: vec![ProjectInfo {
                    origin: Some(ORIGIN.to_owned()),
                    ..project()
                }],
            }),
            Request::Automation(AutomationRequest::Host) => {
                ok(AutomationResponse::Host(answered.clone()))
            }
            Request::Automation(AutomationRequest::Enable { .. }) => {
                ok(AutomationResponse::Enabled {
                    automation: Box::new(implement(None)),
                })
            }
            _ => ok(AutomationResponse::Listed(list(implement(None)))),
        }));
        let output = ensemblr(&socket, &arguments).await;
        assert!(output.status.success(), "{}", stderr(&output));
        said.push(format!("{}{}", stdout(&output), stderr(&output)));
    }
    said.try_into().unwrap()
}

/// The `origin` of `demo`.
const ORIGIN: &str = "github.com/acme/demo";

#[tokio::test]
async fn a_repository_is_judged_by_its_own_machine_not_by_the_default() {
    let studio = machine(0xaa, "studio");
    let build_box = machine(0xcc, "build-box");
    let elsewhere = |machine: &MachineRef| {
        Some(Held::Elsewhere {
            machine: machine.key,
        })
    };

    let here = said_of_its_own(elsewhere(&studio), None, build_box.clone()).await;
    let there = said_of_its_own(None, elsewhere(&build_box), build_box).await;

    for text in here {
        assert!(!text.contains("not on this Machine"), "{text}");
    }
    for text in there {
        assert!(
            text.contains("utomations run on build-box, not on this Machine"),
            "{text}"
        );
    }
}

#[tokio::test]
async fn enable_of_a_pickup_prints_its_marker_prompt_and_scope() {
    let (_directory, socket, daemon) = serve(answer_with(|request| match request {
        Request::Automation(AutomationRequest::Refresh { .. }) => {
            ok(AutomationResponse::Listed(taking("Website")))
        }
        Request::Automation(AutomationRequest::Host) => ok(AutomationResponse::Host(host(None))),
        _ => ok(AutomationResponse::Enabled {
            automation: Box::new(implement(None)),
        }),
    }));

    let output = ensemblr(
        &socket,
        &["automation", "enable", "implement", "--project", "demo"],
    )
    .await;

    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    for expected in [
        "issues   Ready for agent",
        "prompt   /go",
        "at once  6",
        "scope    Linear project Website, only WEB, picked in the app",
        "It won't run here: automations run on studio",
    ] {
        assert!(text.contains(expected), "{expected} missing from {text}");
    }
    assert!(daemon.await.unwrap().iter().any(|request| matches!(
        request,
        Request::Automation(AutomationRequest::Enable {
            shown: Shown::Pickup { links: [7, ..], .. },
            ..
        })
    )));
}

#[tokio::test]
async fn a_batch_is_named_in_the_list_and_before_it_is_enabled() {
    let batches = || {
        serve(answer_with(|request| match request {
            Request::Automation(AutomationRequest::Host) => {
                ok(AutomationResponse::Host(host(None)))
            }
            Request::Automation(AutomationRequest::Enable { .. }) => {
                ok(AutomationResponse::Enabled {
                    automation: Box::new(batching()),
                })
            }
            _ => ok(AutomationResponse::Listed(list(batching()))),
        }))
    };
    let (_first, socket, _daemon) = batches();
    let listed = ensemblr(&socket, &["automation", "list", "--project", "demo"]).await;
    let (_second, socket, _daemon) = batches();
    let enable = ["automation", "enable", "implement", "--project", "demo"];
    let enabled = ensemblr(&socket, &enable).await;

    let rows = stdout(&listed);
    let row = rows.lines().find(|line| line.starts_with("implement"));
    assert_eq!(
        row.and_then(|row| row.split_whitespace().nth(1)),
        Some("batch"),
        "{rows}"
    );
    let text = stdout(&enabled);
    let line = "batch    one Session for all ready issues, up to 20";
    assert!(text.contains(line), "{text}{}", stderr(&enabled));
}

#[tokio::test]
async fn enable_of_a_pickup_whose_links_changed_meanwhile_prints_the_ones_in_effect() {
    let (_directory, socket, _daemon) = serve(answer_with(|request| match request {
        Request::Automation(AutomationRequest::Refresh { .. }) => {
            ok(AutomationResponse::Listed(taking("Website")))
        }
        Request::Automation(AutomationRequest::List { .. }) => {
            ok(AutomationResponse::Listed(taking("Billing")))
        }
        _ => refused(AutomationFailure::CommandChanged {
            automation: "implement".parse().unwrap(),
        }),
    }));

    let output = ensemblr(
        &socket,
        &["automation", "enable", "implement", "--project", "demo"],
    )
    .await;

    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let text = stdout(&output);
    let now = text.split_once("Now:").expect("the fresh list").1;
    assert!(now.contains("Linear project Billing, only WEB"), "{text}");
    assert!(stderr(&output).contains("nothing was enabled"));
}

#[tokio::test]
async fn log_of_a_pickup_prints_its_record() {
    let report = PickupReport {
        marker: "Ready".to_owned(),
        started: Vec::new(),
        left_out: vec![LeftOut {
            issue: issue("WEB-151"),
            reason: LeftOutReason::OverLimit,
        }],
        more_left_out: 2,
        notices: vec![PickupNotice::NoScope {
            tracker: IssueSource::Kaneo,
        }],
    };
    let mut latest = run(RunOutcome::Succeeded, None);
    latest.pickup = Some(report);
    let (_directory, socket, _daemon) = serve(answer_with(move |request| match request {
        Request::ListWorkspaces { .. } => Outcome::Ok(Response::Workspaces {
            workspaces: Vec::new(),
        }),
        _ => ok(AutomationResponse::Log {
            run: latest.clone(),
            text: String::new(),
            truncated: false,
        }),
    }));

    let output = ensemblr(
        &socket,
        &["automation", "log", "implement", "--project", "demo"],
    )
    .await;

    let text = stdout(&output);
    for expected in [
        "left out  WEB-151  over the limit",
        "left out  2 more",
        "skipped   Kaneo  no scope",
    ] {
        assert!(text.contains(expected), "{expected} missing from {text}");
    }
}

#[tokio::test]
async fn limit_is_shown_set_and_cleared_within_its_range() {
    for (arguments, limit, says) in [
        (vec!["automation", "limit"], None, "as each repository says"),
        (
            vec!["automation", "limit", "6"],
            Some(6),
            "at most 6 issues",
        ),
        (
            vec!["automation", "limit", "default"],
            None,
            "as each repository says",
        ),
    ] {
        let (_directory, socket, daemon) =
            serve(Box::new(move |_| ok(AutomationResponse::Host(host(limit)))));

        let output = ensemblr(&socket, &arguments).await;

        assert!(stdout(&output).contains(says), "{}", stdout(&output));
        let expected = match arguments.get(2) {
            None => AutomationRequest::Host,
            Some(_) => AutomationRequest::SetLimit {
                limit: limit.and_then(PickupLimit::new),
            },
        };
        assert_eq!(daemon.await.unwrap(), vec![Request::Automation(expected)]);
    }
    for refused in ["0", "11"] {
        let output = ensemblr(Path::new("/nowhere"), &["automation", "limit", refused]).await;
        assert!(!output.status.success());
        assert!(
            stderr(&output).contains("from 1 to 10"),
            "{}",
            stderr(&output)
        );
    }
}

/// A Fleet with `mini` as its one member.
fn fleet() -> FleetView {
    let key = MachineKey([0xcc; 32]);
    let mut members = FleetList::default();
    members.members.insert(
        key,
        FleetMember {
            key,
            environment: ENVIRONMENT.parse().unwrap(),
            name: "mini".to_owned(),
            added_by: key,
            revision: 1,
            addresses: Vec::new(),
            hostnames: Vec::new(),
            port: 7733,
        },
    );
    FleetView {
        me: None,
        list: members,
        listening: Vec::new(),
        setting: ListenSetting::default(),
        listen_problem: None,
    }
}

/// A daemon that answers the host, the Fleet and a choice.
fn chooser() -> Answer {
    Box::new(|request| match request {
        Request::Fleet(FleetRequest::View) => {
            Outcome::Ok(Response::Fleet(FleetResponse::View(fleet())))
        }
        _ => ok(AutomationResponse::Host(host(None))),
    })
}

#[tokio::test]
async fn machine_set_asks_first_and_yes_skips_the_question() {
    let selected = |seen: Vec<Request>| {
        seen.iter().any(|request| {
            matches!(
                request,
                Request::Automation(AutomationRequest::SelectMachine { .. })
            )
        })
    };
    let (_directory, socket, asked) = serve(chooser());

    let output = ensemblr(&socket, &["automation", "machine", "set", "mini"]).await;

    assert!(
        stderr(&output).contains("Run automations on mini? studio stops first"),
        "{}",
        stderr(&output)
    );
    assert!(stdout(&output).contains("Nothing changed."));
    assert!(!selected(asked.await.unwrap()));

    let (_directory, socket, agreed) = serve(chooser());
    let output = ensemblr(&socket, &["automation", "machine", "set", "mini", "--yes"]).await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(selected(agreed.await.unwrap()));
}

#[tokio::test]
async fn machine_show_and_give_up_name_who_is_waited_for() {
    let (_directory, socket, _daemon) = serve(chooser());
    let shown = ensemblr(&socket, &["automation", "machine", "show"]).await;
    assert_eq!(
        stdout(&shown),
        "Automations run on studio.\nWaiting for macbook to stop.\n"
    );

    let (_directory, socket, given_up) = serve(chooser());
    ensemblr(
        &socket,
        &["automation", "machine", "give-up", "macbook", "--yes"],
    )
    .await;
    assert!(given_up.await.unwrap().iter().any(|request| matches!(
        request,
        Request::Automation(AutomationRequest::GiveUpMachine { scopes, .. }) if scopes.len() == 1 && scopes[0].stopping.revision == 2
    )));
}

#[tokio::test]
async fn set_with_a_project_moves_only_that_one() {
    let (_directory, socket, daemon) = serve(chooser());
    let output = ensemblr(
        &socket,
        &[
            "automation",
            "machine",
            "set",
            "mini",
            "--project",
            "github.com/acme/website",
            "--yes",
        ],
    )
    .await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(daemon.await.unwrap().iter().any(|request| matches!(request,
        Request::Automation(AutomationRequest::SelectMachine { repositories, key: Some(_), .. })
        if repositories == &["github.com/acme/website"]
    )));
}

#[tokio::test]
async fn follow_requires_a_repository_and_sends_no_machine() {
    let output = ensemblr(Path::new("/nowhere"), &["automation", "machine", "follow"]).await;
    assert!(!output.status.success());
    let (_directory, socket, daemon) = serve(chooser());
    let output = ensemblr(
        &socket,
        &[
            "automation",
            "machine",
            "follow",
            "--project",
            "github.com/acme/website",
            "--yes",
        ],
    )
    .await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(daemon.await.unwrap().iter().any(|request| matches!(request,
        Request::Automation(AutomationRequest::SelectMachine { repositories, key: None, .. })
        if repositories == &["github.com/acme/website"]
    )));
}

/// A Project name resolves through its origin; a missing origin cannot pin the default.
#[tokio::test]
async fn machine_project_names_use_their_origin_and_refuse_missing_origins() {
    for origin in [Some("git.test/acme/website"), None] {
        let (_directory, socket, daemon) = serve(Box::new(move |request| match request {
            Request::ListProjects => Outcome::Ok(Response::Projects {
                projects: vec![ProjectInfo {
                    origin: origin.map(str::to_owned),
                    ..project()
                }],
            }),
            Request::Fleet(FleetRequest::View) => {
                Outcome::Ok(Response::Fleet(FleetResponse::View(fleet())))
            }
            _ => ok(AutomationResponse::Host(host(None))),
        }));
        let output = ensemblr(
            &socket,
            &[
                "automation",
                "machine",
                "set",
                "mini",
                "--project",
                "demo",
                "--yes",
            ],
        )
        .await;
        let seen = daemon.await.unwrap();
        assert_eq!(
            output.status.success(),
            origin.is_some(),
            "{}",
            stderr(&output)
        );
        assert_eq!(seen.iter().any(|request| matches!(request, Request::Automation(AutomationRequest::SelectMachine { repositories, .. }) if repositories == &["git.test/acme/website"])), origin.is_some());
        if origin.is_none() {
            assert!(stderr(&output).contains("has no readable origin"));
        }
    }
}
