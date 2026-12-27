//! A Fleet of named Machines for the automations Machine's scenes: who is
//! selected and still stopping, how each answers, and what each declares.

use std::collections::BTreeMap;

use ensemblr_client::{
    AutomationHost, AutomationList, AutomationView, MachineRef, PickupNotice, PickupStatus,
    Stopping, WorkspacesEvent,
};
use ensemblr_core::AutomationName;
use ensemblr_core::automation::declaration::Action;
use ensemblr_core::automation::interval::Span;
use ensemblr_core::automation::pickup::{PickupLimit, PickupScope};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::fleet::automations::{Held, Pick};
use ensemblr_core::integrations::IssueSource;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::super::environments::settings::{env, status};
use super::super::fleet_scenes::{fleet_entry, key, member, own, view};
use super::super::repo_settings::{PROJECT, on_workspace, opened};
use crate::model::Connection;
use crate::model::View;
use crate::model::settings::{Pane, Route};
use crate::model::workspaces::testing::{project, project_id};
use crate::state::app::{AppState, Feed};
use crate::state::environments::{EnvironmentConn, Slot};
use crate::state::repo_settings::Merge;
use crate::ui::snapshots::fixtures::crowded;

const ORIGIN: &str = "github.com/acme/website";

/// The Project of the SSH-only Machine's clone.
const RENTED_PROJECT: u128 = 190;

pub(super) const LONG_REPOSITORIES: [&str; 12] = [
    "acme/website",
    "acme/documentation-and-developer-portal",
    "acme/api",
    "acme/tools",
    "acme/mobile",
    "acme/infrastructure-as-code",
    "acme/billing",
    "acme/design-system",
    "acme/data-pipeline",
    "acme/support",
    "acme/analytics",
    "acme/installer",
];

/// One Machine of the scene.
#[derive(Clone)]
struct Member {
    name: &'static str,
    contact: Connection,
    has_repository: bool,
    limit: Option<u8>,
    asking: bool,
    automations: Vec<AutomationView>,
}

/// The scene's Fleet: Machines 1 (this one), 2, 3 and so on.
pub(super) struct Fleet {
    members: Vec<Member>,
    selected: Option<u8>,
    stopping: Vec<u8>,
    /// The members that don't let the selected Machine in.
    turned_away_by: Vec<u8>,
    joined: bool,
    needs_selection: bool,
    rented: bool,
}

/// The name `text` as an automation's.
#[expect(clippy::expect_used, reason = "a fixture spells its values right")]
pub(super) fn named(text: &str) -> AutomationName {
    AutomationName::new(text).expect("a valid automation name")
}

/// An automation called `name` doing `action` every `every`.
#[expect(clippy::expect_used, reason = "a fixture spells its values right")]
fn automation(name: &str, action: Action, every: &str, state: AutomationState) -> AutomationView {
    AutomationView {
        name: named(name),
        action,
        every: Span::parse_every(every).expect("a valid interval"),
        state,
        enabled_at: None,
        last_fired_at: None,
        next_due_at: None,
        latest: None,
        pickup: None,
    }
}

/// A command automation.
#[expect(clippy::expect_used, reason = "a fixture spells its values right")]
fn command(name: &str, command: &str, every: &str, state: AutomationState) -> AutomationView {
    let action = Action::Command {
        command: command.to_owned(),
        timeout: Span::parse("1h").expect("a valid timeout"),
    };
    automation(name, action, every, state)
}

/// The test-sweep command automation, every 15 minutes, in `state`.
pub(super) fn sweep(state: AutomationState) -> AutomationView {
    command(
        "test-sweep",
        "nix develop -c cargo nextest run --workspace --no-fail-fast",
        "15m",
        state,
    )
}

/// The audit command automation, every 24 hours, switched off.
pub(super) fn audit() -> AutomationView {
    command(
        "audit",
        "nix develop -c cargo deny check advisories",
        "24h",
        AutomationState::Off,
    )
}

/// A pickup of `marker` running `prompt`, with `notices`.
fn pickup_of(
    marker: &str,
    prompt: &str,
    state: AutomationState,
    notices: Vec<PickupNotice>,
) -> AutomationView {
    let action = Action::Pickup {
        issues: marker.to_owned(),
        prompt: prompt.to_owned(),
        max_active: PickupLimit::DEFAULT,
        batch: false,
    };
    AutomationView {
        pickup: Some(PickupStatus {
            scope: PickupScope::default(),
            limit: PickupLimit::DEFAULT,
            notices,
        }),
        ..automation("implement", action, "15m", state)
    }
}

/// A pickup called `implement` on the "Ready for agent" marker, in `state`, showing `notices`.
pub(super) fn pickup(state: AutomationState, notices: Vec<PickupNotice>) -> AutomationView {
    pickup_of(
        "Ready for agent",
        "/ensemblr-factory:maintain implement",
        state,
        notices,
    )
}

/// A pickup with a 60-character marker and a 40-line prompt.
pub(super) fn long_pickup() -> AutomationView {
    let prompt: Vec<String> = (1..=40)
        .map(|n| format!("{n}. Read the issue, write the failing test, then fix the cause."))
        .collect();
    pickup_of(
        "Ready for an agent to implement, review and verify it again",
        &prompt.join("\n"),
        AutomationState::On,
        Vec::new(),
    )
}

/// The notices of a Machine signed in to neither Linear nor GitHub.
pub(super) fn signed_out() -> Vec<PickupNotice> {
    [IssueSource::Linear, IssueSource::Github]
        .into_iter()
        .map(|tracker| PickupNotice::NotConnected { tracker })
        .collect()
}

/// A list of `automations`.
pub(super) fn list_of(automations: Vec<AutomationView>) -> AutomationList {
    AutomationList {
        project: project_id(PROJECT),
        automations,
        busy: false,
        fetch_error: None,
        active_pickups: 0,
        links: Vec::new(),
        links_shown: [0; 32],
        repository: None,
    }
}

impl Member {
    /// A reachable Machine called `name`, with a repository, no limit and no automations.
    fn new(name: &'static str) -> Self {
        Self {
            name,
            contact: Connection::Ready,
            has_repository: true,
            limit: None,
            asking: false,
            automations: Vec::new(),
        }
    }
}

impl Fleet {
    /// The scene's Fleet of three Machines, joined, with none selected.
    pub(super) fn new() -> Self {
        Self {
            members: ["ci-mac", "studio", "build-box"]
                .into_iter()
                .map(Member::new)
                .collect(),
            selected: None,
            stopping: Vec::new(),
            turned_away_by: Vec::new(),
            joined: true,
            needs_selection: false,
            rented: false,
        }
    }

    /// Has Machine `n` not let the selected one in, and returns the Fleet.
    pub(super) fn turned_away_by(mut self, n: u8) -> Self {
        self.turned_away_by.push(n);
        self
    }

    /// Applies `edit` to Machine `n`, counted from 1, and returns the Fleet; a number past the end changes nothing.
    fn with(mut self, n: u8, edit: impl FnOnce(&mut Member)) -> Self {
        if let Some(member) = self.members.get_mut(usize::from(n) - 1) {
            edit(member);
        }
        self
    }

    /// Selects Machine `n`, counted from 1, and returns the Fleet.
    pub(super) fn selected(self, n: u8) -> Self {
        Self {
            selected: Some(n),
            ..self
        }
    }

    /// Adds Machine `n` to the Machines being stopped, and returns the Fleet.
    pub(super) fn stopping(mut self, n: u8) -> Self {
        self.stopping.push(n);
        self
    }

    /// Takes the Fleet out of joined, so this Machine is not in a Fleet, and returns it.
    pub(super) fn not_joined(self) -> Self {
        Self {
            joined: false,
            ..self
        }
    }

    /// Marks the Fleet as needing a Machine to be picked, and returns it.
    pub(super) fn needs_selection(self) -> Self {
        Self {
            needs_selection: true,
            ..self
        }
    }

    /// With a Machine reached over SSH only, whose pane the scene shows.
    pub(super) fn rented(self) -> Self {
        Self {
            rented: true,
            ..self
        }
    }

    /// Sets how Machine `n` answers, and returns the Fleet.
    pub(super) fn contact(self, n: u8, contact: Connection) -> Self {
        self.with(n, |member| member.contact = contact)
    }

    /// Gives Machine `n` no clone of the repository, and returns the Fleet.
    pub(super) fn without_repository(self, n: u8) -> Self {
        self.with(n, |member| member.has_repository = false)
    }

    /// Sets Machine `n`'s pickup limit to `limit`, and returns the Fleet.
    pub(super) fn limit(self, n: u8, limit: u8) -> Self {
        self.with(n, |member| member.limit = Some(limit))
    }

    /// Marks Machine `n` as asking, which holds its automations unasked, and returns the Fleet.
    pub(super) fn asking(self, n: u8) -> Self {
        self.with(n, |member| member.asking = true)
    }

    /// Sets the automations Machine `n` lists, and returns the Fleet.
    pub(super) fn list(self, n: u8, automations: Vec<AutomationView>) -> Self {
        self.with(n, |member| member.automations = automations)
    }

    /// The `MachineRef` of Machine `n`: its key, environment and name.
    fn reference(&self, n: u8) -> MachineRef {
        MachineRef {
            key: key(n),
            environment: env(u128::from(n)),
            name: self
                .members
                .get(usize::from(n) - 1)
                .map_or_else(String::new, |member| member.name.to_owned()),
        }
    }

    /// The `AutomationHost` Machine `n` reports, given its `member`: the Fleet's selection and what it holds back.
    fn host(&self, n: u8, member: &Member) -> AutomationHost {
        let selected = self.selected.map(|n| self.reference(n));
        let held = match self.selected {
            _ if member.asking => Some(Held::Unasked),
            None if self.joined => Some(Held::NoSelection),
            Some(chosen) if chosen != n => Some(Held::Elsewhere {
                machine: key(chosen),
            }),
            Some(_) if !self.stopping.is_empty() => Some(Held::WaitingFor {
                machines: self.stopping.iter().map(|n| key(*n)).collect(),
            }),
            _ => None,
        };
        let turned_away: Vec<MachineRef> = if self.selected == Some(n) {
            self.turned_away_by
                .iter()
                .map(|n| self.reference(*n))
                .collect()
        } else {
            Vec::new()
        };
        let held = if turned_away.is_empty() {
            held
        } else {
            Some(Held::TurnedAway {
                machines: turned_away.iter().map(|machine| machine.key).collect(),
            })
        };
        AutomationHost {
            environment: env(u128::from(n)),
            fleet: self.joined,
            selected,
            stopping: self
                .stopping
                .iter()
                .map(|n| Stopping {
                    machine: self.reference(*n),
                    pick: Pick {
                        revision: 1,
                        by: key(1),
                    },
                })
                .collect(),
            held,
            turned_away,
            limit: member.limit.and_then(PickupLimit::new),
            needs_selection: self.needs_selection,
        }
    }

    /// The members past this Machine, as the app's entries.
    fn entries(&self) -> Vec<EnvironmentConn> {
        let mut entries: Vec<EnvironmentConn> = (2..)
            .zip(self.members.iter().skip(1))
            .map(|(n, member)| {
                let mut entry = fleet_entry(n, member.name, member.contact, false);
                entry.status = Some(status(env(u128::from(n)), member.name, "0.3.0", &[]));
                entry
            })
            .collect();
        if self.rented {
            let mut rented = EnvironmentConn::saved(
                env(9),
                "rented".to_owned(),
                crate::model::environment::Reach::Ssh(
                    ensemblr_client::SshTarget {
                        host: "rented.example.com".to_owned(),
                        user: None,
                        port: None,
                        identity: None,
                    },
                    None,
                ),
            );
            rented.connection = Connection::Ready;
            entries.push(rented);
        }
        entries
    }

    /// The app's state: its entries, the Fleet's list, and what each Machine
    /// pushed.
    pub(super) fn build(&self) -> AppState {
        let mut fleet = view(self.joined, ensemblr_client::ListenSetting::default(), None);
        if self.joined {
            fleet.list.members = (1..)
                .zip(&self.members)
                .map(|(n, held)| member(n, held.name, 1, &["192.168.1.20"], &[]))
                .map(|held| (held.key, held))
                .collect::<BTreeMap<_, _>>();
        }
        let mut app = crowded()
            .with_environments(Some(own()), self.entries())
            .with_fleet(fleet);
        if let Some(mut info) = app.store().project(project_id(PROJECT)).cloned() {
            info.origin = Some(ORIGIN.to_owned());
            app.fold(Feed::Event(WorkspacesEvent::ProjectChanged(info)));
        }
        for (at, held) in self.members.iter().enumerate() {
            let n = u8::try_from(at + 1).unwrap_or(u8::MAX);
            let slot = match at {
                0 => Slot::Own,
                at => Slot::Other(at - 1),
            };
            let clone = match at {
                0 => project_id(PROJECT),
                _ => project_id(100 + u128::from(n)),
            };
            if at > 0 && held.has_repository {
                let mut info = project(100 + u128::from(n), "website");
                info.origin = Some(ORIGIN.to_owned());
                app.fold_into(slot, Feed::Event(WorkspacesEvent::ProjectChanged(info)));
            }
            let host = Box::new(self.host(n, held));
            app.fold_into(
                slot,
                Feed::Event(WorkspacesEvent::AutomationHostChanged(host)),
            );
            if !held.automations.is_empty() {
                let list = AutomationList {
                    project: clone,
                    ..list_of(held.automations.clone())
                };
                app.fold_into(slot, Feed::Event(WorkspacesEvent::AutomationsChanged(list)));
            }
        }
        if self.rented {
            self.add_rented(&mut app);
        }
        app
    }

    /// Folds the SSH-only Machine's clone, host and list into `app`, in its own slot.
    fn add_rented(&self, app: &mut AppState) {
        let slot = Slot::Other(self.members.len() - 1);
        let mut info = project(RENTED_PROJECT, "website");
        info.origin = Some(ORIGIN.to_owned());
        app.fold_into(slot, Feed::Event(WorkspacesEvent::ProjectChanged(info)));
        let host = AutomationHost {
            environment: env(9),
            fleet: false,
            selected: None,
            stopping: Vec::new(),
            held: None,
            turned_away: Vec::new(),
            limit: None,
            needs_selection: false,
        };
        app.fold_into(
            slot,
            Feed::Event(WorkspacesEvent::AutomationHostChanged(Box::new(host))),
        );
        let list = AutomationList {
            project: project_id(RENTED_PROJECT),
            ..list_of(vec![sweep(AutomationState::On)])
        };
        app.fold_into(slot, Feed::Event(WorkspacesEvent::AutomationsChanged(list)));
    }

    /// Repository → Scripts over the Fleet.
    pub(super) fn scripts(self, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
        let shown = self.rented.then(|| Route {
            pane: Pane::RepoScripts,
            project: Some(project_id(RENTED_PROJECT)),
        });
        let app = self.build();
        let (main, app) = opened(
            None,
            Pane::RepoScripts,
            app,
            on_workspace(),
            Merge::Idle,
            chrome,
            window,
            cx,
        );
        if let Some(route) = shown {
            app.update(cx, |app, cx| app.show(View::Settings(route), cx));
        }
        main
    }
}

/// Eight Machines with long names.
pub(super) fn long_fleet() -> Fleet {
    let names = [
        "Philippa's MacBook Pro, the one that travels",
        "studio-mac-mini-under-the-desk-upstairs",
        "build-box-in-the-basement-rack-unit-four",
        "linux-workstation-with-the-big-graphics-card",
        "conference-room-mini-that-never-sleeps",
        "old-laptop-kept-for-regression-checks",
        "the-new-machine-nobody-has-named-yet",
        "home-server-with-twelve-terabytes-of-disk",
    ];
    let mut fleet = Fleet::new();
    fleet.members = names.into_iter().map(Member::new).collect();
    fleet
        .selected(2)
        .limit(2, 10)
        .contact(5, Connection::Unreachable)
        .contact(6, Connection::Incompatible)
        .contact(7, Connection::Connecting)
        .list(
            2,
            vec![
                AutomationView {
                    name: named("implement-long"),
                    ..long_pickup()
                },
                pickup(AutomationState::On, signed_out()),
                sweep(AutomationState::On),
            ],
        )
}
