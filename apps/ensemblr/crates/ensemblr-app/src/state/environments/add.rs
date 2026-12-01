//! Adding, editing, removing and reconnecting Environments (phase 19 §8.1):
//! the Add dialog's form as plain data, the dial it makes, and what the app
//! does with a saved entry. An entry is saved only after one successful
//! connection, so every saved entry has its daemon's id.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_client::{
    Askpass, Client, ClientError, DaemonStatus, Dial, DialError, FallbackDial, FleetDial, Older,
    SshDial, SshTarget, WebHost, ssh_control_dir,
};
use ensemblr_core::EnvironmentId;
use ensemblr_runtime::Io;
use gpui::{Context, Entity, Task};

use super::Slot;
use super::askpass::{self, Broker, Context as AskContext};
use crate::model::Connection;
use crate::model::environment::{Reach, SavedEnvironment};
use crate::model::fleet::{DialOrder, dial_order};
use crate::state::app::AppState;
use crate::state::fleet::with_member;
use crate::strings::environments as words;

/// What the user typed in the Add dialog.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct AddForm {
    /// A host, an address or an alias from `~/.ssh/config`.
    pub(crate) host: String,
    /// The user, when `ssh`'s own choice isn't wanted.
    pub(crate) user: String,
    /// The port, as typed.
    pub(crate) port: String,
    /// The key file, when one is chosen.
    pub(crate) key: Option<PathBuf>,
    /// The remote command, when the default script isn't wanted.
    pub(crate) command: String,
}

/// What is wrong with a form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AddProblem {
    /// No host.
    Host,
    /// A host `ssh` would read as an option.
    HostDash,
    /// A port that isn't one.
    Port,
    /// A user `ssh` would read as an option.
    User,
}

impl AddProblem {
    /// In words.
    pub(crate) fn text(self) -> &'static str {
        match self {
            Self::Host => words::PROBLEM_HOST.get(),
            Self::HostDash => words::PROBLEM_HOST_DASH.get(),
            Self::Port => words::PROBLEM_PORT.get(),
            Self::User => words::PROBLEM_USER.get(),
        }
    }
}

/// A form that can be dialed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Draft {
    /// Where to log in.
    pub(crate) target: SshTarget,
    /// The remote command, when one was typed.
    pub(crate) command: Option<String>,
}

impl AddForm {
    /// A form showing `saved`, for Edit.
    pub(crate) fn of(saved: &SavedEnvironment) -> Self {
        let Some(ssh) = &saved.ssh else {
            return Self::default();
        };
        Self {
            host: ssh.host.clone(),
            user: ssh.user.clone().unwrap_or_default(),
            port: ssh.port.map(|port| port.to_string()).unwrap_or_default(),
            key: ssh.identity.clone(),
            command: saved.command.clone().unwrap_or_default(),
        }
    }

    /// The dial the form asks for.
    ///
    /// # Errors
    ///
    /// The first problem, in field order.
    pub(crate) fn draft(&self) -> Result<Draft, AddProblem> {
        let host = self.host.trim();
        if host.is_empty() {
            return Err(AddProblem::Host);
        }
        if host.starts_with('-') {
            return Err(AddProblem::HostDash);
        }
        let user = self.user.trim();
        if user.starts_with('-') {
            return Err(AddProblem::User);
        }
        let port = match self.port.trim() {
            "" => None,
            text => match text.parse::<u16>() {
                Ok(port) if port > 0 => Some(port),
                _ => return Err(AddProblem::Port),
            },
        };
        let command = self.command.trim();
        Ok(Draft {
            target: SshTarget {
                host: host.to_owned(),
                user: (!user.is_empty()).then(|| user.to_owned()),
                port,
                identity: self.key.clone(),
            },
            command: (!command.is_empty()).then(|| command.to_owned()),
        })
    }
}

/// What a good connection found out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    /// Its id.
    pub(crate) id: EnvironmentId,
    /// Its Machine's name.
    pub(crate) machine: String,
    /// Its version.
    pub(crate) version: String,
}

impl Found {
    fn of(status: &DaemonStatus) -> Self {
        Self {
            id: status.environment,
            machine: status.machine.clone(),
            version: status.version.clone(),
        }
    }
}

/// Why a dial failed: a sentence, and `ssh`'s own words verbatim under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failure {
    /// What went wrong, in words.
    pub(crate) headline: String,
    /// What `ssh` or the other computer's Ensemblr said, as it said it.
    pub(crate) detail: String,
    /// Which side is older, for a version mismatch.
    pub(crate) older: Option<Older>,
}

impl Failure {
    /// The failure `error` is, about `host`.
    pub(crate) fn of(host: &str, error: &ClientError) -> Self {
        let older = error.older();
        let (headline, detail) = match error {
            ClientError::Unroutable(dial) => {
                let detail = match dial {
                    DialError::Ssh { stderr, .. } => stderr.clone(),
                    DialError::Pipe { failure, .. } => failure.to_string(),
                    other => other.to_string(),
                };
                (words::dial_problem(host, dial), detail)
            }
            ClientError::Incompatible { .. } => (words::mismatch(host, older), error.to_string()),
            other => (words::FAILED.get().to_owned(), other.to_string()),
        };
        Self {
            headline,
            detail,
            older,
        }
    }
}

/// Where the Add dialog stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Progress {
    /// Nothing tried yet.
    #[default]
    Idle,
    /// Dialing.
    Dialing,
    /// It didn't work.
    Failed(Failure),
    /// It answered.
    Connected(Found),
}

/// The user's own Reconnect, edit or add lets `ssh` ask about `id` again
/// after a question was refused; the app's redials never do.
fn forgive_refusals(id: EnvironmentId) {
    if let Some(broker) = Broker::running() {
        broker.forgive(id);
    }
}

/// The `ssh` dial of one saved or new entry.
pub(crate) fn dial_for(
    target: SshTarget,
    command: Option<String>,
    control_dir: PathBuf,
    askpass: Option<Askpass>,
) -> SshDial {
    SshDial {
        target,
        command,
        askpass,
        config_file: None,
        options: Vec::new(),
        control_dir,
    }
}

/// The Add dialog's state: what is happening, and the task doing it.
#[derive(Default)]
pub(crate) struct Adding {
    /// Where it stands.
    pub(crate) progress: Progress,
    task: Option<Task<()>>,
    askpass: Option<Askpass>,
}

impl Adding {
    /// A fresh one.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Dials `draft`: asks go through the app's askpass, under `label`.
    pub(crate) fn connect(
        &mut self,
        app: &Entity<AppState>,
        draft: Draft,
        cx: &mut Context<'_, Self>,
    ) {
        // Answers parked by an earlier attempt are not this one's.
        askpass::discard_parked();
        let Some(ssh) = app.read(cx).ssh_places() else {
            self.progress = Progress::Failed(Failure {
                headline: words::FAILED.get().to_owned(),
                detail: String::new(),
                older: None,
            });
            cx.notify();
            return;
        };
        self.revoke();
        let label = draft.target.host.clone();
        let askpass = Broker::global(&ssh.folder).and_then(|broker| {
            broker.issue(AskContext {
                label: label.clone(),
                env: None,
            })
        });
        self.askpass.clone_from(&askpass);
        let dial = Arc::new(dial_for(
            draft.target,
            draft.command,
            ssh.control_dir,
            askpass,
        ));
        self.progress = Progress::Dialing;
        let running = ssh.io.run(find(dial));
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = running.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| {
                this.progress = match result {
                    Ok(found) => Progress::Connected(found),
                    Err(error) => {
                        askpass::discard_parked();
                        Progress::Failed(Failure::of(&label, &error))
                    }
                };
                this.revoke();
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Forgets the dial's token.
    fn revoke(&mut self) {
        if let (Some(askpass), Some(broker)) = (self.askpass.take(), Broker::running()) {
            broker.revoke(&askpass);
        }
    }

    /// Shows `progress` without dialing, for fixtures.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show(&mut self, progress: Progress, cx: &mut Context<'_, Self>) {
        self.progress = progress;
        cx.notify();
    }
}

impl Drop for Adding {
    fn drop(&mut self) {
        self.revoke();
        askpass::discard_parked();
    }
}

/// Logs in once and asks who answers.
async fn find(dial: Arc<dyn Dial>) -> Result<Found, ClientError> {
    let client = Client::dial(dial, "ensemblr-app add").await?;
    let status = client.status().await?;
    Ok(Found::of(&status))
}

/// What an `ssh` dial needs from the app.
pub(crate) struct SshPlaces {
    /// The I/O runtime.
    pub(crate) io: Io,
    /// Where `ssh`'s control sockets go.
    pub(crate) control_dir: PathBuf,
    /// Where the askpass socket goes.
    pub(crate) folder: PathBuf,
}

impl AppState {
    /// What a dial over `ssh` needs, once the app follows a daemon.
    pub(crate) fn ssh_places(&self) -> Option<SshPlaces> {
        let (io, places) = (self.io.clone()?, self.places.as_ref()?);
        Some(SshPlaces {
            io,
            control_dir: control_dir(&places.socket),
            folder: places.app_instance_dir(),
        })
    }

    /// The saved list as `environments.json` keeps it, in order.
    pub(crate) fn saved_environments(&self) -> Vec<SavedEnvironment> {
        self.environments
            .others
            .iter()
            .filter_map(saved_of)
            .collect()
    }

    /// Where the list is kept.
    fn saved_file(&self) -> Option<PathBuf> {
        self.places.as_ref().map(super::saved::file)
    }

    pub(in crate::state) fn persist_environments(&self) {
        let (Some(file), list) = (self.saved_file(), self.saved_environments()) else {
            return;
        };
        if let Err(error) = super::saved::save(&file, &list) {
            tracing::warn!(%error, "couldn't write the Environments list");
        }
    }

    /// The dial of `saved`, asking through the app's askpass.
    pub(in crate::state) fn dial_of(&self, saved: &SavedEnvironment) -> Option<Arc<dyn Dial>> {
        let ssh = self.ssh_places()?;
        let tunnel = self.places.as_ref()?.fleet_tunnel_socket();
        let by_ssh = saved.ssh.clone().map(|target| {
            let askpass = Broker::global(&ssh.folder).and_then(|broker| {
                broker.issue(AskContext {
                    label: saved.name.clone(),
                    env: Some(saved.id),
                })
            });
            Arc::new(dial_for(
                target,
                saved.command.clone(),
                ssh.control_dir.clone(),
                askpass,
            )) as Arc<dyn Dial>
        });
        // The Fleet first, since it needs no login (ADR 0195); only once
        // this Machine has a key to dial with.
        let by_fleet = saved
            .fleet
            .clone()
            .map(|member| Arc::new(FleetDial { tunnel, member }) as Arc<dyn Dial>);
        let order = dial_order(
            saved.fleet.is_some(),
            self.fleet.joined(),
            saved.ssh.is_some(),
        );
        match (order, by_fleet) {
            (DialOrder::FleetThenSsh, Some(first)) => Some(Arc::new(FallbackDial {
                first,
                then: by_ssh,
            })),
            (DialOrder::Fleet, fleet) => fleet,
            (DialOrder::Ssh, _) => by_ssh,
            (DialOrder::FleetThenSsh | DialOrder::Nothing, _) => None,
        }
    }

    /// Adds or replaces `saved`, inheriting its existing member when needed.
    /// Saves the list and starts the connection with `cx`.
    pub(crate) fn add_environment(&mut self, saved: &SavedEnvironment, cx: &mut Context<'_, Self>) {
        forgive_refusals(saved.id);
        let at = self
            .environments
            .others
            .iter()
            .position(|other| other.id == Some(saved.id));
        let fleet = saved
            .fleet
            .as_ref()
            .or_else(|| self.environments.others.get(at?)?.reach.member());
        let conn = self.connection_of(&SavedEnvironment {
            fleet: fleet.cloned(),
            ..saved.clone()
        });
        let slot = if let Some((at, entry)) = at.and_then(|at| {
            self.environments
                .others
                .get_mut(at)
                .map(|entry| (at, entry))
        }) {
            *entry = conn;
            Slot::Other(at)
        } else {
            self.environments.others.push(conn);
            Slot::Other(self.environments.others.len() - 1)
        };
        self.persist_environments();
        self.follow_slot(slot, cx);
        cx.notify();
    }

    pub(in crate::state) fn connection_of(
        &self,
        saved: &SavedEnvironment,
    ) -> super::EnvironmentConn {
        let mut conn = super::EnvironmentConn::saved(saved.id, saved.name.clone(), saved.reach());
        conn.dial = self.dial_of(saved);
        if conn.dial.is_none() && saved.ssh.is_none() {
            conn.connection = Connection::Unreachable;
        }
        conn
    }

    /// Replaces the entry at `index` with `saved` and dials it again.
    pub(crate) fn edit_environment(
        &mut self,
        index: usize,
        saved: &SavedEnvironment,
        cx: &mut Context<'_, Self>,
    ) {
        forgive_refusals(saved.id);
        let conn = self.connection_of(saved);
        let Some(entry) = self.environments.others.get_mut(index) else {
            return;
        };
        let old = std::mem::replace(entry, conn).id;
        self.persist_environments();
        self.follow_slot(Slot::Other(index), cx);
        if let Some(old) = old.filter(|old| *old != saved.id) {
            self.forget_orphaned_secrets(old, cx);
            // A later route demoted as this one's twin keeps `old` now: a
            // fresh pump identifies it again and it folds.
            for slot in self.environments.twins_after(index, old) {
                self.follow_slot(slot, cx);
            }
        }
        cx.notify();
    }

    /// Removes the entry at `index` and saves the list, carrying a twin's
    /// member over to its saved primary if the primary lacks a member.
    /// Restarts pumps whose slot shifted using `cx`.
    pub(crate) fn remove_environment(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        if index >= self.environments.others.len() {
            return;
        }
        let removed = self.environments.others.remove(index);
        let mut restarted = None;
        if let Some(id) = removed.duplicate_of
            && self.environments.own.id != Some(id)
            && let Some(member) = removed.reach.member()
            && let Some((at, primary)) = self
                .environments
                .others
                .iter_mut()
                .enumerate()
                .find(|(_, conn)| conn.id == Some(id) && conn.duplicate_of.is_none())
            && primary.reach.member().is_none()
        {
            primary.reach = with_member(&primary.reach, member.clone());
            restarted = (!primary.is_ready()).then_some(at);
            self.rebuild_entry(at, cx);
        }
        if let Some(id) = removed.id {
            self.forget_orphaned_secrets(id, cx);
        }
        self.environments_changed();
        self.persist_environments();
        for at in (index..self.environments.others.len()).filter(|at| Some(*at) != restarted) {
            self.follow_slot(Slot::Other(at), cx);
        }
        cx.notify();
    }

    /// Deletes every ssh secret the keyring holds for `env`, once no saved
    /// entry is `env`.
    fn forget_orphaned_secrets(&self, env: EnvironmentId, cx: &mut Context<'_, Self>) {
        let held = self
            .environments
            .others
            .iter()
            .any(|other| other.id == Some(env));
        let Some(ssh) = self.ssh_places().filter(|_| !held) else {
            return;
        };
        let running = ssh.io.run(async move {
            if let Some(store) = askpass::keyring().await
                && let Err(error) = store.delete_prefix(&askpass::keys_of(env)).await
            {
                tracing::warn!(%error, "couldn't delete a removed Environment's ssh secrets");
            }
        });
        cx.spawn(async move |_, _| {
            let _done = running.await;
        })
        .detach();
    }

    /// Dials `slot` again now.
    pub(crate) fn reconnect_environment(&mut self, slot: Slot, cx: &mut Context<'_, Self>) {
        if slot == Slot::Own {
            self.retry(cx);
            return;
        }
        // A route the Fleet removed has nothing to dial: it stays down.
        let Some(conn) = self
            .environments
            .slot_mut(slot)
            .filter(|conn| !matches!(conn.reach, Reach::Removed))
        else {
            return;
        };
        if let Some(id) = conn.id {
            forgive_refusals(id);
        }
        conn.connection = Connection::Connecting;
        conn.older = None;
        cx.notify();
        self.follow_slot(slot, cx);
    }

    /// Dials every Environment that isn't Ready again.
    pub(crate) fn reconnect_environments(&mut self, cx: &mut Context<'_, Self>) {
        let slots: Vec<Slot> = self
            .environments
            .all()
            .filter(|(_, conn)| conn.connection != Connection::Ready)
            .map(|(slot, _)| slot)
            .collect();
        for slot in slots {
            self.reconnect_environment(slot, cx);
        }
    }

    /// Every Environment as the Environments pane shows it.
    pub(crate) fn environment_rows(&self) -> Vec<super::list::Row> {
        super::list::rows(&self.environments)
    }

    /// Every Environment as a choice: the Settings switcher's entries.
    pub(crate) fn environment_choices(&self) -> Vec<super::list::Choice> {
        super::list::choices(&self.environments)
    }

    /// The Ready Environments but `from`, where a copy can go.
    pub(crate) fn copy_targets(&self, from: EnvironmentId) -> Vec<super::list::Choice> {
        super::list::targets(&self.environments, from)
    }

    /// How `env` is reached, as a copy's destination row says it.
    pub(crate) fn environment_route(&self, env: EnvironmentId) -> Option<String> {
        super::list::route_named(&self.environments, env)
    }

    /// The client of the connection in `slot`, once it is connected.
    pub(crate) fn client_in(&self, slot: Slot) -> Option<Client> {
        self.environments
            .slot(slot)
            .and_then(|conn| conn.client.clone())
    }

    /// The state with `others` as its saved Environments and `own`'s answer
    /// to `Status`, for fixtures: nothing is dialed.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn with_environments(
        mut self,
        own: Option<DaemonStatus>,
        others: Vec<super::EnvironmentConn>,
    ) -> Self {
        if let Some(status) = own {
            self.environments.identify(Slot::Own, status);
        }
        self.environments.own.connection = Connection::Ready;
        self.environments.others = others;
        self
    }

    /// Puts the saved Environment at `index` in `connection`, as its pump
    /// would, for tests.
    #[cfg(test)]
    pub(crate) fn set_saved_connection(
        &mut self,
        index: usize,
        connection: Connection,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(conn) = self.environments.others.get_mut(index) {
            conn.connection = connection;
        }
        self.environments_changed();
        cx.notify();
    }

    /// Which side is older, while this computer's daemon speaks another
    /// protocol version.
    pub(crate) fn own_older(&self) -> Option<Older> {
        self.environments.own.older
    }

    /// Whether the connected local daemon is already newer than this app.
    pub(crate) fn local_daemon_newer(&self) -> bool {
        let daemon = self
            .environments
            .own
            .status
            .as_ref()
            .and_then(|status| semver::Version::parse(&status.version).ok());
        matches!((daemon, semver::Version::parse(env!("CARGO_PKG_VERSION"))),
            (Some(daemon), Ok(app)) if daemon > app)
    }

    /// The state with this computer's daemon of another version, for
    /// fixtures.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn with_own_mismatch(mut self, older: Older) -> Self {
        self.environments.own.connection = Connection::Incompatible;
        self.environments.own.older = Some(older);
        self
    }

    /// Returns the SSH destination for Open in for `workspace`, keeping any alias.
    pub(crate) fn remote_of(
        &self,
        workspace: ensemblr_core::WorkspaceId,
    ) -> crate::model::open_remote::Remote {
        self.workspace_remote(workspace, false)
    }

    /// Returns the browser destination for Open :PORT for `workspace`.
    pub(crate) fn port_remote_of(
        &self,
        workspace: ensemblr_core::WorkspaceId,
    ) -> crate::model::open_remote::Remote {
        self.workspace_remote(workspace, true)
    }

    /// Returns the destination for `workspace`, resolving SSH aliases when `for_port` is set.
    fn workspace_remote(
        &self,
        workspace: ensemblr_core::WorkspaceId,
        for_port: bool,
    ) -> crate::model::open_remote::Remote {
        use crate::model::open_remote::{Remote, fleet_ssh};
        let Some(env) = self.environments.holding(workspace) else {
            return Remote::Own;
        };
        let Some(conn) = self.environments.get(env) else {
            return Remote::NoSsh;
        };
        match (&conn.reach, conn.reach.ssh_target()) {
            (Reach::Own, _) => Remote::Own,
            (_, Some(target)) if for_port => {
                let host = match &conn.web_host {
                    Some(WebHost::Host(host)) => host.clone(),
                    Some(WebHost::NoAddress) => conn
                        .reach
                        .member()
                        .and_then(fleet_ssh)
                        .map_or_else(|| target.host.clone(), |ssh| ssh.host),
                    None => target.host.clone(),
                };
                Remote::Ssh(SshTarget {
                    host,
                    ..target.clone()
                })
            }
            (_, Some(target)) => Remote::Ssh(target.clone()),
            (Reach::Fleet { member, .. }, None) => {
                fleet_ssh(member).map_or(Remote::NoSsh, Remote::Ssh)
            }
            (_, None) => Remote::NoSsh,
        }
    }

    /// Starts a lookup through `cx` on the I/O runtime for the saved connection in `slot`.
    /// Cancels an older lookup for the exact target and gives the new task to
    /// this connection. The previous answer is kept until the new one arrives.
    pub(in crate::state) fn refresh_web_host(&mut self, slot: Slot, cx: &mut Context<'_, Self>) {
        let (Some(io), Some(target)) = (
            &self.io,
            self.environments
                .slot(slot)
                .and_then(|conn| conn.reach.ssh_target())
                .cloned(),
        ) else {
            return;
        };
        let mut answers = io.forward({
            let target = target.clone();
            move |sender| async move {
                let _sent = sender.send(ensemblr_client::web_host(&target).await);
            }
        });
        if let Some(previous) =
            self.environments.others.iter_mut().find(|conn| {
                conn.web_host_lookup.is_some() && conn.reach.ssh_target() == Some(&target)
            })
        {
            previous.web_host_lookup = None;
        }
        if let Some(conn) = self.environments.slot_mut(slot) {
            conn.web_host_lookup = Some(cx.spawn(async move |this, cx| {
                if let Some(host) = answers.recv().await {
                    let _applied = this.update(cx, |app, cx| {
                        app.apply_web_host(&target, host.as_ref(), cx);
                    });
                }
            }));
        }
    }

    /// Replaces the browser lookup `outcome` for all saved entries still using `target`.
    /// Notifies through `cx` if any values changed.
    pub(crate) fn apply_web_host(
        &mut self,
        target: &SshTarget,
        outcome: Option<&WebHost>,
        cx: &mut Context<'_, Self>,
    ) {
        let mut changed = false;
        for conn in &mut self.environments.others {
            if conn.reach.ssh_target() == Some(target) && conn.web_host.as_ref() != outcome {
                conn.web_host = outcome.cloned();
                changed = true;
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// Folds `event` into the Store of the saved Environment at `index`, for
    /// fixtures.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn fold_into_saved(
        &mut self,
        index: usize,
        event: ensemblr_client::WorkspacesEvent,
    ) {
        if let Some(conn) = self.environments.others.get_mut(index) {
            conn.store.apply(event);
        }
    }

    /// Whether any Environment isn't Ready: Reconnect has something to do.
    pub(crate) fn any_not_ready(&self) -> bool {
        self.environments
            .all()
            .any(|(_, conn)| conn.connection != Connection::Ready)
    }
}

/// The entry `conn` is in `environments.json`; the own Environment has none.
pub(in crate::state) fn saved_of(conn: &super::EnvironmentConn) -> Option<SavedEnvironment> {
    let (ssh, command, fleet) = match &conn.reach {
        Reach::Own => return None,
        Reach::Ssh(ssh, command) => (Some(ssh.clone()), command.clone(), None),
        Reach::Fleet { member, ssh } => (
            ssh.as_ref().map(|(target, _)| target.clone()),
            ssh.as_ref().and_then(|(_, command)| command.clone()),
            Some((**member).clone()),
        ),
        Reach::Removed => (None, None, None),
    };
    Some(SavedEnvironment {
        id: conn.id?,
        name: conn.name.clone().unwrap_or_default(),
        ssh,
        command,
        fleet,
    })
}

/// `ssh`'s control sockets: `<run>/ssh`, beside the daemon's socket, or a
/// shorter private folder where that is too deep for a socket's path.
fn control_dir(socket: &Path) -> PathBuf {
    let preferred = socket
        .parent()
        .map_or_else(|| PathBuf::from("ssh"), |run| run.join("ssh"));
    ssh_control_dir(&preferred)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn leaving_an_add_discards_the_answers_it_parked(cx: &mut gpui::TestAppContext) {
        use gpui::AppContext as _;
        askpass::park(askpass::PromptKind::Password, "hunter2".to_owned());
        let adding = cx.new(|_| Adding::new());
        drop(adding);
        cx.update(|_| ());
        assert_eq!(askpass::take_parked(), Vec::new());
    }

    fn form(host: &str) -> AddForm {
        AddForm {
            host: host.to_owned(),
            ..AddForm::default()
        }
    }

    #[test]
    fn a_host_alone_is_enough() {
        let draft = form(" build ").draft().expect("a draft");
        assert_eq!(draft.target.host, "build");
        assert_eq!(draft.target.user, None);
        assert_eq!(draft.target.port, None);
        assert_eq!(draft.command, None);
    }

    #[test]
    fn every_field_the_user_filled_reaches_the_target() {
        let mut full = form("build.example.com");
        full.user = "me".to_owned();
        full.port = "2222".to_owned();
        full.key = Some("/home/me/.ssh/id_ed25519".into());
        full.command = "/opt/ensemblr/bin/ensemblr daemon pipe".to_owned();
        let draft = full.draft().expect("a draft");
        assert_eq!(draft.target.describe(), "ssh://me@build.example.com:2222");
        assert_eq!(draft.target.identity, full.key);
        assert_eq!(
            draft.command.as_deref(),
            Some("/opt/ensemblr/bin/ensemblr daemon pipe")
        );
    }

    #[test]
    fn what_ssh_would_read_as_an_option_or_can_not_be_a_port_is_refused() {
        assert_eq!(form("").draft(), Err(AddProblem::Host));
        assert_eq!(form("-oProxyCommand=x").draft(), Err(AddProblem::HostDash));
        let mut user = form("h");
        user.user = "-l".to_owned();
        assert_eq!(user.draft(), Err(AddProblem::User));
        for bad in ["0", "70000", "ssh", "-1"] {
            let mut port = form("h");
            port.port = bad.to_owned();
            assert_eq!(port.draft(), Err(AddProblem::Port), "{bad}");
        }
    }

    #[test]
    fn editing_shows_the_saved_entry_and_makes_the_same_draft() {
        let mut full = form("h");
        full.user = "me".to_owned();
        full.port = "22".to_owned();
        let saved = SavedEnvironment::over_ssh(
            EnvironmentId::from_uuid(uuid::Uuid::from_u128(4)),
            "h".to_owned(),
            full.draft().expect("a draft").target,
            None,
        );
        assert_eq!(AddForm::of(&saved), full);
    }

    #[test]
    fn a_failed_ssh_login_shows_ssh_s_words_verbatim() {
        let error = ClientError::Unroutable(DialError::Ssh {
            target: "ssh://me@build".to_owned(),
            status: Some(255),
            stderr: "me@build: Permission denied (publickey).".to_owned(),
        });
        let failure = Failure::of("build", &error);
        assert_eq!(failure.detail, "me@build: Permission denied (publickey).");
        assert!(failure.headline.contains("build"));
    }
}
