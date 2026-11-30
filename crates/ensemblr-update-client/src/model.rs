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
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Action {
    Request(u64),
    Confirm { id: u64, version: String },
}

/// Feedback for an action when the refreshed snapshot has no more specific message.
#[derive(Debug)]
pub enum Feedback {
    Changed,
    Unavailable,
    InstallFailed,
    RequestFailed(String),
    PreferenceFailed(String),
}

#[derive(Debug, Default)]
/// The last daemon snapshot and the interaction state of its update controls.
pub struct Model {
    pub(super) snapshot: Option<UpdateSnapshot>,
    pub(super) disconnected: bool,
    pub(super) feedback: Option<Feedback>,
    restart_result: Option<(u64, Feedback)>,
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
    pub const fn preference_feedback(&self) -> Option<&Feedback> {
        self.feedback.as_ref()
    }

    /// Replaces the current snapshot and invalidates approval when its version is no longer ready.
    pub fn replace(&mut self, snapshot: UpdateSnapshot) {
        if self.snapshot.as_ref() != Some(&snapshot) {
            self.feedback = None;
            if let UpdateState::Failed { reason } = &snapshot.state {
                tracing::warn!(%reason, "application update status failed");
            }
            if let Some(reason) = &snapshot.last_install_error {
                tracing::warn!(%reason, "application update install can be retried");
            }
        }
        self.snapshot = Some(snapshot);
        self.disconnected = false;
        if let Some(Action::Confirm { version, .. }) = &self.action
            && self.ready() != Some(version)
        {
            self.action = None;
        }
    }

    /// Clears the displayed state and requests belonging to the previous connection.
    pub fn disconnect(&mut self) {
        self.snapshot = None;
        self.disconnected = true;
        self.feedback = None;
        self.action = None;
    }

    /// Returns the daemon's policy, or the policy compiled into this app before it answers.
    pub fn policy(&self) -> UpdatePolicy {
        self.snapshot
            .as_ref()
            .map_or(UpdatePolicy::built(), |snapshot| snapshot.policy)
    }

    /// Returns the switch value if this snapshot supports it.
    pub fn automatic(&self) -> Option<bool> {
        let snapshot = self.snapshot.as_ref()?;
        (snapshot.policy == UpdatePolicy::SelfUpdating
            && snapshot.state != UpdateState::Unsupported)
            .then_some(snapshot.automatic_updates)
    }

    /// Returns the exact staged release that can be requested from the current connection.
    pub fn ready(&self) -> Option<&str> {
        if self.automatic() == Some(true)
            && let UpdateState::Ready { version } = &self.snapshot.as_ref()?.state
        {
            return Some(version);
        }
        None
    }

    /// Returns only the daemon's link for a blocked copy that needs a download.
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
    pub fn restart_feedback(&self) -> Option<&Feedback> {
        self.restart_result.as_ref().map(|(_, feedback)| feedback)
    }

    /// Whether a request, confirmation or explicit quit already owns the controls.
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
        Some(self.next_request())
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
        Some(self.next_request())
    }

    /// Reserves the next action id and clears feedback superseded by the new request.
    fn next_request(&mut self) -> u64 {
        self.sequence = self.sequence.wrapping_add(1);
        self.action = Some(Action::Request(self.sequence));
        self.feedback = None;
        self.sequence
    }

    /// Whether the pending request still belongs to `id`.
    pub(super) fn owns(&self, id: u64) -> bool {
        self.action == Some(Action::Request(id))
    }

    /// Applies the preference request's result if `id` still owns the controls.
    pub(super) fn set_answer(&mut self, id: u64, result: Result<(), String>) {
        if self.owns(id) {
            self.action = None;
            self.feedback = result.err().map(Feedback::PreferenceFailed);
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
                return Some(Approval { id, count });
            }
            Ok(UpdateRestart::Stale | UpdateRestart::TurnsRunning { .. }) => {
                Some(Feedback::Changed)
            }
            Ok(UpdateRestart::Unavailable) => Some(Feedback::Unavailable),
            Ok(UpdateRestart::Failed { reason }) => {
                tracing::warn!(%reason, "application update install failed");
                Some(Feedback::InstallFailed)
            }
            Err(message) => Some(Feedback::RequestFailed(message)),
            Ok(UpdateRestart::Accepted) => None,
        };
        self.restart_result = feedback.map(|feedback| (id, feedback));
        None
    }

    /// Whether the current snapshot still authorizes answering question `id` for `version`.
    pub fn approves(&self, version: &str, id: u64) -> bool {
        self.ready() == Some(version)
            && matches!(&self.action, Some(Action::Confirm { id: current, version: named }) if *current == id && named == version)
    }

    /// Releases the controls if `id` still owns the open question.
    pub(super) fn cancel(&mut self, id: u64) {
        if matches!(self.action, Some(Action::Confirm { id: current, .. }) if current == id) {
            self.action = None;
        }
    }

    /// Marks explicit Quit once, independently of any open notice or dialog.
    pub(super) fn begin_quit(&mut self) -> bool {
        !std::mem::replace(&mut self.quitting, true)
    }
}
