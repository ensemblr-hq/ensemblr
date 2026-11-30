//! The snapshot and the UI's transient interaction state.

use ensemblr_base::build::UpdatePolicy;
use ensemblr_base::update::{UpdateBlocked, UpdateRestart, UpdateSnapshot, UpdateState};

/// The presentation identity of a notice, independent of its progress or retry state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeKey {
    Restart(u64),
    Version(String),
    Unversioned(UpdateBlocked),
}

/// A reply that needs explicit approval for the version originally requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Approval {
    pub(super) id: u64,
    pub(super) count: usize,
    question: u64,
}

impl Approval {
    /// The identity of the live question.
    #[must_use]
    pub const fn id(self) -> u64 {
        self.id
    }

    /// The number of running items shown in this question.
    #[must_use]
    pub const fn count(self) -> usize {
        self.count
    }

    /// Identifies the dialog, including when more work changes its approval.
    #[must_use]
    pub const fn question(self) -> u64 {
        self.question
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Action {
    Request(u64),
    Restart(u64),
    AwaitingQuestion(u64),
    Confirm { id: u64, version: String },
    Refreshing,
}

/// Feedback for an action when the refreshed snapshot has no more specific message.
#[derive(Debug)]
pub enum Feedback {
    Changed,
    Unavailable,
    InstallFailed { version: String },
    RequestFailed(String),
    RestartUnconfirmed,
}

#[derive(Debug, Default)]
/// The last daemon snapshot and the interaction state of its update controls.
pub struct Model {
    pub(super) snapshot: Option<UpdateSnapshot>,
    pub(super) disconnected: bool,
    /// The displayed switch value and its save error, kept through status-only changes.
    preference_error: Option<(bool, String)>,
    restart_result: Option<(u64, Feedback)>,
    question: Option<(String, Approval)>,
    action: Option<Action>,
    sequence: u64,
    dismissed: Vec<NoticeKey>,
    quitting: bool,
}

impl Model {
    /// The latest local snapshot, if any.
    #[must_use]
    pub const fn snapshot(&self) -> Option<&UpdateSnapshot> {
        self.snapshot.as_ref()
    }

    /// Whether the last local connection ended.
    #[must_use]
    pub const fn disconnected(&self) -> bool {
        self.disconnected
    }

    /// A refusal to save the automatic update preference.
    #[must_use]
    pub fn preference_feedback(&self) -> Option<&str> {
        self.preference_error
            .as_ref()
            .map(|(_, error)| error.as_str())
    }

    /// Replaces the current snapshot and invalidates approval when its version is no longer ready.
    pub fn replace(&mut self, snapshot: UpdateSnapshot) {
        if self
            .preference_error
            .as_ref()
            .is_some_and(|(enabled, _)| *enabled != snapshot.automatic_updates)
        {
            self.preference_error = None;
        }
        if self.snapshot.as_ref() != Some(&snapshot) {
            if let UpdateState::Failed { reason } = &snapshot.state {
                tracing::warn!(%reason, "application update status failed");
            }
            if let Some(reason) = &snapshot.last_install_error {
                tracing::warn!(%reason, "application update install can be retried");
            }
        }
        self.snapshot = Some(snapshot);
        self.disconnected = false;
        if matches!(self.action, Some(Action::Confirm { .. }))
            && let Some((version, approval)) = &self.question
            && self.ready() != Some(version)
        {
            self.cancel(*approval);
        }
    }

    /// Invalidates the previous connection's controls but keeps an unanswered restart.
    pub fn disconnect(&mut self) {
        self.forget_snapshot();
        if !self.restart_pending() {
            self.action = None;
        }
        self.question = None;
    }

    /// Hides an unavailable snapshot before applying any reply already received.
    pub(super) fn forget_snapshot(&mut self) {
        self.snapshot = None;
        self.disconnected = true;
        self.preference_error = None;
        if matches!(self.action, Some(Action::Confirm { .. }))
            && let Some((_, approval)) = &self.question
        {
            self.cancel(*approval);
        }
    }

    /// Returns the daemon's policy, or the policy compiled into this app before it answers.
    #[must_use]
    pub fn policy(&self) -> UpdatePolicy {
        self.snapshot
            .as_ref()
            .map_or(UpdatePolicy::built(), |snapshot| snapshot.policy)
    }

    /// Returns the switch value if this snapshot supports it.
    #[must_use]
    pub fn automatic(&self) -> Option<bool> {
        let snapshot = self.snapshot.as_ref()?;
        (snapshot.policy == UpdatePolicy::SelfUpdating
            && snapshot.state != UpdateState::Unsupported)
            .then_some(snapshot.automatic_updates)
    }

    /// Returns the exact staged release that can be requested from the current connection.
    #[must_use]
    pub fn ready(&self) -> Option<&str> {
        if self.automatic() == Some(true)
            && let UpdateState::Ready { version } = &self.snapshot.as_ref()?.state
        {
            return Some(version);
        }
        None
    }

    /// Returns only the daemon's link for a blocked copy that needs a download.
    #[must_use]
    pub fn download(&self) -> Option<&str> {
        if self.automatic() == Some(true)
            && let UpdateState::Blocked {
                reason,
                release_url,
                ..
            } = &self.snapshot.as_ref()?.state
            && *reason != UpdateBlocked::Translocated
        {
            return release_url.as_deref();
        }
        None
    }

    /// Returns the active result or update notice and its independent dismissal key.
    #[must_use]
    pub fn notice(&self) -> Option<(Option<&UpdateState>, NoticeKey)> {
        if let Some((id, _)) = &self.restart_result {
            return Some((
                self.snapshot.as_ref().map(|snapshot| &snapshot.state),
                NoticeKey::Restart(*id),
            ));
        }
        let snapshot = self.snapshot.as_ref()?;
        if self.automatic() != Some(true) {
            return None;
        }
        let key = match &snapshot.state {
            UpdateState::Ready { version } => NoticeKey::Version(version.clone()),
            UpdateState::Blocked {
                reason, version, ..
            } => version
                .as_ref()
                .map_or(NoticeKey::Unversioned(*reason), |version| {
                    NoticeKey::Version(version.clone())
                }),
            _ => return None,
        };
        (!self.dismissed.contains(&key)).then_some((Some(&snapshot.state), key))
    }

    /// Remembers the dismissed offer `key` for the lifetime of this app.
    pub fn dismiss(&mut self, key: NoticeKey) {
        if let NoticeKey::Restart(id) = key {
            if self
                .restart_result
                .as_ref()
                .is_some_and(|(shown, _)| *shown == id)
            {
                self.restart_result = None;
            }
            return;
        }
        if !self.dismissed.contains(&key) {
            self.dismissed.push(key);
        }
    }

    /// Returns the last restart result until the user dismisses it.
    #[must_use]
    pub fn restart_feedback(&self) -> Option<&Feedback> {
        self.restart_result.as_ref().map(|(_, feedback)| feedback)
    }

    /// Whether a request, confirmation, refresh or explicit quit already owns the controls.
    #[must_use]
    pub const fn busy(&self) -> bool {
        self.action.is_some() || self.quitting
    }

    /// Starts saving the preference if `enabled` differs from the displayed value.
    pub(super) fn begin_set(&mut self, enabled: bool) -> Option<u64> {
        let snapshot = self.snapshot.as_ref()?;
        if self.busy() || snapshot.state == UpdateState::Installing || self.automatic()? == enabled
        {
            return None;
        }
        self.preference_error = None;
        Some(self.next_request(Action::Request))
    }

    /// Starts a restart for `version`. An approval id only works for its live question.
    pub fn begin_restart(&mut self, version: &str, approval: Option<u64>) -> Option<u64> {
        if self.quitting || self.ready() != Some(version) {
            return None;
        }
        match (&self.action, approval) {
            (None, None) => {}
            (Some(Action::Confirm { id, version: asked }), Some(approved))
                if *id == approved && asked == version => {}
            _ => return None,
        }
        self.restart_result = None;
        Some(self.next_request(Action::Restart))
    }

    /// Reserves the next action id and records the action that owns it.
    fn next_request(&mut self, action: impl FnOnce(u64) -> Action) -> u64 {
        self.sequence = self.sequence.wrapping_add(1);
        self.action = Some(action(self.sequence));
        self.sequence
    }

    /// Whether the pending request still belongs to `id`.
    pub(super) fn owns(&self, id: u64) -> bool {
        matches!(self.action, Some(Action::Request(current) | Action::Restart(current) | Action::AwaitingQuestion(current)) if current == id)
    }

    /// Whether this app has asked its daemon to restart and is still awaiting the reply.
    #[must_use]
    pub const fn restart_pending(&self) -> bool {
        matches!(self.action, Some(Action::Restart(_)))
    }

    /// Whether quitting can use the current snapshot to defer an update.
    pub(super) const fn can_defer(&self) -> bool {
        !matches!(self.action, Some(Action::Restart(_) | Action::Refreshing))
    }

    /// Whether this app's restart or its confirmation is holding the editor.
    #[must_use]
    pub const fn restart_locked(&self) -> bool {
        matches!(
            self.action,
            Some(Action::Restart(_) | Action::AwaitingQuestion(_) | Action::Confirm { .. })
        )
    }

    /// Records the count reply while refreshing the snapshot for the question.
    pub(super) fn restart_replied(&mut self, id: u64) {
        self.action = Some(Action::AwaitingQuestion(id));
    }

    /// Ends the request when its reply cannot be confirmed.
    pub(super) fn restart_unconfirmed(&mut self, id: u64) {
        if self.action == Some(Action::Restart(id)) {
            self.action = None;
            self.question = None;
            self.restart_result = Some((id, Feedback::RestartUnconfirmed));
        }
    }

    /// Hides the finished install's obsolete state until its own link refreshes it.
    pub(super) fn refresh_failed_install(&mut self, version: &str) {
        if self.ready() == Some(version)
            || self
                .snapshot
                .as_ref()
                .is_some_and(|snapshot| snapshot.state == UpdateState::Installing)
        {
            self.snapshot = None;
        }
    }

    /// Applies the save result for `enabled` if `id` still owns the controls.
    pub(super) fn set_answer(&mut self, id: u64, enabled: bool, result: Result<(), String>) {
        if self.owns(id) {
            self.action = result.is_ok().then_some(Action::Refreshing);
            self.preference_error = result
                .err()
                .filter(|_| self.automatic() != Some(enabled))
                .map(|error| (!enabled, error));
        }
    }

    /// Holds the update controls until the watch replaces the prior offer or fails.
    pub(super) fn await_refresh(&mut self) {
        self.action = Some(Action::Refreshing);
    }

    /// Ends the refresh hold without changing an in-flight request or question.
    pub(super) fn refreshed(&mut self) {
        if self.action == Some(Action::Refreshing) {
            self.action = None;
        }
    }

    /// Folds the reply for the requested `version` and returns a question if still actionable.
    pub fn restart_answer(
        &mut self,
        id: u64,
        version: &str,
        result: Result<UpdateRestart, String>,
    ) -> Option<Approval> {
        if !self.owns(id) {
            return None;
        }
        self.action = None;
        let feedback = match result {
            Ok(UpdateRestart::TurnsRunning { count }) if self.ready() == Some(version) => {
                self.action = Some(Action::Confirm {
                    id,
                    version: version.to_owned(),
                });
                let question = self
                    .question
                    .as_ref()
                    .map_or(id, |(_, prior)| prior.question);
                let approval = Approval {
                    id,
                    count,
                    question,
                };
                self.question = Some((version.to_owned(), approval));
                return Some(approval);
            }
            Ok(UpdateRestart::Stale | UpdateRestart::TurnsRunning { .. }) => {
                Some(Feedback::Changed)
            }
            Ok(UpdateRestart::Unavailable) => Some(Feedback::Unavailable),
            Ok(UpdateRestart::Failed { reason }) => {
                tracing::warn!(%reason, "application update install failed");
                Some(Feedback::InstallFailed {
                    version: version.to_owned(),
                })
            }
            Err(message) => Some(Feedback::RequestFailed(message)),
            Ok(UpdateRestart::Accepted) => None,
        };
        self.question = None;
        self.restart_result = feedback.map(|feedback| (id, feedback));
        None
    }

    /// Whether the current snapshot still authorizes answering question `id` for `version`.
    #[must_use]
    pub fn approves(&self, version: &str, id: u64) -> bool {
        self.ready() == Some(version)
            && matches!(&self.action, Some(Action::Confirm { id: current, version: named }) if *current == id && named == version)
    }

    /// The approval shown by `question` and whether its buttons can act.
    #[must_use]
    pub fn question(&self, question: u64) -> Option<(Approval, bool)> {
        let (version, approval) = self.question.as_ref()?;
        (approval.question == question).then_some((*approval, self.approves(version, approval.id)))
    }

    /// Closes the indicated question without cancelling any request already sent.
    pub(super) fn cancel(&mut self, shown: Approval) {
        if let Some((_, approval)) = &self.question
            && approval.question == shown.question
        {
            if matches!(self.action, Some(Action::Confirm { id, .. }) if approval.id == id) {
                self.action = None;
            }
            self.question = None;
        }
    }

    /// Marks explicit Quit once, independently of any open notice or dialog.
    pub(super) fn begin_quit(&mut self) -> bool {
        self.question = None;
        !std::mem::replace(&mut self.quitting, true)
    }
}
