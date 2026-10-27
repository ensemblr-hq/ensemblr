//! Picking the Account a Task goes to with its first message (ADR 0097),
//! the way its Harness is picked (ADR 0088).

use concierge_core::AccountChoice;
use concierge_event::TaskEvent;
use concierge_protocol::{Failure, FailureKind};

use super::{Actor, Conversation};
use crate::remembered::account::{TASK_IN_PROJECT, require_signed_in};
use crate::task::record;

/// Why a Task's Account can't be picked once its first message went.
const ACCOUNT_FIXED: &str = "This Task has started, so it stays in its Account. Move it to \
    another Account instead.";

impl Actor {
    /// Picks the Account the Task's first message takes it to. Refused in
    /// a Task another Account started, in a Project, once the conversation
    /// has started or a message is on its way, and for an Account this
    /// Machine isn't signed in to.
    pub(super) async fn set_account(&mut self, account: AccountChoice) -> Result<(), Failure> {
        self.refuse_not_owner("choose the Account it syncs to")?;
        if self.task.project().is_some() {
            return Err(Failure::new(FailureKind::InvalidRequest, TASK_IN_PROJECT));
        }
        if self.harness_fixed() {
            return Err(Failure::new(FailureKind::InvalidRequest, ACCOUNT_FIXED));
        }
        require_signed_in(&self.shared, account)?;
        if account == self.account() {
            return Ok(());
        }
        let task = self.task.id();
        self.record(vec![TaskEvent::AccountPicked { task, account }.into()])
            .await?;
        // The fold takes a pick only before the first message; one that
        // went meanwhile keeps the Task where it went.
        if self.account() != account {
            tracing::info!(%task, "the Task's conversation started; its Account stays");
            return Err(Failure::new(FailureKind::InvalidRequest, ACCOUNT_FIXED));
        }
        tracing::info!(%task, %account, "picked the Account a Task's first message takes it to");
        self.changed();
        Ok(())
    }

    /// Where the Task lives, or for one with no message yet, where its
    /// first message takes it. This Machine only when the store can't be
    /// read, which is logged.
    pub(super) fn account(&self) -> AccountChoice {
        let (task, project) = (self.task.id(), self.task.project());
        let started = self.conversation != Conversation::NotStarted;
        self.shared
            .store
            .read_now(|reader| record::account::task_account(reader, task, project, started))
            .unwrap_or_else(|error| {
                tracing::warn!(%task, %error, "couldn't read where a Task lives");
                AccountChoice::ThisMachineOnly
            })
    }

    /// Whether the Task's Account can still be picked, as clients are told:
    /// the same test [`Actor::set_account`] makes.
    pub(super) fn can_change_account(&self) -> bool {
        record::account::can_change_account(
            self.can_change_harness(),
            self.task.project().is_some(),
        )
    }
}
