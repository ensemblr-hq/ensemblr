//! You → Automations with its Repositories list (`you-automations-`): several
//! repositories in several states, a Machine that can't be reached, none
//! declared and the answer still on its way.

use ensemblr_client::{AutomationList, PickupNotice, RunOutcome, WorkspacesEvent};
use ensemblr_core::automation::state::AutomationState::{Failing, Off, On};
use ensemblr_core::integrations::IssueSource;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::fixtures::{
    Place, audit, implement, listed, ran, ready, sourceless, usual, with_contact,
};
use crate::model::Connection;
use crate::model::workspaces::testing::{project, project_id};
use crate::state::app::{AppState, Feed};
use crate::state::environments::Slot;
use crate::ui::snapshots::environments::settings::env;
use crate::ui::snapshots::surface::Surface;

/// The list of Project `n`.
fn of(n: u128, list: AutomationList) -> AutomationList {
    AutomationList {
        project: project_id(n),
        ..list
    }
}

/// studio (Environment 2) holding three more repositories beside `website`.
fn more(app: &mut AppState) {
    let api = of(
        201,
        sourceless(vec![ready(
            "implement",
            On,
            vec![PickupNotice::NotConnected {
                tracker: IssueSource::Linear,
            }],
        )]),
    );
    let docs = of(
        301,
        listed(vec![ran(audit(Failing), RunOutcome::Failed, None)]),
    );
    let design = of(401, listed(vec![audit(Off)]));
    for (n, name, list) in [
        (201, "api", api),
        (301, "docs", docs),
        (401, "design-system", design),
    ] {
        let mut info = project(n, name);
        info.origin = Some(format!("github.com/acme/{name}"));
        app.fold_into(
            Slot::Other(0),
            Feed::Event(WorkspacesEvent::ProjectChanged(info)),
        );
        app.fold_into(
            Slot::Other(0),
            Feed::Event(WorkspacesEvent::AutomationsChanged(list)),
        );
    }
}

/// `website` with two issues at work, as [`usual`] has it.
fn busy(place: Place) -> Place {
    Place {
        list: Some(AutomationList {
            active_pickups: 2,
            ..listed(vec![audit(Off), implement()])
        }),
        ..place
    }
}

/// You → Automations over `place`, with `more` repositories when asked and
/// every Machine's answer taken when `answered`.
fn page(
    place: &Place,
    extra: bool,
    answered: bool,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let (view, app) = place.you(chrome, window, cx);
    app.update(cx, |app, cx| {
        if extra {
            more(app);
        }
        if answered {
            for n in 1..=3 {
                app.take_automation_overview(env(n), None, Vec::new(), cx);
            }
        }
        cx.notify();
    });
    view
}

/// The scenes of the Repositories list.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![
        Surface::both(
            "you-automations-repositories",
            |c, w, cx| page(&busy(usual()), true, true, c, w, cx),
            None,
        ),
        Surface::both(
            "you-automations-unreachable",
            |c, w, cx| {
                let place = busy(with_contact(2, Connection::Unreachable));
                let mut place = place;
                place.machines[2].contact = Connection::Unreachable;
                page(&place, true, true, c, w, cx)
            },
            None,
        ),
        Surface::both(
            "you-automations-nothing",
            |c, w, cx| {
                let place = Place {
                    list: Some(listed(Vec::new())),
                    ..usual()
                };
                page(&place, false, true, c, w, cx)
            },
            None,
        ),
        Surface::both(
            "you-automations-loading",
            |c, w, cx| {
                let place = Place {
                    list: None,
                    ..usual()
                };
                page(&place, false, false, c, w, cx)
            },
            None,
        ),
    ]
}
