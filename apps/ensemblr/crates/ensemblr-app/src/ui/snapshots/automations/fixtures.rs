//! What the automations scenes show: a Fleet of made-up Machines, the
//! repository `website` on them, and what the Machine that runs its
//! automations says of each one.

mod runs;

use runs::full;
pub(super) use runs::{checks, history, nothing, ran};

use std::collections::{BTreeMap, BTreeSet};

use ensemblr_client::settings::{RepoFile, RepoSettingsView};
use ensemblr_client::{
    AutomationHost, AutomationList, AutomationView, GiveUpScope, MachineGiveUp, MachineRef,
    PickupNotice, PickupRepository, RepositoryHost, RunOutcome, SessionState, SessionSummary,
    Stopping, WorkspaceSummary, WorkspacesEvent,
};
use ensemblr_core::automation::declaration::Automation;
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::fleet::automations::{Duties, Duty, Held, Pick, TakesFrom};
use ensemblr_core::forge::{Forge, ForgeCapabilities};
use ensemblr_core::integrations::{LinkKind, LinkTracker};
use ensemblr_core::{AutomationRef, AutomationRunId, HarnessId, Lifecycle, SessionId};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Entity, Window};

use super::super::environments::settings::{env, on_pane, status};
use super::super::fleet_scenes::{fleet_entry, key, member, own, view as fleet_view};
use super::super::repo_settings::{PROJECT, on_workspace, opened};
use crate::model::automations::OpenLog;
use crate::model::automations::rows::block;
use crate::model::automations::testing::{command, declared, link, list, name, picked, pickup};
use crate::model::pickup_choices::testing::{container, read, table};
use crate::model::pickup_choices::{Labels, Sources};
use crate::model::settings::{Pane, Route};
use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
use crate::model::{Connection, View};
use crate::state::app::{AppState, Feed};
use crate::state::automations::{Fixture as AutomationsFixture, RunsList};
use crate::state::environments::{EnvironmentConn, Slot};
use crate::state::pickup_choices::Fixture as Choices;
use crate::state::repo_settings::Merge;

/// The repository, as its remote and the forge name it.
const REPOSITORY: &str = "github.com/acme/website";

/// The other repository of the scenes that show two.
pub(super) const API: &str = "github.com/acme/api";

/// The clone of `api` on this Machine.
pub(super) const API_PROJECT: u128 = 200;

/// The Workspace whose file the page reads, which `on_workspace` names.
const WRITES: u128 = 6;

/// The Workspaces runs started: two live ones and one archived since.
const STARTED: u128 = 7;
const ALSO_STARTED: u128 = 8;
const ARCHIVED: u128 = 9;

/// The clone on the Machine outside the Fleet.
const OUTSIDE: u128 = 190;

/// One minute, in milliseconds.
pub(super) const MINUTE: i64 = 60_000;

/// One Machine of a scene.
#[derive(Clone)]
pub(super) struct Machine {
    pub(super) name: &'static str,
    pub(super) contact: Connection,
    pub(super) limit: Option<u8>,
}

/// What one scene shows. Machines count from 1, which is this one.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a fact of its own a scene turns over"
)]
#[derive(Clone)]
pub(super) struct Place {
    pub(super) machines: Vec<Machine>,
    /// Whether this Machine is in a Fleet.
    pub(super) joined: bool,
    pub(super) selected: Option<u8>,
    pub(super) stopping: Vec<u8>,
    /// The members that don't let the selected Machine in.
    pub(super) turned_away_by: Vec<u8>,
    /// The selected Machine still asks the Fleet.
    pub(super) asking: bool,
    /// A hold reported by the selected Machine instead of its usual state.
    pub(super) held: Option<Held>,
    /// The selected Machine has the repository.
    pub(super) cloned: bool,
    /// The Machines without a clone of the repository, whoever runs it.
    pub(super) uncloned: Vec<u8>,
    /// The repository's `origin` is missing, so it has no choice of its own.
    pub(super) no_remote: bool,
    /// The repository has a Machine of its own.
    pub(super) own: Option<u8>,
    /// The Machine it had of its own left the Fleet.
    pub(super) own_left: bool,
    /// `api`, another repository, has a Machine of its own.
    pub(super) api: Option<u8>,
    /// `website` and `api` take the Linear team Web, on two Machines.
    pub(super) shares: bool,
    /// The Machines the repository waits for because of `api`'s work there.
    pub(super) waits_for_api: Vec<u8>,
    /// The page is that of a Machine outside the Fleet.
    pub(super) outside: bool,
    /// What the Machine that runs them says; `None` before it did.
    pub(super) list: Option<AutomationList>,
    /// What the Workspace's file declares in place of the merged block, or
    /// `None` where it removes that.
    pub(super) pending: Vec<(&'static str, Option<Automation>)>,
    pub(super) file: RepoFile,
    /// The repository has a live Workspace.
    pub(super) live: bool,
    /// The Sessions its pickups have at work.
    pub(super) at_work: u32,
    pub(super) log: Option<OpenLog>,
    /// The runs the dialog lists.
    pub(super) runs: Option<RunsList>,
}

impl Machine {
    /// The Machine `name`, which answers.
    pub(super) const fn new(name: &'static str) -> Self {
        Self {
            name,
            contact: Connection::Ready,
            limit: None,
        }
    }
}

/// studio chosen of three Machines, with one pickup that works and one command
/// that is off.
pub(super) fn usual() -> Place {
    Place {
        machines: ["ci-mac", "studio", "build-box"].map(Machine::new).to_vec(),
        joined: true,
        selected: Some(2),
        stopping: Vec::new(),
        turned_away_by: Vec::new(),
        asking: false,
        held: None,
        cloned: true,
        uncloned: Vec::new(),
        no_remote: false,
        own: None,
        own_left: false,
        api: None,
        shares: false,
        waits_for_api: Vec::new(),
        outside: false,
        list: Some(listed(vec![audit(AutomationState::Off), implement()])),
        pending: Vec::new(),
        file: RepoFile::Parsed,
        live: true,
        at_work: 1,
        log: None,
        runs: None,
    }
}

/// [`usual`] with `automations` in place of its own.
pub(super) fn showing(automations: Vec<AutomationView>) -> Place {
    Place {
        list: Some(listed(automations)),
        ..usual()
    }
}

/// [`usual`] with Machine `n` standing as `contact`.
pub(super) fn with_contact(n: usize, contact: Connection) -> Place {
    let mut place = usual();
    place.machines[n - 1].contact = contact;
    place
}

/// The list of `automations`, over one Linear project and the repository.
pub(in crate::ui::snapshots) fn listed(automations: Vec<AutomationView>) -> AutomationList {
    AutomationList {
        links: vec![picked(
            LinkTracker::Linear,
            vec![link(LinkKind::Project, "Website relaunch", &[])],
        )],
        repository: Some(PickupRepository::Read {
            name: Some(REPOSITORY.to_owned()),
        }),
        ..list(automations, false)
    }
}

/// The list of `automations` with no link and no forge repository.
pub(super) fn sourceless(automations: Vec<AutomationView>) -> AutomationList {
    AutomationList {
        links: Vec::new(),
        repository: Some(PickupRepository::Read { name: None }),
        ..listed(automations)
    }
}

/// The pickup `explore`, which takes issues marked for triage.
pub(super) fn explore(state: AutomationState, notices: Vec<PickupNotice>) -> AutomationView {
    let block = pickup("Needs triage", "/factory:maintain explore", "1h");
    let mut shown = declared("explore", &block, state);
    if let Some(pickup) = &mut shown.pickup {
        pickup.notices = notices;
    }
    shown
}

/// The pickup `text` in `state` with `notices`.
pub(in crate::ui::snapshots) fn ready(
    text: &str,
    state: AutomationState,
    notices: Vec<PickupNotice>,
) -> AutomationView {
    let block = pickup("Ready for agent", "/factory:maintain implement", "15m");
    let mut shown = declared(text, &block, state);
    if let Some(pickup) = &mut shown.pickup {
        pickup.notices = notices;
    }
    shown
}

/// The pickup `implement`, on, which started two issues four minutes ago.
pub(super) fn implement() -> AutomationView {
    ran(
        ready("implement", AutomationState::On, Vec::new()),
        RunOutcome::Succeeded,
        Some(full()),
    )
}

/// The command `audit` in `state`.
pub(super) fn audit(state: AutomationState) -> AutomationView {
    declared(
        "audit",
        &command("cargo deny check advisories", "24h"),
        state,
    )
}

/// The statuses and labels the marker's menu offers.
fn sources() -> Sources {
    Sources {
        linear: read(vec![table(
            "Acme",
            vec![container(
                "team-web",
                "WEB",
                "Website",
                &["Backlog", "Todo", "Ready for agent"],
            )],
            &[("Website relaunch", "Website relaunch")],
        )]),
        forge: Some((
            Forge::Github,
            Labels::Read {
                names: ["bug", "ready-for-agent", "needs-review"]
                    .map(str::to_owned)
                    .to_vec(),
                truncated: false,
            },
        )),
        ..Sources::default()
    }
}

/// The Workspaces of the repository's clone `n` that runs started.
fn started_in(n: u128) -> Vec<WorkspaceSummary> {
    let mut archived = workspace(ARCHIVED, n, "quiet-lynx");
    archived.lifecycle = Lifecycle::Archived;
    vec![
        workspace(STARTED, n, "calm-heron"),
        workspace(ALSO_STARTED, n, "brisk-falcon"),
        archived,
    ]
}

/// The `n`th Session at work that a pickup of clone `clone` started.
fn at_work(n: u32, clone: u128) -> SessionSummary {
    let place = if n == 0 { STARTED } else { ALSO_STARTED };
    let mut session = SessionSummary::new(
        SessionId::from_uuid(uuid::Uuid::from_u128(u128::from(n) + 1)),
        workspace_id(place),
        HarnessId::ClaudeCode,
        None,
        SessionState::Running,
    );
    session.started_by_automation = Some(AutomationRef {
        project: project_id(clone),
        automation: name("implement"),
        run: AutomationRunId::from_uuid(uuid::Uuid::from_u128(1)),
        pickup: true,
    });
    session
}

/// The repository as the clone `n`.
fn clone(n: u128) -> ensemblr_client::ProjectInfo {
    let mut info = project(n, "website");
    info.origin = Some(REPOSITORY.to_owned());
    info.forge = Some(ensemblr_client::ForgeInfo {
        forge: Forge::Github,
        host: "github.com".to_owned(),
        path: "acme/website".to_owned(),
        web_url: format!("https://{REPOSITORY}"),
        capabilities: ForgeCapabilities::default(),
    });
    info
}

/// The pick the scenes' Fleet made.
fn scene_pick() -> Pick {
    Pick {
        revision: 1,
        by: key(1),
    }
}

impl Place {
    /// Machine `n` as the Fleet names it.
    fn reference(&self, n: u8) -> MachineRef {
        MachineRef {
            key: key(n),
            environment: env(u128::from(n)),
            name: self.machines[usize::from(n) - 1].name.to_owned(),
        }
    }

    /// The Machine the repository runs on: its own, else the default.
    fn chosen(&self) -> Option<u8> {
        self.own.or(self.selected.filter(|_| !self.own_left))
    }

    /// The Machine whose list the page shows.
    fn runner(&self) -> u8 {
        match self.chosen() {
            Some(n) if self.joined && self.cloned && !self.uncloned.contains(&n) => n,
            _ => 1,
        }
    }

    /// The team both repositories take.
    pub(super) fn shared_team() -> TakesFrom {
        TakesFrom::LinearTeam {
            organization: "acme".to_owned(),
            id: "web".to_owned(),
            name: "Web".to_owned(),
        }
    }

    /// The repository's row in what Machine `n` says, when it has a choice of
    /// its own or shares issues.
    fn rows(&self, n: u8) -> Vec<RepositoryHost> {
        let entry = |repository: &str, machine: u8, follows: bool, held, stopping| RepositoryHost {
            repository: repository.to_owned(),
            selected: Some(self.reference(machine)),
            follows,
            stopping,
            held,
        };
        let waited = |machines: &[u8]| {
            machines
                .iter()
                .map(|n| Stopping {
                    machine: self.reference(*n),
                    pick: scene_pick(),
                })
                .collect::<Vec<_>>()
        };
        let mut rows = Vec::new();
        if let Some(chosen) = self.chosen().filter(|_| self.joined)
            && (self.own.is_some() || self.shares || !self.waits_for_api.is_empty())
        {
            let held = if self.shares && chosen == n {
                self.api.map(|api| Held::SharedIssues {
                    repository: API.to_owned(),
                    machine: key(api),
                    from: Box::new(Self::shared_team()),
                })
            } else if !self.waits_for_api.is_empty() && chosen == n {
                Some(Held::WaitingFor {
                    machines: self.waits_for_api.iter().map(|n| key(*n)).collect(),
                })
            } else {
                self.held_for(chosen, n)
            };
            let stopping = waited(if self.waits_for_api.is_empty() {
                &self.stopping
            } else {
                &self.waits_for_api
            });
            rows.push(entry(
                REPOSITORY,
                chosen,
                self.own.is_none(),
                held,
                stopping,
            ));
        }
        if self.own_left {
            rows.push(RepositoryHost {
                repository: REPOSITORY.to_owned(),
                selected: None,
                follows: false,
                stopping: Vec::new(),
                held: Some(Held::NoSelection),
            });
        }
        if let Some(api) = self.api.filter(|_| self.joined) {
            rows.push(entry(API, api, false, None, Vec::new()));
        }
        rows
    }

    /// The repository's clone on Machine `n`.
    fn clone_on(n: u8) -> u128 {
        if n == 1 { PROJECT } else { 100 + u128::from(n) }
    }

    /// What holds Machine `n` back.
    fn held(&self, n: u8) -> Option<Held> {
        self.selected.map_or_else(
            || self.joined.then_some(Held::NoSelection),
            |chosen| self.held_for(chosen, n),
        )
    }

    /// What holds Machine `n` back from what `chosen` runs.
    fn held_for(&self, chosen: u8, n: u8) -> Option<Held> {
        let keys = |machines: &[u8]| machines.iter().map(|n| key(*n)).collect();
        match Some(chosen) {
            _ if !self.joined => None,
            None => Some(Held::NoSelection),
            Some(chosen) if chosen != n => Some(Held::Elsewhere {
                machine: key(chosen),
            }),
            Some(_) if self.asking => Some(Held::Unasked),
            Some(_) if !self.turned_away_by.is_empty() => Some(Held::TurnedAway {
                machines: keys(&self.turned_away_by),
            }),
            Some(_) if !self.stopping.is_empty() => Some(Held::WaitingFor {
                machines: keys(&self.stopping),
            }),
            Some(_) => self.held.clone(),
        }
    }

    /// What Machine `n` says of who runs automations.
    fn host(&self, n: u8) -> AutomationHost {
        let turned_away = if self.selected == Some(n) {
            &self.turned_away_by[..]
        } else {
            &[]
        };
        AutomationHost {
            repositories: self.rows(n),
            give_up: self.give_up(),
            environment: env(u128::from(n)),
            fleet: self.joined,
            selected: self.selected.map(|n| self.reference(n)),
            stopping: self
                .stopping
                .iter()
                .map(|n| Stopping {
                    machine: self.reference(*n),
                    pick: scene_pick(),
                })
                .collect(),
            held: self.held(n),
            turned_away: turned_away.iter().map(|n| self.reference(*n)).collect(),
            limit: self.machines[usize::from(n) - 1]
                .limit
                .and_then(PickupLimit::new),
            needs_selection: self.joined && self.selected.is_none(),
        }
    }

    /// The confirmation sets of the Machines the Fleet waits for, each for the
    /// default, or for `api` alone.
    fn give_up(&self) -> Vec<MachineGiveUp> {
        let set = |n: u8, repository: Option<&str>| MachineGiveUp {
            machine: self.reference(n),
            scopes: vec![GiveUpScope {
                repository: repository.map(str::to_owned),
                stopping: scene_pick(),
                newest: scene_pick(),
            }],
        };
        let own = self.own.map(|_| REPOSITORY);
        self.stopping
            .iter()
            .map(|n| set(*n, own))
            .chain(self.waits_for_api.iter().map(|n| set(*n, Some(API))))
            .collect()
    }

    /// The other Machines' connections, the one outside the Fleet last.
    fn entries(&self) -> Vec<EnvironmentConn> {
        let mut entries: Vec<EnvironmentConn> = (2..)
            .zip(self.machines.iter().skip(1))
            .map(|(n, machine)| {
                let mut entry = fleet_entry(n, machine.name, machine.contact, false);
                entry.status = Some(status(env(u128::from(n)), machine.name, "0.3.0", &[]));
                entry
            })
            .collect();
        if self.outside {
            let target = ensemblr_client::SshTarget {
                host: "rented.example.com".to_owned(),
                user: None,
                port: None,
                identity: None,
            };
            let reach = crate::model::environment::Reach::Ssh(target, None);
            let mut rented = EnvironmentConn::saved(env(9), "rented".to_owned(), reach);
            rented.connection = Connection::Ready;
            entries.push(rented);
        }
        entries
    }

    /// What the Machine in `slot` holds of the repository, as clone `n`: its
    /// Workspaces and, on the one that runs them, the automations.
    fn fold_clone(&self, app: &mut AppState, slot: Slot, n: u128, runs: bool) {
        let mut workspaces = Vec::new();
        let read = if self.outside { OUTSIDE } else { PROJECT };
        if n == read && self.live {
            workspaces.push(workspace(WRITES, n, "warm-otter"));
        }
        let mut sessions = Vec::new();
        if runs && self.live {
            workspaces.extend(started_in(n));
            sessions.extend((0..self.at_work).map(|at| at_work(at, n)));
        }
        let mut info = clone(n);
        if self.no_remote {
            info.origin = None;
        }
        let held = std::iter::once(WorkspacesEvent::ProjectChanged(info))
            .chain(
                workspaces
                    .into_iter()
                    .map(WorkspacesEvent::WorkspaceChanged),
            )
            .chain(std::iter::once(WorkspacesEvent::SessionsChanged(sessions)));
        for event in held {
            app.fold_into(slot, Feed::Event(event));
        }
        if let Some(list) = self.list.clone().filter(|_| runs) {
            let list = AutomationList {
                project: project_id(n),
                ..list
            };
            app.fold_into(slot, Feed::Event(WorkspacesEvent::AutomationsChanged(list)));
        }
    }

    /// The app over these Machines.
    pub(super) fn app(&self) -> AppState {
        let mut fleet = fleet_view(self.joined, ensemblr_client::ListenSetting::default(), None);
        if self.joined && self.shares {
            let sources =
                |repository: &str| (repository.to_owned(), BTreeSet::from([Self::shared_team()]));
            if let Some(n) = self.selected {
                let pair = BTreeMap::from([sources(REPOSITORY), sources(API)]);
                fleet.list.takes.insert(key(n), (1, pair));
                fleet.list.automations = Duties::from_iter([(
                    key(n),
                    Duty {
                        picked: scene_pick(),
                        stopped: None,
                    },
                )]);
            }
        }
        if self.joined {
            fleet.list.members = (1..)
                .zip(&self.machines)
                .map(|(n, held)| member(n, held.name, 1, &["192.168.1.20"], &[]))
                .map(|held| (held.key, held))
                .collect::<BTreeMap<_, _>>();
        }
        let others = if self.joined || self.outside {
            self.entries()
        } else {
            Vec::new()
        };
        let machines = if others.is_empty() {
            1
        } else {
            self.machines.len()
        };
        let mut app = AppState::offline()
            .with_environments(Some(own()), others)
            .with_fleet(fleet);
        for (at, n) in (0..machines).zip(1u8..) {
            let slot = at.checked_sub(1).map_or(Slot::Own, Slot::Other);
            let lacks = self.uncloned.contains(&n) || (!self.cloned && self.chosen() == Some(n));
            if n == 1 || !lacks {
                let runs = !self.outside && n == self.runner();
                self.fold_clone(&mut app, slot, Self::clone_on(n), runs);
            }
            if n == 1 && (self.api.is_some() || self.shares || !self.waits_for_api.is_empty()) {
                let mut api = project(API_PROJECT, "api");
                api.origin = Some(API.to_owned());
                app.fold_into(slot, Feed::Event(WorkspacesEvent::ProjectChanged(api)));
            }
            let host = WorkspacesEvent::AutomationHostChanged(Box::new(self.host(n)));
            app.fold_into(slot, Feed::Event(host));
        }
        if self.outside {
            let slot = Slot::Other(machines - 1);
            self.fold_clone(&mut app, slot, OUTSIDE, true);
            let alone = AutomationHost {
                repositories: Vec::new(),
                give_up: Vec::new(),
                environment: env(9),
                fleet: false,
                selected: None,
                stopping: Vec::new(),
                held: None,
                turned_away: Vec::new(),
                limit: None,
                needs_selection: false,
            };
            let host = WorkspacesEvent::AutomationHostChanged(Box::new(alone));
            app.fold_into(slot, Feed::Event(host));
        }
        app
    }

    /// The Workspace's file: what is merged, with the pending changes.
    fn settings(&self) -> RepoSettingsView {
        let merged = self.list.iter().flat_map(|list| &list.automations);
        let mut automations: BTreeMap<_, _> =
            merged.map(|shown| (shown.name, block(shown))).collect();
        for (text, change) in &self.pending {
            match change {
                Some(block) => automations.insert(name(text), block.clone()),
                None => automations.remove(&name(text)),
            };
        }
        let read = on_workspace();
        RepoSettingsView {
            workspace: read.workspace.filter(|_| self.live),
            automations,
            file: self.file,
            ..read
        }
    }

    /// Repository → Automations over these Machines.
    pub(super) fn page(self, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
        let forge = self
            .list
            .as_ref()
            .is_none_or(|list| list.repository_name().is_some());
        let mut offered = sources();
        offered.forge = offered.forge.filter(|_| forge);
        cx.set_global(Choices(offered));
        let (view, app) = opened(
            AutomationsFixture {
                log: self.log.clone(),
                runs: self.runs.clone(),
            },
            Pane::RepoAutomations,
            self.app(),
            self.settings(),
            Merge::Idle,
            chrome,
            window,
            cx,
        );
        if self.outside {
            let route = Route {
                pane: Pane::RepoAutomations,
                project: Some(project_id(OUTSIDE)),
                env: None,
            };
            app.update(cx, |app, cx| app.show(View::Settings(route), cx));
        }
        view
    }

    /// You → Automations over these Machines.
    pub(super) fn you(
        &self,
        chrome: Chrome,
        window: &mut Window,
        cx: &mut App,
    ) -> (AnyView, Entity<AppState>) {
        on_pane(self.app(), Pane::Automations, chrome, window, cx)
    }
}

/// Eight Machines with long names, three of which don't answer, and the
/// second chosen.
pub(super) fn crowd() -> Place {
    let mut machines = [
        "Ada's MacBook Pro, the one that travels",
        "studio-mac-mini-under-the-desk-upstairs",
        "build-box-in-the-basement-rack-unit-four",
        "linux-workstation-with-the-big-graphics-card",
        "conference-room-mini-that-never-sleeps",
        "old-laptop-kept-for-regression-checks",
        "the-new-machine-nobody-has-named-yet",
        "home-server-with-twelve-terabytes-of-disk",
    ]
    .map(Machine::new)
    .to_vec();
    machines[1].limit = Some(10);
    machines[4].contact = Connection::Unreachable;
    machines[5].contact = Connection::Incompatible;
    machines[6].contact = Connection::Connecting;
    Place {
        machines,
        ..usual()
    }
}
