//! A Task shared between Accounts (ADR 0066): who is in it, inviting and
//! removing Collaborators, and who in the other Accounts is typing.
//!
//! Who is in the Task lives in the log, as the invitations and removals the
//! Account that started it recorded; the actor keeps what the store folds
//! from them, and reads it again when such an event arrives. Looking an
//! address up on the Sync server runs off the actor, which records the
//! invitation once the server has answered.

use std::collections::HashSet;
use std::time::Duration;

use concierge_core::{AccountId, EmailAddress, MachineId};
use concierge_event::{Author, Event, Recorded, TaskActivity, TaskEvent};
use concierge_protocol::{Collaborator, Failure, FailureKind, Sharing, Update};
use concierge_store::{TaskSharing, Thing};
use ensemblr_sync::wire::{AccountInfo, ErrorKind, TYPING_EVERY, TYPING_EXPIRES};
use tokio::task::JoinHandle;
use tokio::time::Instant;

use super::Actor;
use crate::account::{Me, explain};
use crate::sync;
use crate::task::record::Senders;
use crate::task::{Command, Reply};

/// What the actor keeps of the other Accounts in its Task.
#[derive(Debug, Default)]
pub(super) struct Company {
    /// Who shares the Task, as the store last said.
    sharing: TaskSharing,
    /// Which Machines are another Account's, and that Account's address.
    pub(super) senders: Senders,
    /// The Machines whose events the actor saw since it last read
    /// `senders`, which hold whose each of them is.
    checked: HashSet<MachineId>,
    /// Who in the other Accounts types in the Task, in the order they
    /// started.
    typing: Vec<Typist>,
    /// When this Machine last told the server its user types, while it
    /// says so; `None` once it said they stopped, or never said anything.
    told_typing: Option<Instant>,
    /// The last call that told the server, which the next one waits for
    /// so the server hears them in order.
    telling: Option<JoinHandle<()>>,
}

/// Someone typing on another Account's Machine.
#[derive(Debug, Clone)]
struct Typist {
    email: String,
    machine: MachineId,
    /// When they stop counting as typing unless they say so again.
    until: Instant,
}

impl Company {
    /// The company a Task's actor starts with.
    pub(super) fn new(sharing: TaskSharing, senders: Senders) -> Self {
        Self {
            sharing,
            senders,
            ..Self::default()
        }
    }

    /// When the first of the people typing stops counting, if anyone types.
    pub(super) fn typing_expires(&self) -> Option<Instant> {
        self.typing.iter().map(|typist| typist.until).min()
    }

    /// The addresses of the people typing, each once, in the order they
    /// started, as clients see them. Returns them.
    pub(super) fn typing_now(&self) -> Vec<String> {
        let mut emails: Vec<String> = Vec::new();
        for typist in &self.typing {
            if !emails.contains(&typist.email) {
                emails.push(typist.email.clone());
            }
        }
        emails
    }
}

/// Who shares the Task, as clients see it, for this Machine's Account `me`:
/// the one it is signed in to, or else the one it last signed in to.
pub(super) fn view(sharing: &TaskSharing, me: Option<AccountId>) -> Sharing {
    let removed = sharing.owner.is_some()
        && me.is_some_and(|me| {
            sharing
                .collaborators
                .iter()
                .any(|shared| shared.removed && shared.account.account == me)
        });
    Sharing {
        owner: sharing
            .owner
            .as_ref()
            .map(|owner| owner.email.as_str().to_owned()),
        collaborators: sharing
            .collaborators
            .iter()
            .filter(|shared| !shared.removed)
            .map(|shared| Collaborator {
                account: shared.account.account,
                email: shared.account.email.as_str().to_owned(),
            })
            .collect(),
        removed,
    }
}

impl Actor {
    /// Carries out a command about who shares the Task, or who types in it.
    pub(super) async fn handle_sharing(&mut self, command: Command) {
        // A client that hung up before its answer doesn't need it.
        match command {
            Command::InviteCollaborator { email, reply } => self.invite(&email, reply),
            Command::Found { found, reply } => {
                let _gone = reply.send(self.found(found).await);
            }
            Command::RemoveCollaborator { account, reply } => {
                let _gone = reply.send(self.remove_collaborator(account).await);
            }
            Command::SetTyping { typing, reply } => {
                self.set_typing(typing);
                let _gone = reply.send(Ok(()));
            }
            Command::Typing {
                email,
                machine,
                typing,
            } => self.typing_pushed(email, machine, typing),
            other => {
                tracing::error!(task = %self.task.id(), command = ?other, "not a command about sharing; ignored");
            }
        }
    }

    /// Who shares the Task now, as clients see it.
    pub(super) fn sharing(&self) -> Sharing {
        let home = self.shared.store.home_now(&self.thing());
        let me = self.shared.accounts.me_or_last(&self.shared.store, home);
        view(&self.company.sharing, me)
    }

    /// The Task, as the store places it.
    fn thing(&self) -> Thing {
        Thing::Task(self.task.id())
    }

    /// The Account the Task lives in, while this Machine is signed in to
    /// it (ADR 0097).
    fn my_account(&self) -> Option<Me> {
        let home = self.shared.store.home_now(&self.thing());
        self.shared.accounts.of(home).map(|account| account.me())
    }

    /// The Collaborators in the Task now, as the store last said. Returns
    /// them.
    pub(super) fn company_collaborators(&self) -> impl Iterator<Item = AccountId> + '_ {
        self.company
            .sharing
            .collaborators
            .iter()
            .filter(|shared| !shared.removed)
            .map(|shared| shared.account.account)
    }

    /// Takes `sharing` and `senders`, as the store has them now, and tells
    /// subscribers when who shares the Task changed.
    pub(super) fn take_sharing(&mut self, sharing: TaskSharing, senders: Senders) {
        self.company.senders = senders;
        if sharing == self.company.sharing {
            return;
        }
        self.company.sharing = sharing;
        let sharing = self.sharing();
        self.broadcast(&Update::SharingChanged { sharing });
    }

    /// Reads who shares the Task again, when `recorded` may have changed
    /// it: it invites or removes someone, or comes from a Machine this
    /// actor doesn't know as another Account's yet.
    pub(super) async fn read_sharing_for(&mut self, recorded: &[Recorded]) {
        let invitations = recorded.iter().any(|recorded| {
            matches!(
                recorded.event,
                Event::Task(
                    TaskEvent::CollaboratorInvited { .. } | TaskEvent::CollaboratorRemoved { .. }
                )
            )
        });
        let new: Vec<MachineId> = recorded
            .iter()
            .map(|recorded| recorded.id.machine)
            .filter(|machine| !self.company.checked.contains(machine))
            .collect();
        if !invitations && new.is_empty() {
            return;
        }
        let task = self.task.id();
        let read = self
            .shared
            .store
            .read(move |reader| {
                Ok((
                    reader.sharing(task)?,
                    Senders::of(reader.other_accounts_machines()?),
                ))
            })
            .await;
        match read {
            Ok((sharing, senders)) => {
                // Whose a Machine is never changes once its events are here.
                self.company.checked.extend(new);
                self.take_sharing(sharing, senders);
            }
            // The Machines stay unchecked, so their next event reads again.
            Err(error) => {
                tracing::warn!(%task, %error, "couldn't read who shares the Task");
            }
        }
    }

    /// Refuses a message in a Task the Account that started it removed this
    /// Account from.
    pub(super) fn refuse_removed(&self) -> Result<(), Failure> {
        if !self.sharing().removed {
            return Ok(());
        }
        let owner = self
            .company
            .sharing
            .owner
            .as_ref()
            .map_or_else(|| "Its owner".to_owned(), |owner| owner.email.to_string());
        Err(removed_refusal(&owner))
    }

    /// Refuses a message in a Task whose Harness this Machine doesn't have:
    /// it can read the Task but not run its turns (ADR 0087).
    pub(super) fn refuse_missing_harness(&self) -> Result<(), Failure> {
        let harness = self.task.harness();
        if !self.shared.lacks_harness(harness) {
            return Ok(());
        }
        self.shared.look_for(harness);
        Err(missing_harness_refusal(harness))
    }

    /// Refuses to move a Task other Accounts share into a Project
    /// (ADR 0066).
    pub(super) fn refuse_shared_into_project(&self) -> Result<(), Failure> {
        if self.sharing().is_shared() {
            return Err(Failure::new(
                FailureKind::InvalidRequest,
                "A Task shared with Collaborators can't go into a Project.",
            ));
        }
        Ok(())
    }

    /// Invites the Account with the address `email` into the Task. The
    /// server is asked who has it off the actor, which answers once the
    /// invitation is recorded.
    pub(super) fn invite(&mut self, email: &str, reply: Reply<()>) {
        let me = self.my_account();
        let checked = self.may_invite(me.as_ref(), email);
        let (me, email) = match checked {
            Ok(checked) => checked,
            Err(failure) => {
                // The client may have gone.
                let _gone = reply.send(Err(failure));
                return;
            }
        };
        let Some(session) = sync::session_for(&self.shared, &self.thing()) else {
            let _gone = reply.send(Err(signed_out()));
            return;
        };
        let actor = self.me.clone();
        tokio::spawn(async move {
            let found = session
                .client
                .find_account(&session.token, &email)
                .await
                .map_err(|error| {
                    let server = session.client.address();
                    let message = if error.kind() == Some(ErrorKind::NotFound) {
                        format!("No Account on {server} has that address.")
                    } else {
                        explain(&error, server)
                    };
                    Failure::new(FailureKind::SyncServer, message)
                })
                .and_then(|found| {
                    if found.id == me.account {
                        Err(own_address(&found.email))
                    } else {
                        Ok(found)
                    }
                });
            match actor.upgrade() {
                Some(actor) => {
                    if let Err(unsent) = actor.send(Command::Found { found, reply }) {
                        let Command::Found { reply, .. } = unsent.0 else {
                            return;
                        };
                        let _gone = reply.send(Err(crate::task::stopped()));
                    }
                }
                None => {
                    let _gone = reply.send(Err(crate::task::stopped()));
                }
            }
        });
    }

    /// What the server said of the address an invitation names, `found`:
    /// records the invitation, if the Task may still have it. That is checked
    /// again, as the Task may have moved, or the Account may have been
    /// invited, while the server was asked.
    ///
    /// # Errors
    ///
    /// A [`Failure`] when the server or the store does, or the Task may not
    /// have the Account.
    pub(super) async fn found(
        &mut self,
        found: Result<AccountInfo, Failure>,
    ) -> Result<(), Failure> {
        let found = found?;
        let me = self.my_account();
        self.may_invite(me.as_ref(), found.email.as_str())?;
        if self
            .company_collaborators()
            .any(|account| account == found.id)
        {
            return Err(already_in(&found.email));
        }
        let sealed = self.invitation_keys(&found).await?;
        let task = self.task.id();
        self.record_sealed(
            TaskEvent::CollaboratorInvited {
                task,
                account: found.id,
                email: found.email,
                public_key: found.public_key,
            }
            .into(),
            sealed,
        )
        .await?;
        self.reread_sharing().await;
        Ok(())
    }

    /// Removes the Collaborator `account` from the Task.
    pub(super) async fn remove_collaborator(&mut self, account: AccountId) -> Result<(), Failure> {
        self.refuse_not_owner("remove people from it")?;
        let email = self
            .company
            .sharing
            .collaborators
            .iter()
            .find(|shared| !shared.removed && shared.account.account == account)
            .map(|shared| shared.account.email.clone())
            .ok_or_else(|| {
                Failure::new(
                    FailureKind::InvalidRequest,
                    "That Account isn't a Collaborator in this Task.",
                )
            })?;
        let (epoch, sealed) = self.removal_keys(account).await?;
        let task = self.task.id();
        self.record_sealed(
            TaskEvent::CollaboratorRemoved {
                task,
                account,
                email,
                epoch: Some(epoch),
            }
            .into(),
            sealed,
        )
        .await?;
        self.reread_sharing().await;
        Ok(())
    }

    /// Says on the server whether the user types in the Task, for the other
    /// Accounts that share it: that they type at most every
    /// [`TYPING_EVERY`], and that they stopped only after saying they type.
    /// Nothing is said in a Task nobody else is in, or without a server.
    pub(super) fn set_typing(&mut self, typing: bool) {
        let sharing = self.sharing();
        if !sharing.is_shared() || sharing.removed {
            return;
        }
        let now = Instant::now();
        if !typing_due(typing, self.company.told_typing, now) {
            return;
        }
        let Some(session) = sync::session_for(&self.shared, &self.thing()) else {
            return;
        };
        self.company.told_typing = typing.then_some(now);
        let task = self.task.id();
        let before = self.company.telling.take();
        self.company.telling = Some(tokio::spawn(async move {
            if let Some(before) = before {
                // Its failure was logged; this one goes anyway.
                let _done = before.await;
            }
            if let Err(error) = session
                .client
                .typing(&session.token, task.uuid(), typing)
                .await
            {
                tracing::debug!(%task, %error, "couldn't tell the Sync server about typing");
            }
        }));
    }

    /// Someone in another Account says they type in the Task, or stopped.
    pub(super) fn typing_pushed(&mut self, email: String, machine: MachineId, typing: bool) {
        let before = self.company.typing_now();
        if typing {
            let until = Instant::now() + TYPING_EXPIRES;
            match self
                .company
                .typing
                .iter_mut()
                .find(|typist| typist.machine == machine)
            {
                Some(typist) => {
                    typist.until = until;
                    typist.email = email;
                }
                None => self.company.typing.push(Typist {
                    email,
                    machine,
                    until,
                }),
            }
        } else {
            self.company
                .typing
                .retain(|typist| typist.machine != machine);
        }
        self.tell_typing(&before);
    }

    /// Drops whoever hasn't said they type for [`TYPING_EXPIRES`].
    pub(super) fn typing_expired(&mut self) {
        let before = self.company.typing_now();
        let now = Instant::now();
        self.company.typing.retain(|typist| typist.until > now);
        self.tell_typing(&before);
    }

    /// Drops the people whose message `recorded` holds: they sent what they
    /// typed.
    pub(super) fn typing_sent(&mut self, recorded: &[Recorded]) {
        let before = self.company.typing_now();
        for recorded in recorded {
            if let Event::Activity(TaskActivity::Message {
                author: Author::User,
                ..
            }) = recorded.event
            {
                self.company
                    .typing
                    .retain(|typist| typist.machine != recorded.id.machine);
            }
        }
        self.tell_typing(&before);
    }

    /// Tells subscribers who types, if that changed from `before`.
    fn tell_typing(&mut self, before: &[String]) {
        let typing = self.company.typing_now();
        if typing != before {
            self.broadcast(&Update::TypingChanged { typing });
        }
    }

    /// Reads who shares the Task from the store, after this actor recorded
    /// a change to it.
    async fn reread_sharing(&mut self) {
        let task = self.task.id();
        match self
            .shared
            .store
            .read(move |reader| reader.sharing(task))
            .await
        {
            Ok(sharing) => {
                let senders = self.company.senders.clone();
                self.take_sharing(sharing, senders);
            }
            Err(error) => {
                tracing::warn!(%task, %error, "couldn't read who shares the Task");
            }
        }
    }

    /// Checks that this Machine's Account `me` may invite `email` into the
    /// Task, and reads the address.
    fn may_invite(&self, me: Option<&Me>, email: &str) -> Result<(Me, EmailAddress), Failure> {
        if self.task.project().is_some() {
            return Err(Failure::new(
                FailureKind::InvalidRequest,
                "Move the Task out of its Project to invite anyone.",
            ));
        }
        self.refuse_not_owner("invite people to it")?;
        let me = me.ok_or_else(signed_out)?.clone();
        let email = EmailAddress::parse(email.trim()).map_err(|error| {
            Failure::new(
                FailureKind::InvalidRequest,
                format!("That isn't an email address: {error}."),
            )
        })?;
        if email == me.email {
            return Err(own_address(&email));
        }
        if self
            .company
            .sharing
            .collaborators
            .iter()
            .any(|shared| !shared.removed && shared.account.email == email)
        {
            return Err(already_in(&email));
        }
        Ok((me, email))
    }

    /// Whether another Account started the Task and shares it with this
    /// one.
    pub(super) const fn is_anothers(&self) -> bool {
        self.company.sharing.owner.is_some()
    }

    /// Refuses `what` ("invite people to it") unless this Account started
    /// the Task.
    pub(super) fn refuse_not_owner(&self, what: &str) -> Result<(), Failure> {
        match &self.company.sharing.owner {
            Some(owner) => Err(Failure::new(
                FailureKind::InvalidRequest,
                format!("Only {}, who started this Task, can {what}.", owner.email),
            )),
            None => Ok(()),
        }
    }
}

/// How much sooner than [`TYPING_EVERY`] the server hears again that the
/// user types. The app says so every [`TYPING_EVERY`] too, so a refresh
/// that reaches the daemon a moment early still goes on, and the other
/// side doesn't see the typing lapse before [`TYPING_EXPIRES`].
const TYPING_MARGIN: Duration = Duration::from_secs(1);

/// Whether to tell the server that the user types, or with `typing` false
/// that they stopped, when it was last told they type at `told`.
fn typing_due(typing: bool, told: Option<Instant>, now: Instant) -> bool {
    match (typing, told) {
        (true, Some(told)) => {
            now.saturating_duration_since(told) >= TYPING_EVERY.saturating_sub(TYPING_MARGIN)
        }
        (true, None) | (false, Some(_)) => true,
        (false, None) => false,
    }
}

/// What inviting someone without an Account says.
fn signed_out() -> Failure {
    Failure::new(
        FailureKind::InvalidRequest,
        "Sign this Machine in to a Sync server in Settings to invite anyone. A new Task reaches \
         its Account's server with its first message.",
    )
}

/// What inviting this Account's own address says.
fn own_address(email: &EmailAddress) -> Failure {
    Failure::new(
        FailureKind::InvalidRequest,
        format!("{email} is your own address. Invite someone else's."),
    )
}

/// What inviting someone already in the Task says.
fn already_in(email: &EmailAddress) -> Failure {
    Failure::new(
        FailureKind::InvalidRequest,
        format!("{email} is already in this Task."),
    )
}

/// Returns the refusal for an Account removed from its Task by `owner`.
pub(super) fn removed_refusal(owner: &str) -> Failure {
    Failure::new(
        FailureKind::InvalidRequest,
        format!("{owner} removed you from this Task, so it takes no more messages."),
    )
}

/// Returns the refusal for a Task whose `harness` is not installed here.
pub(super) fn missing_harness_refusal(harness: concierge_core::Harness) -> Failure {
    Failure::new(
        FailureKind::InvalidRequest,
        format!(
            "This Task runs on {harness}, which isn't installed on this computer. Install it to continue the Task here."
        ),
    )
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use concierge_core::MachineId;
    use tokio::time::Instant;
    use uuid::Uuid;

    use ensemblr_sync::wire::TYPING_EVERY;

    use super::{Company, Typist, typing_due};

    fn typist(email: &str, machine: u128, until: Instant) -> Typist {
        Typist {
            email: email.to_owned(),
            machine: MachineId::from_uuid(Uuid::from_u128(machine)),
            until,
        }
    }

    #[test]
    fn who_types_is_each_address_once_in_the_order_they_started() {
        let now = Instant::now();
        let company = Company {
            typing: vec![
                typist("bo@example.com", 1, now),
                typist("cy@example.com", 2, now),
                typist("bo@example.com", 3, now),
            ],
            ..Company::default()
        };

        assert_eq!(company.typing_now(), ["bo@example.com", "cy@example.com"]);
    }

    #[test]
    fn a_typing_refresh_a_moment_early_still_reaches_the_server() {
        let told = Instant::now();
        let early = told + TYPING_EVERY - Duration::from_millis(10);

        assert!(typing_due(true, Some(told), early));
        assert!(!typing_due(true, Some(told), told + Duration::from_secs(1)));
        assert!(typing_due(true, None, told));
        assert!(typing_due(false, Some(told), told));
        assert!(!typing_due(false, None, told));
    }

    #[test]
    fn typing_expires_when_the_first_typist_stops_counting() {
        let now = Instant::now();
        let soon = now + Duration::from_secs(2);
        let company = Company {
            typing: vec![
                typist("bo@example.com", 1, now + Duration::from_secs(5)),
                typist("cy@example.com", 2, soon),
            ],
            ..Company::default()
        };

        assert_eq!(company.typing_expires(), Some(soon));
        assert_eq!(Company::default().typing_expires(), None);
    }
}
