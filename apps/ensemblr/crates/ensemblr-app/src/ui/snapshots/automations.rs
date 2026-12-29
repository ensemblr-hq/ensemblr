//! The automations pages (ADR 0315): Repository → Automations in each state a
//! row and its Machine can be in (`repo-automations-`), the Add and Edit
//! dialog (`automation-add-`, `automation-edit`), the runs dialog
//! (`automation-runs-`) and You → Automations (`you-automations-`); the scenes
//! of a Machine per repository are in `choosing`.

mod choosing;
pub(super) mod fixtures;
mod overview;

use ensemblr_client::settings::RepoFile;
use ensemblr_client::{
    AutomationList, AutomationRunView, AutomationView, PickupNotice, PickupReport, RunOutcome,
};
use ensemblr_core::automation::state::AutomationState::{
    Changed, Failing, LinksChanged, Off, On, RepositoryChanged,
};
use ensemblr_core::integrations::{IssueSource, LinkTracker};
use gpui::{AnyView, App, Window};

use ensemblr_ui::title_bar::Chrome;
use fixtures::{
    MINUTE, Place, audit, checks, crowd, explore, history, implement, listed, nothing, ran, ready,
    showing, sourceless, usual, with_contact,
};

use super::chat::fixtures::NOW;
use super::environments::settings::env;
use super::fleet_scenes::key;
use super::surface::{Build, Driver, Surface};
use crate::model::Connection;
use crate::model::automation_machines::choice::{Moving, Plan, Repo, Survey, plan};
use crate::model::automation_machines::scope::Scope;
use crate::model::automations::testing::{command, declared, long_links, name, picked, pickup};
use crate::model::automations::{LogState, OpenLog};
use crate::model::workspaces::testing::project_id;
use crate::state::automations::{RunsList, RunsState};
use crate::ui::fleet::choose_machine::{self, Loaded};
use crate::ui::fleet::remove;

/// How far under its button the first item of a menu is, the second, and Remove
/// after a separator.
const FIRST: f32 = 20.;
const SECOND: f32 = 48.;
const REMOVE: f32 = 82.;

/// The ⋯ of the second row, the pickup `implement`.
const ROW_MENU: &str = "automation-more-1";

/// Every scene of the pages and their dialogs.
pub(super) fn surfaces() -> Vec<Surface> {
    [
        states(),
        causes(),
        dialogs(),
        runs(),
        machines(),
        overview::surfaces(),
        choosing::surfaces(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The scene `name` with nothing done in it.
fn still(name: &'static str, build: Build) -> Surface {
    Surface::both(name, build, None)
}

/// Repository → Automations as a whole.
fn states() -> Vec<Surface> {
    vec![
        still("repo-automations-running", |c, w, cx| {
            usual().page(c, w, cx)
        }),
        Surface::both(
            "repo-automations-add-menu",
            |c, w, cx| usual().page(c, w, cx),
            Some(|d| d.click("automations-add")),
        ),
        Surface::both(
            "repo-automations-row-menu",
            |c, w, cx| usual().page(c, w, cx),
            Some(|d| {
                d.scroll_to_top(ROW_MENU, "settings-pane");
                d.click(ROW_MENU);
            }),
        ),
        still("repo-automations-empty", |c, w, cx| {
            showing(Vec::new()).page(c, w, cx)
        }),
        still("repo-automations-loading", |c, w, cx| {
            Place {
                list: None,
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("repo-automations-no-workspace", |c, w, cx| {
            let mut list = usual().list;
            for links in list.iter_mut().flat_map(|list| &mut list.links) {
                links.picked = false;
            }
            Place {
                list,
                live: false,
                at_work: 0,
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("repo-automations-unreadable", |c, w, cx| {
            Place {
                file: RepoFile::Unparseable {
                    line: 12,
                    column: 4,
                },
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("repo-automations-fetch-error", |c, w, cx| {
            let list = usual().list.map(|list| AutomationList {
                fetch_error: Some("could not read from remote repository".to_owned()),
                ..list
            });
            Place { list, ..usual() }.page(c, w, cx)
        }),
        still("repo-automations-no-fleet", |c, w, cx| {
            Place {
                joined: false,
                selected: None,
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("repo-automations-outside", |c, w, cx| {
            Place {
                outside: true,
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("repo-automations-long", long),
        Surface::both(
            "repo-automations-long-whole",
            long,
            Some(|d| {
                d.scroll_to_top("automation-whole-1", "settings-pane");
                d.click("automation-whole-1");
            }),
        ),
    ]
}

/// Repository → Automations with a row, or several, for each thing that can
/// stand in one's way.
fn causes() -> Vec<Surface> {
    vec![
        still("repo-automations-to-turn-on", to_turn_on),
        still("repo-automations-edited", edited),
        Surface::both(
            "repo-automations-row-menu-keep",
            edited,
            Some(|d| {
                d.scroll_to_top("automation-more-0", "settings-pane");
                d.click("automation-more-0");
            }),
        ),
        still("repo-automations-none-chosen", |c, w, cx| {
            Place {
                selected: None,
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("repo-automations-unreachable", |c, w, cx| {
            with_contact(2, Connection::Unreachable).page(c, w, cx)
        }),
        still("repo-automations-outdated", |c, w, cx| {
            with_contact(2, Connection::Incompatible).page(c, w, cx)
        }),
        still("repo-automations-waiting", |c, w, cx| {
            Place {
                stopping: vec![1],
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("repo-automations-waiting-unreachable", |c, w, cx| {
            Place {
                stopping: vec![3],
                ..with_contact(3, Connection::Unreachable)
            }
            .page(c, w, cx)
        }),
        still("repo-automations-asking", |c, w, cx| {
            Place {
                asking: true,
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("repo-automations-turned-away", |c, w, cx| {
            Place {
                turned_away_by: vec![3],
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("repo-automations-not-cloned", |c, w, cx| {
            Place {
                cloned: false,
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("repo-automations-sources", part_sources),
        still("repo-automations-signed-out", |c, w, cx| {
            let sign_in = |tracker| vec![PickupNotice::NotConnected { tracker }];
            let rows = vec![
                explore(On, sign_in(IssueSource::Github)),
                ready("implement", On, sign_in(IssueSource::Linear)),
            ];
            Place {
                list: Some(sourceless(rows)),
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("repo-automations-no-source", |c, w, cx| {
            let list = sourceless(vec![ready("implement", On, Vec::new())]);
            Place {
                list: Some(list),
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("repo-automations-results", results),
        still("repo-automations-at-limit", |c, w, cx| {
            Place {
                at_work: 2,
                ..usual()
            }
            .page(c, w, cx)
        }),
    ]
}

/// The Add and Edit dialog and the question before a removal.
fn dialogs() -> Vec<Surface> {
    let usual_page: Build = |c, w, cx| usual().page(c, w, cx);
    vec![
        Surface::both("automation-add-pickup", usual_page, Some(add_pickup)),
        Surface::both(
            "automation-add-command",
            usual_page,
            Some(|d| pick_item(d, "automations-add", SECOND)),
        ),
        Surface::both(
            "automation-add-new-workspace",
            |c, w, cx| {
                Place {
                    live: false,
                    ..showing(Vec::new())
                }
                .page(c, w, cx)
            },
            Some(|d| {
                d.click("automations-add-pickup");
                d.expect_dialog();
            }),
        ),
        Surface::both(
            "automation-add-problems",
            usual_page,
            Some(|d| {
                add_pickup(d);
                d.in_window("the window becoming active", |window, _| {
                    window.activate_window();
                });
                d.click("automation-input-Every");
                d.keys("cmd-a 1 0 s");
                d.click("automation-input-AtMost");
                d.keys("cmd-a 1 1");
                d.click("automation-field-Prompt");
                d.click("automation-field-Marker");
                d.click("automation-field-Name");
            }),
        ),
        Surface::both(
            "automation-add-no-source",
            |c, w, cx| {
                Place {
                    list: Some(sourceless(Vec::new())),
                    ..usual()
                }
                .page(c, w, cx)
            },
            Some(|d| {
                d.click("automations-add-pickup");
                d.expect_dialog();
            }),
        ),
        Surface::both("automation-edit-pending", edited, Some(edit_pickup)),
        Surface::both("automation-add-long", long, Some(edit_pickup)),
        Surface::both("automation-edit", usual_page, Some(edit_pickup)),
        Surface::both(
            "automation-edit-marker-menu",
            usual_page,
            Some(|d| {
                edit_pickup(d);
                d.click("automation-marker-choose");
            }),
        ),
        Surface::both(
            "automation-remove",
            usual_page,
            Some(|d| pick_in_row(d, REMOVE)),
        ),
    ]
}

/// The runs dialog.
fn runs() -> Vec<Surface> {
    let show_runs = |d: &mut Driver<'_>| pick_in_row(d, FIRST);
    let show_run = |d: &mut Driver<'_>| {
        d.click("automation-fix-0");
        d.expect_dialog();
    };
    vec![
        Surface::both(
            "automation-runs-list",
            |c, w, cx| listing("implement", history()).page(c, w, cx),
            Some(show_runs),
        ),
        Surface::both(
            "automation-runs-command",
            |c, w, cx| {
                let log = "error[vulnerability]: a timing leak in tls-lite\n  = ID: RUSTSEC-2026-0101\n  = Solution: Upgrade to >=0.9.4\nadvisories FAILED";
                Place {
                    log: Some(OpenLog {
                        automation: name("audit"),
                        state: LogState::Shown {
                            text: log.to_owned(),
                            truncated: true,
                        },
                    }),
                    runs: Some(listed_runs("audit", checks())),
                    ..showing(vec![ran(audit(Failing), RunOutcome::Failed, None)])
                }
                .page(c, w, cx)
            },
            Some(show_run),
        ),
        Surface::both(
            "automation-runs-empty",
            |c, w, cx| listing("implement", Vec::new()).page(c, w, cx),
            Some(show_runs),
        ),
        Surface::both(
            "automation-runs-long",
            |c, w, cx| {
                Place {
                    runs: Some(listed_runs("implement", history())),
                    ..crowd()
                }
                .page(c, w, cx)
            },
            Some(|d| {
                pick_in_row(d, FIRST);
                d.click("automation-left-0");
            }),
        ),
    ]
}

/// The list `runs` of the automation `text`, as the dialog has it.
fn listed_runs(text: &str, runs: Vec<AutomationRunView>) -> RunsList {
    RunsList {
        automation: name(text),
        state: RunsState::Shown(runs),
    }
}

/// The usual page with `runs` of `text` kept.
fn listing(text: &str, runs: Vec<AutomationRunView>) -> Place {
    Place {
        runs: Some(listed_runs(text, runs)),
        ..usual()
    }
}

/// You → Automations and the dialogs its card opens.
fn machines() -> Vec<Surface> {
    let you: Build = |c, w, cx| limited().you(c, w, cx).0;
    let lost: Build = |c, w, cx| {
        Place {
            stopping: vec![3],
            ..with_contact(3, Connection::Unreachable)
        }
        .you(c, w, cx)
        .0
    };
    vec![
        still("you-automations-default", you),
        still("you-automations-waiting", lost),
        still("you-automations-stopped", |c, w, cx| {
            Place {
                selected: None,
                ..usual()
            }
            .you(c, w, cx)
            .0
        }),
        still("you-automations-no-fleet", |c, w, cx| {
            Place {
                joined: false,
                selected: None,
                ..usual()
            }
            .you(c, w, cx)
            .0
        }),
        still("you-automations-long", |c, w, cx| {
            Place {
                stopping: vec![3, 5],
                ..crowd()
            }
            .you(c, w, cx)
            .0
        }),
        Surface::both(
            "you-automations-menu",
            you,
            Some(|d| d.click("automations-default-picker")),
        ),
        Surface::both(
            "you-automations-at-once-menu",
            you,
            Some(|d| d.click("automations-limit-0")),
        ),
        Surface::both(
            "you-automations-limits",
            you,
            Some(|d| d.click("automations-default-limits")),
        ),
        Surface::both(
            "you-automations-give-up",
            lost,
            Some(|d| {
                d.click("automations-default-give-up");
                d.expect_dialog();
            }),
        ),
        still("you-automations-choose", choose),
        still("you-automations-remove-machine", |c, w, cx| {
            let (view, app) = usual().you(c, w, cx);
            w.defer(cx, move |window, cx| {
                remove::confirm(&app, key(2), "studio", &[], window, cx);
            });
            view
        }),
    ]
}

/// Picks the item `drop` under `button` in the menu it opens, which opens a
/// dialog.
fn pick_item(d: &mut Driver<'_>, button: &str, drop: f32) {
    d.click(button);
    d.click_below(button, drop);
    d.expect_dialog();
}

/// Opens the Add dialog of a pickup.
fn add_pickup(d: &mut Driver<'_>) {
    pick_item(d, "automations-add", FIRST);
}

/// Picks the item `drop` under the second row's ⋯, scrolled up so that its menu
/// drops down.
fn pick_in_row(d: &mut Driver<'_>, drop: f32) {
    d.scroll_to_top(ROW_MENU, "settings-pane");
    pick_item(d, ROW_MENU, drop);
}

/// Opens the Edit dialog of the second row, a pickup that has run.
fn edit_pickup(d: &mut Driver<'_>) {
    pick_in_row(d, SECOND);
}

/// studio, limited to six issues at once.
fn limited() -> Place {
    let mut place = usual();
    place.machines[1].limit = Some(6);
    place
}

/// Every reason the user has to turn one on, or on again.
fn to_turn_on(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let moved = PickupNotice::RepositoryChanged {
        approved: Some("github.com/acme/website".to_owned()),
        now: Some("github.com/acme/storefront".to_owned()),
    };
    let new = pickup("Todo", "/factory:maintain explore", "1h");
    Place {
        pending: vec![("triage", Some(new))],
        ..showing(vec![
            audit(Changed),
            ready("document", LinksChanged, Vec::new()),
            explore(Off, Vec::new()),
            ready("implement", Changed, Vec::new()),
            ready("review", RepositoryChanged, vec![moved]),
        ])
    }
    .page(chrome, window, cx)
}

/// A pickup the Workspace's file changes and a command it removes.
fn edited(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let changed = pickup("Todo", "/factory:maintain implement --small", "30m");
    Place {
        pending: vec![("audit", None), ("implement", Some(changed))],
        ..showing(vec![
            ran(audit(On), RunOutcome::Succeeded, None),
            implement(),
        ])
    }
    .page(chrome, window, cx)
}

/// Pickups with one source that gives nothing beside one that works, and one
/// whose status nothing has.
fn part_sources(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let marker = PickupNotice::UnknownMarker {
        marker: "Ready for agent".to_owned(),
        trackers: vec![IssueSource::Linear, IssueSource::Github],
    };
    let gone = PickupNotice::UnknownLink {
        tracker: IssueSource::Linear,
        name: "Old website".to_owned(),
    };
    let signed_out = |tracker| PickupNotice::NotConnected { tracker };
    let idle = |text, notice| {
        let shown = ready(text, On, vec![notice]);
        ran(shown, RunOutcome::Succeeded, Some(nothing()))
    };
    showing(vec![
        idle("document", signed_out(IssueSource::Github)),
        ran(
            explore(On, vec![signed_out(IssueSource::Linear)]),
            RunOutcome::Succeeded,
            Some(nothing()),
        ),
        idle("implement", marker),
        idle("review", gone),
    ])
    .page(chrome, window, cx)
}

/// Each way a run can have gone.
fn results(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let every_hour = |text: &str, state| declared(text, &command("just links", "1h"), state);
    let due = AutomationView {
        next_due_at: Some(NOW + 3 * MINUTE),
        ..explore(On, Vec::new())
    };
    showing(vec![
        ran(audit(Failing), RunOutcome::Failed, None),
        due,
        ran(
            ready("implement", On, Vec::new()),
            RunOutcome::Succeeded,
            Some(nothing()),
        ),
        ran(every_hour("links", On), RunOutcome::Running, None),
        ran(every_hour("sitemap", On), RunOutcome::Succeeded, None),
    ])
    .page(chrome, window, cx)
}

/// Long names everywhere: the Machine, eleven links, the marker, a prompt of
/// forty lines and a command.
fn long(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let prompt: Vec<String> = (1..=40)
        .map(|n| format!("{n}. Read the issue, write the failing test, then fix the cause."))
        .collect();
    let marker = "Ready for an agent to implement, review and verify it again";
    let written = pickup(marker, &prompt.join("\n"), "15m");
    let gone = PickupNotice::UnknownLink {
        tracker: IssueSource::Linear,
        name: "Everything the website needs before the relaunch in the second quarter".to_owned(),
    };
    let mut implement = ran(
        declared("implement-every-ready-issue-of-the-website", &written, On),
        RunOutcome::Succeeded,
        Some(PickupReport {
            marker: marker.to_owned(),
            ..nothing()
        }),
    );
    if let Some(pickup) = &mut implement.pickup {
        pickup.notices = vec![gone];
    }
    let sweep = "nix develop -c cargo nextest run --workspace --no-fail-fast --profile nightly -E 'not test(/live/)'";
    let list = listed(vec![
        declared(
            "audit-dependencies-licenses-and-links",
            &command(sweep, "24h"),
            Off,
        ),
        implement,
    ]);
    Place {
        list: Some(AutomationList {
            links: vec![picked(LinkTracker::Linear, long_links())],
            ..list
        }),
        ..crowd()
    }
    .page(chrome, window, cx)
}

/// What choosing build-box would run: two repositories' automations, with
/// `api` left on this Machine.
fn plan_there() -> Plan {
    let survey = |n: u8, repos: Vec<(u128, &str, Vec<AutomationView>)>| Survey {
        env: env(u128::from(n)),
        repos: repos
            .iter()
            .map(|(id, label, _)| Repo {
                project: project_id(*id),
                key: (*label).to_owned(),
                label: (*label).to_owned(),
            })
            .collect(),
        lists: repos
            .into_iter()
            .map(|(id, _, automations)| AutomationList {
                project: project_id(id),
                ..listed(automations)
            })
            .collect(),
    };
    let there = survey(
        3,
        vec![
            (1, "acme/website", vec![audit(Off), implement()]),
            (2, "acme/docs", vec![audit(Off)]),
        ],
    );
    let here = survey(1, vec![(3, "acme/api", vec![audit(On)])]);
    let moving = Moving {
        includes: &|_| true,
        selected: &|_| Some(env(1)),
    };
    plan(&there, &[here], &moving)
}

/// The dialog that moves the automations to build-box.
fn choose(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (view, app) = usual().you(chrome, window, cx);
    window.defer(cx, move |window, cx| {
        let dialog = choose_machine::open(&app, env(3), Scope::Default, window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.shows(Loaded::Read(plan_there()), None, cx);
        });
    });
    view
}
