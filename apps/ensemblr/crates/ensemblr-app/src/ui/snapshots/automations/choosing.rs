//! The scenes of a Machine per repository (ADR 0316): the picker on
//! Repository → Automations and the line under it (`runs-on-`), the choosing
//! dialog for one repository, for the default and refused
//! (`choose-machine-`), and the exceptions on You → Automations.

use ensemblr_client::{AutomationList, AutomationView, WorkspacesEvent};
use ensemblr_core::automation::state::AutomationState::{Off, On};
use ensemblr_core::fleet::automations::{Held, TakesFrom};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::super::environments::settings::env;
use super::super::fleet_scenes::key;
use super::super::surface::{Build, Surface};
use super::fixtures::{
    API, API_PROJECT, Place, audit, crowd, implement, listed, usual, with_contact,
};
use crate::model::Connection;
use crate::model::automation_machines::choice::{Moving, Plan, Repo, Survey, plan};
use crate::model::automation_machines::scope::Scope;
use crate::model::workspaces::testing::project_id;
use crate::state::app::Feed;
use crate::state::environments::Slot;
use crate::ui::fleet::choose_machine::{self, Loaded};

/// The repository the scenes show, as its `origin`.
const WEBSITE: &str = "github.com/acme/website";

/// The scenes of a Machine per repository.
pub(super) fn surfaces() -> Vec<Surface> {
    [picker(), dialogs()].into_iter().flatten().collect()
}

/// The picker, its menu and each line under it.
fn picker() -> Vec<Surface> {
    let still = |name, build: Build| Surface::both(name, build, None);
    vec![
        Surface::both(
            "runs-on-menu",
            |c, w, cx| {
                Place {
                    uncloned: vec![3],
                    ..usual()
                }
                .page(c, w, cx)
            },
            Some(|d| d.click("automations-runs-on-picker")),
        ),
        still("runs-on-own", |c, w, cx| {
            Place {
                own: Some(3),
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("runs-on-own-left", |c, w, cx| {
            Place {
                own_left: true,
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("runs-on-no-remote", |c, w, cx| {
            Place {
                no_remote: true,
                selected: Some(1),
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("runs-on-no-remote-elsewhere", |c, w, cx| {
            Place {
                no_remote: true,
                uncloned: vec![2],
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("runs-on-unreadable", |c, w, cx| {
            Place {
                held: Some(Held::RepositoryUnreadable),
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("runs-on-unknown-work", |c, w, cx| {
            Place {
                held: Some(Held::SharedIssues {
                    repository: "quiet-heron".to_owned(),
                    machine: key(3),
                    from: Box::new(TakesFrom::Forge {
                        repository: String::new(),
                    }),
                }),
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("runs-on-same-issues", |c, w, cx| {
            Place {
                api: Some(1),
                shares: true,
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("runs-on-stopping", |c, w, cx| {
            Place {
                own: Some(3),
                stopping: vec![2],
                ..usual()
            }
            .page(c, w, cx)
        }),
        still("runs-on-stopping-unreachable", |c, w, cx| {
            Place {
                own: Some(3),
                stopping: vec![2],
                ..with_contact(2, Connection::Unreachable)
            }
            .page(c, w, cx)
        }),
        still("runs-on-stopping-shared", |c, w, cx| {
            Place {
                waits_for_api: vec![3],
                ..with_contact(3, Connection::Unreachable)
            }
            .page(c, w, cx)
        }),
    ]
}

/// The automations `name` has on Environment `n`, as Project `id`.
fn website_on(n: u128, id: u128, automations: Vec<AutomationView>) -> Survey {
    Survey {
        env: env(n),
        repos: vec![Repo {
            project: project_id(id),
            key: WEBSITE.to_owned(),
            label: "acme/website".to_owned(),
        }],
        lists: vec![AutomationList {
            project: project_id(id),
            ..listed(automations)
        }],
    }
}

/// What choosing Machine `n` would run of `website`, run now on studio.
fn website_plan(n: u128) -> Plan {
    let there = website_on(n, 1, vec![audit(Off), implement()]);
    let studio = website_on(2, 2, vec![audit(On), implement()]);
    let moving = Moving {
        includes: &|_| true,
        selected: &|_| Some(env(2)),
    };
    plan(&there, &[studio], &moving)
}

/// Opens the choosing dialog of `scope` for Machine `n` over `place`, showing
/// `loaded`.
fn open(
    place: &Place,
    n: u128,
    scope: Scope,
    loaded: Loaded,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let (view, app) = place.you(chrome, window, cx);
    window.defer(cx, move |window, cx| {
        let dialog = choose_machine::open(&app, env(n), scope, window, cx);
        dialog.update(cx, |dialog, cx| dialog.shows(loaded, None, cx));
    });
    view
}

/// The dialog for one repository, following again, refused, and for the
/// default with an exception.
fn dialogs() -> Vec<Surface> {
    let still = |name, build: Build| Surface::both(name, build, None);
    vec![
        still("choose-machine-repository", |c, w, cx| {
            let scope = Scope::one(WEBSITE.to_owned(), false);
            open(&usual(), 3, scope, Loaded::Read(website_plan(3)), c, w, cx)
        }),
        still("choose-machine-use-default", |c, w, cx| {
            let place = Place {
                own: Some(3),
                ..usual()
            };
            let scope = Scope::one(WEBSITE.to_owned(), true);
            open(&place, 2, scope, Loaded::Read(website_plan(2)), c, w, cx)
        }),
        still("choose-machine-refused", |c, w, cx| {
            let place = Place {
                shares: true,
                ..usual()
            };
            let scope = Scope::one(WEBSITE.to_owned(), false);
            open(&place, 3, scope, Loaded::Read(website_plan(3)), c, w, cx)
        }),
        still("choose-machine-not-cloned", |c, w, cx| {
            let place = Place {
                uncloned: vec![3],
                ..usual()
            };
            let scope = Scope::one(WEBSITE.to_owned(), false);
            open(&place, 3, scope, Loaded::Read(Plan::default()), c, w, cx)
        }),
        still("choose-machine-exceptions", |c, w, cx| {
            let place = Place {
                api: Some(1),
                ..usual()
            };
            let loaded = Loaded::Read(website_plan(3));
            open(&place, 3, Scope::Default, loaded, c, w, cx)
        }),
        still("choose-machine-long", |c, w, cx| {
            let place = Place {
                shares: true,
                ..crowd()
            };
            let scope = Scope::Repositories {
                keys: vec![API.to_owned(), WEBSITE.to_owned()],
                follow: false,
            };
            open(&place, 4, scope, Loaded::Read(website_plan(4)), c, w, cx)
        }),
        still("you-automations-exceptions", exceptions),
    ]
}

/// You → Automations with `api` on a Machine of its own: Except names it, and
/// its line in Repositories names that Machine.
///
/// # Arguments
///
/// * `chrome` - The window chrome to draw.
/// * `window` - The window the page opens in.
/// * `cx` - The app.
///
/// # Returns
///
/// The page's view.
fn exceptions(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (view, app) = Place {
        api: Some(1),
        ..usual()
    }
    .you(chrome, window, cx);
    app.update(cx, |app, cx| {
        let api = AutomationList {
            project: project_id(API_PROJECT),
            ..listed(vec![audit(On)])
        };
        app.fold_into(
            Slot::Own,
            Feed::Event(WorkspacesEvent::AutomationsChanged(api)),
        );
        for n in 1..=3 {
            app.take_automation_overview(env(n), None, Vec::new(), cx);
        }
        cx.notify();
    });
    view
}
