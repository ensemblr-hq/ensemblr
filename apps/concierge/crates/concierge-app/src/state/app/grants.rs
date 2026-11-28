//! What [`AppState`] knows about Grants: whether each works on this machine,
//! and whether a Computer use session holds back anything that widens.

use concierge_client::GrantStatus;
use concierge_core::TaskId;
use gpui::{Context, Task};

use super::AppState;
use crate::model::grants::{GrantStatuses, HELD_BACK};

impl AppState {
    /// Asks the daemon again which Grants this machine can provide. It runs
    /// on every connect and when the Main window comes back to the front,
    /// since a portal can appear or go away while the app runs.
    pub(crate) fn check_grants(&mut self, cx: &mut Context<'_, Self>) {
        self.checking_grants = self.read(
            "Grants",
            |client| async move { client.check_grants().await },
            |this| this.checking_grants = None,
            |this, statuses, cx| {
                if let Some(statuses) = statuses {
                    this.grants_checked(statuses, cx);
                }
            },
            cx,
        );
    }

    /// Takes in what the daemon said about each Grant.
    pub(crate) fn grants_checked(
        &mut self,
        statuses: Vec<GrantStatus>,
        cx: &mut Context<'_, Self>,
    ) {
        self.grant_statuses = GrantStatuses::new(statuses);
        cx.notify();
    }

    /// Whether each Grant works here, as the daemon last said.
    pub(crate) const fn grant_statuses(&self) -> &GrantStatuses {
        &self.grant_statuses
    }

    /// Records which Task uses the computer, or that none does.
    pub(crate) fn set_computer_use_session(
        &mut self,
        session: Option<TaskId>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.computer_use_session != session {
            self.computer_use_session = session;
            cx.notify();
        }
    }

    /// The Task using the computer. While one does, nothing that widens a
    /// Task's reach can be chosen, only that Task's own permission requests
    /// can be answered, and nothing that starts or changes work outside it
    /// can be asked: a message to another Task, a new Task, an Automation
    /// made, changed, turned on or run, a Folder attached. The daemon refuses
    /// the same.
    pub(crate) const fn computer_use_session(&self) -> Option<TaskId> {
        self.computer_use_session
    }

    /// Whether a Computer use session holds back anything that starts or
    /// changes work outside its Task: its pointer could reach Concierge's own
    /// windows and ask for it.
    pub(crate) const fn new_work_held_back(&self) -> bool {
        self.computer_use_session.is_some()
    }

    /// Says why, and true, while `new_work_held_back`; the request doesn't go
    /// out. The reason shows in the Main window's error notice.
    pub(crate) fn refuse_new_work(&mut self, cx: &mut Context<'_, Self>) -> bool {
        let held_back = self.new_work_held_back();
        if held_back {
            self.report(HELD_BACK.to_string(), cx);
        }
        held_back
    }

    /// What a request resolves to while `new_work_held_back`, for the ones
    /// that resolve to an answer: the reason, without a request going out.
    pub(crate) fn refused_new_work<T: 'static>(&self) -> Option<Task<Result<T, String>>> {
        self.new_work_held_back()
            .then(|| Task::ready(Err(HELD_BACK.to_string())))
    }
}
