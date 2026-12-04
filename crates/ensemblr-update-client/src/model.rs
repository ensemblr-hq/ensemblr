//! The snapshot and the UI's transient interaction state.

use ensemblr_base::build::UpdatePolicy;
use ensemblr_base::update::{UpdateBlocked, UpdateRestart, UpdateSnapshot, UpdateState};

/// The presentation identity of a notice, independent of its progress or retry state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeKey {
    Restart(u64),
    Version(String),
    Unversioned(UpdateBlocked),
    /// What the user's check, by its request id, found.
    Checked(u64),
}

/// What a check the user asked for found, when no offer says more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checked {
    /// Nothing newer than the running version.
    Current,
    /// The check couldn't read the feed or reach the daemon.
    Failed,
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

/// A check the user asked for, by request id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Check {
    /// Sent, until the daemon answers.
    Sent(u64),
    /// Answered while it still ran, until a snapshot shows it ended.
    Running(u64),
}

/// Whether `state` shows a check, or the download it found, still under way.
const fn still_checking(state: &UpdateState) -> bool {
    matches!(
        state,
        UpdateState::Checking | UpdateState::Downloading { .. }
    )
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
    /// The check the user asked for, until it ends.
    check: Option<Check>,
    /// What that check found, until dismissed.
    checked: Option<(u64, Checked)>,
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
        self.check = None;
        self.checked = None;
    }

    /// Hides an unavailable snapshot before applying any reply already received.
    pub(super) fn forget_snapshot(&mut self) {
        self.snapshot = None;
        self.disconnected = true;
        self.preference_error = None;
        if self.check_running() {
            self.check = None;
        }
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
            _ => {
                return self
                    .checked
                    .map(|(id, _)| (Some(&snapshot.state), NoticeKey::Checked(id)));
            }
        };
        (!self.dismissed.contains(&key)).then_some((Some(&snapshot.state), key))
    }

    /// Whether the user may ask for a check now: automatic updates are on,
    /// no request or question holds the controls, and the daemon is not
    /// already checking, downloading or installing.
    #[must_use]
    pub fn can_check(&self) -> bool {
        self.check.is_none()
            && !self.busy()
            && self.automatic() == Some(true)
            && self.snapshot.as_ref().is_some_and(|snapshot| {
                !matches!(
                    snapshot.state,
                    UpdateState::Checking
                        | UpdateState::Downloading { .. }
                        | UpdateState::Installing
                )
            })
    }

    /// Whether a check runs: the one the user asked for, or the daemon's own.
    #[must_use]
    pub fn checking(&self) -> bool {
        self.check.is_some()
            || self
                .snapshot
                .as_ref()
                .is_some_and(|snapshot| snapshot.state == UpdateState::Checking)
    }

    /// What the user's last check found, until its notice is dismissed.
    #[must_use]
    pub fn checked(&self) -> Option<Checked> {
        self.checked.map(|(_, checked)| checked)
    }

    /// Starts a check for the user when [`Self::can_check`] allows it. It
    /// replaces the last restart's result and shows again any offer
    /// dismissed before, so its own result is the notice that shows.
    /// Returns its request id.
    pub(super) fn begin_check(&mut self) -> Option<u64> {
        if !self.can_check() {
            return None;
        }
        self.checked = None;
        self.restart_result = None;
        self.dismissed.clear();
        self.sequence = self.sequence.wrapping_add(1);
        self.check = Some(Check::Sent(self.sequence));
        Some(self.sequence)
    }

    /// Folds `answer`, the snapshot check `id` left or its logged failure.
    /// A check the daemon answered while it still ran is followed until a
    /// snapshot shows it ended, through [`Self::observe`]. An offer the
    /// check found shows as its own notice; otherwise the result does.
    /// Returns whether it left a result to show.
    pub(super) fn check_answer(&mut self, id: u64, answer: Result<UpdateSnapshot, ()>) -> bool {
        if self.check != Some(Check::Sent(id)) {
            return false;
        }
        match answer.map(|snapshot| snapshot.state) {
            Ok(state) if still_checking(&state) => {
                self.check = Some(Check::Running(id));
                false
            }
            left => {
                self.check = None;
                self.found(id, left.ok().as_ref())
            }
        }
    }

    /// Whether the user's check was answered while it still ran, so the
    /// controls follow the daemon's snapshots to its end.
    pub(super) const fn check_running(&self) -> bool {
        matches!(self.check, Some(Check::Running(_)))
    }

    /// Replaces the snapshot as [`Self::replace`] does, and ends the user's
    /// check still running once `snapshot` shows it over. Returns that
    /// check's id when it left a result to show.
    pub(super) fn observe(&mut self, snapshot: UpdateSnapshot) -> Option<u64> {
        let state = snapshot.state.clone();
        self.replace(snapshot);
        let Some(Check::Running(id)) = self.check else {
            return None;
        };
        if still_checking(&state) {
            return None;
        }
        self.check = None;
        self.found(id, Some(&state)).then_some(id)
    }

    /// Records what check `id` found from the `state` it left, or `None`
    /// when its request failed. Returns whether that is a result to show.
    fn found(&mut self, id: u64, state: Option<&UpdateState>) -> bool {
        let found = match state {
            Some(UpdateState::Idle) => Some(Checked::Current),
            Some(UpdateState::Failed { .. }) | None => Some(Checked::Failed),
            Some(_) => None,
        };
        self.checked = found.map(|found| (id, found));
        found.is_some()
    }

    /// Remembers the dismissed offer `key` for the lifetime of this app.
    pub fn dismiss(&mut self, key: NoticeKey) {
        if let NoticeKey::Checked(id) = key {
            if self.checked.is_some_and(|(shown, _)| shown == id) {
                self.checked = None;
            }
            return;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A self-updating snapshot in `state`, with automatic updates `on`.
    fn snapshot(on: bool, state: UpdateState) -> UpdateSnapshot {
        UpdateSnapshot {
            policy: UpdatePolicy::SelfUpdating,
            automatic_updates: on,
            state,
            last_install_error: None,
        }
    }

    /// A model showing `snapshot`.
    fn showing(snapshot: UpdateSnapshot) -> Model {
        let mut model = Model::default();
        model.replace(snapshot);
        model
    }

    #[test]
    fn a_check_needs_automatic_updates_on_and_no_update_work_under_way() {
        assert!(showing(snapshot(true, UpdateState::Idle)).can_check());
        assert!(!showing(snapshot(false, UpdateState::Idle)).can_check());
        assert!(!showing(snapshot(true, UpdateState::Checking)).can_check());
        assert!(!showing(snapshot(true, UpdateState::Installing)).can_check());
        assert!(!Model::default().can_check());
        let mut model = showing(snapshot(true, UpdateState::Idle));
        assert!(model.begin_check().is_some());
        assert!(model.checking());
        assert!(model.begin_check().is_none());
    }

    #[test]
    fn a_check_that_finds_nothing_newer_says_so_until_dismissed() {
        let mut model = showing(snapshot(true, UpdateState::Idle));
        let id = model.begin_check().unwrap();
        assert!(model.check_answer(id, Ok(snapshot(true, UpdateState::Idle))));
        assert!(!model.checking());
        assert_eq!(model.checked(), Some(Checked::Current));
        let (_, key) = model.notice().unwrap();
        assert_eq!(key, NoticeKey::Checked(id));
        model.dismiss(key);
        assert_eq!(model.checked(), None);
        assert!(model.notice().is_none());
    }

    #[test]
    fn a_check_that_fails_says_so_and_one_that_finds_a_release_shows_the_offer() {
        let mut model = showing(snapshot(true, UpdateState::Idle));
        let id = model.begin_check().unwrap();
        assert!(model.check_answer(id, Err(())));
        assert_eq!(model.checked(), Some(Checked::Failed));

        let ready = UpdateState::Ready {
            version: "9.0".into(),
        };
        let mut model = showing(snapshot(true, ready.clone()));
        model.dismiss(NoticeKey::Version("9.0".into()));
        assert!(model.notice().is_none());
        let id = model.begin_check().unwrap();
        assert!(!model.check_answer(id, Ok(snapshot(true, ready))));
        assert_eq!(model.checked(), None);
        assert_eq!(
            model.notice().map(|(_, key)| key),
            Some(NoticeKey::Version("9.0".into()))
        );
    }

    #[test]
    fn a_check_still_running_when_answered_ends_with_the_snapshot_that_shows_it_over() {
        let mut model = showing(snapshot(true, UpdateState::Idle));
        let id = model.begin_check().unwrap();
        assert!(!model.check_answer(id, Ok(snapshot(true, UpdateState::Checking))));
        assert!(model.check_running());
        assert!(model.checking());
        assert_eq!(model.observe(snapshot(true, UpdateState::Checking)), None);
        let failed = UpdateState::Failed {
            reason: "feed".into(),
        };
        assert_eq!(model.observe(snapshot(true, failed)), Some(id));
        assert!(!model.checking());
        assert_eq!(model.checked(), Some(Checked::Failed));
    }

    #[test]
    fn a_check_replaces_the_last_restart_result_so_its_own_result_shows() {
        let ready = UpdateState::Ready {
            version: "9.0".into(),
        };
        let mut model = showing(snapshot(true, ready));
        let restart = model.begin_restart("9.0", None).unwrap();
        model.restart_answer(restart, "9.0", Ok(UpdateRestart::Stale));
        model.replace(snapshot(true, UpdateState::Idle));
        assert!(matches!(model.notice(), Some((_, NoticeKey::Restart(_)))));
        let id = model.begin_check().unwrap();
        assert!(model.check_answer(id, Ok(snapshot(true, UpdateState::Idle))));
        assert_eq!(
            model.notice().map(|(_, key)| key),
            Some(NoticeKey::Checked(id))
        );
    }

    #[test]
    fn a_disconnect_drops_the_check_and_its_late_answer() {
        let mut model = showing(snapshot(true, UpdateState::Idle));
        let id = model.begin_check().unwrap();
        model.disconnect();
        assert!(!model.checking());
        assert!(!model.check_answer(id, Ok(snapshot(true, UpdateState::Idle))));
        assert_eq!(model.checked(), None);
    }
}
