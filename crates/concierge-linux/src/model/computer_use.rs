//! Computer use as this UI hosts it, as plain data: the consent questions
//! waiting for the user and the overlays that must be on screen (ADR 0008,
//! ADR 0022).
//!
//! The daemon runs every session. This folds what it says into what the
//! consent prompts and overlays show, and remembers what the user already
//! answered so nothing is sent twice.

use std::collections::{HashMap, HashSet};

use concierge_client::{ComputerUseState, ConsentRequest, Update};
use concierge_core::TaskId;

/// The default kill-switch shortcut the daemon binds. The user can rebind it
/// in the desktop's shortcut settings, and the daemon doesn't say what it is
/// now, so the overlay names the default.
pub(crate) const KILL_SWITCH: &str = "Ctrl+Alt+Shift+Esc";

/// Something the host asks of the daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HostRequest {
    /// The user answered a consent question.
    Answer {
        task: TaskId,
        request: String,
        allow: bool,
    },
    /// The overlay for `task` is on screen.
    OverlayShown { task: TaskId },
    /// The user pressed Stop on the overlay for `task`.
    Stop { task: TaskId },
}

/// The consent questions and overlays, as the daemon last described them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ComputerUse {
    /// The questions waiting, oldest first.
    consents: Vec<ConsentRequest>,
    /// The Tasks whose overlay must be visible, in the order they started.
    overlays: Vec<TaskId>,
    /// Overlays the daemon asked for and hasn't been told are shown.
    unacknowledged: HashSet<TaskId>,
    /// Questions answered and not yet closed.
    answering: HashSet<String>,
    /// Sessions the user stopped whose overlay is still up.
    stopping: HashSet<TaskId>,
    /// Why a request about a Task failed, until the next one.
    errors: HashMap<TaskId, String>,
}

impl ComputerUse {
    /// Starts over from what the daemon has when this UI registers. The
    /// overlays it lists were already acknowledged by whoever hosted them.
    pub(crate) fn registered(&mut self, state: ComputerUseState) {
        *self = Self {
            consents: state.consents,
            overlays: state
                .overlays
                .into_iter()
                .map(|overlay| overlay.task)
                .collect(),
            ..Self::default()
        };
    }

    /// The registration is gone, and with it every question and session: the
    /// daemon stops them all when no host is left.
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Takes in one update. Others than Computer use's are ignored.
    pub(crate) fn apply(&mut self, update: Update) {
        match update {
            Update::ComputerUseConsent { task, request } => {
                if !self.consents.iter().any(|asked| asked.request == request) {
                    self.consents.push(ConsentRequest { task, request });
                }
            }
            Update::ComputerUseConsentResolved { request, .. } => self.close_consent(&request),
            Update::ComputerUseOverlay {
                task,
                visible: true,
                ..
            } => {
                if !self.overlays.contains(&task) {
                    self.overlays.push(task);
                }
                self.unacknowledged.insert(task);
            }
            Update::ComputerUseOverlay {
                task,
                visible: false,
                ..
            } => {
                self.overlays.retain(|shown| *shown != task);
                self.unacknowledged.remove(&task);
                self.stopping.remove(&task);
                self.errors.remove(&task);
            }
            _ => {}
        }
    }

    /// The request answering `request` of `task`, or `None` when it is
    /// closed or already answered.
    pub(crate) fn answer(
        &mut self,
        task: TaskId,
        request: &str,
        allow: bool,
    ) -> Option<HostRequest> {
        let open = self
            .consents
            .iter()
            .any(|asked| asked.task == task && asked.request == request);
        (open && self.answering.insert(request.to_owned())).then(|| {
            self.errors.remove(&task);
            HostRequest::Answer {
                task,
                request: request.to_owned(),
                allow,
            }
        })
    }

    /// The daemon took the answer to `request`: its prompt closes.
    pub(crate) fn answered(&mut self, request: &str) {
        self.close_consent(request);
    }

    /// The answer to `request` didn't reach the daemon; it can be given
    /// again.
    pub(crate) fn answer_failed(&mut self, task: TaskId, request: &str, error: String) {
        self.answering.remove(request);
        self.errors.insert(task, error);
    }

    /// The acknowledgement owed for `task`'s overlay, now that it is drawn,
    /// or `None` when none is owed.
    pub(crate) fn shown(&mut self, task: TaskId) -> Option<HostRequest> {
        self.unacknowledged
            .remove(&task)
            .then_some(HostRequest::OverlayShown { task })
    }

    /// The request that stops `task`'s session, or `None` when there is no
    /// overlay for it or Stop is already on its way. The overlay stays up
    /// until the daemon says the session ended.
    pub(crate) fn stop(&mut self, task: TaskId) -> Option<HostRequest> {
        (self.overlays.contains(&task) && self.stopping.insert(task)).then(|| {
            self.errors.remove(&task);
            HostRequest::Stop { task }
        })
    }

    /// Stop didn't reach the daemon; it can be pressed again.
    pub(crate) fn stop_failed(&mut self, task: TaskId, error: String) {
        self.stopping.remove(&task);
        self.errors.insert(task, error);
    }

    /// Records why a request about `task` failed.
    pub(crate) fn failed(&mut self, task: TaskId, error: String) {
        self.errors.insert(task, error);
    }

    fn close_consent(&mut self, request: &str) {
        self.consents.retain(|asked| asked.request != request);
        self.answering.remove(request);
    }

    pub(crate) fn consents(&self) -> &[ConsentRequest] {
        &self.consents
    }

    pub(crate) fn overlays(&self) -> &[TaskId] {
        &self.overlays
    }

    pub(crate) fn is_answering(&self, request: &str) -> bool {
        self.answering.contains(request)
    }

    pub(crate) fn is_stopping(&self, task: TaskId) -> bool {
        self.stopping.contains(&task)
    }

    pub(crate) fn error(&self, task: TaskId) -> Option<&str> {
        self.errors.get(&task).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use concierge_client::{ComputerUseState, ConsentRequest, OverlayInfo, Update};
    use concierge_core::TaskId;

    use super::{ComputerUse, HostRequest};

    fn task(n: u8) -> TaskId {
        format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
            .parse()
            .unwrap()
    }

    fn asked(n: u8, request: &str) -> Update {
        Update::ComputerUseConsent {
            task: task(n),
            request: request.to_owned(),
        }
    }

    #[test]
    fn a_question_is_answered_once_and_closes_when_the_daemon_takes_it() {
        let mut host = ComputerUse::default();
        host.apply(asked(1, "c1"));

        assert_eq!(
            host.answer(task(1), "c1", true),
            Some(HostRequest::Answer {
                task: task(1),
                request: "c1".to_owned(),
                allow: true,
            })
        );
        assert_eq!(host.answer(task(1), "c1", false), None);
        host.answered("c1");

        assert_eq!(host.consents(), []);
        assert!(!host.is_answering("c1"));
    }

    #[test]
    fn an_answer_that_failed_can_be_given_again_and_says_why() {
        let mut host = ComputerUse::default();
        host.apply(asked(1, "c1"));
        host.answer(task(1), "c1", true);

        host.answer_failed(task(1), "c1", "lost the connection".to_owned());

        assert_eq!(host.error(task(1)), Some("lost the connection"));
        assert!(host.answer(task(1), "c1", true).is_some());
        assert_eq!(host.error(task(1)), None);
    }

    #[test]
    fn a_question_closed_elsewhere_closes_here_and_cant_be_answered() {
        let mut host = ComputerUse::default();
        host.apply(asked(1, "c1"));
        host.apply(asked(1, "c1"));
        assert_eq!(host.consents().len(), 1);

        host.apply(Update::ComputerUseConsentResolved {
            task: task(1),
            request: "c1".to_owned(),
        });

        assert_eq!(host.consents(), []);
        assert_eq!(host.answer(task(1), "c1", true), None);
    }

    #[test]
    fn an_overlay_is_acknowledged_once_and_hides_when_the_session_ends() {
        let mut host = ComputerUse::default();
        host.apply(Update::ComputerUseOverlay {
            task: task(1),
            visible: true,
            kill_switch: None,
        });

        assert_eq!(
            host.shown(task(1)),
            Some(HostRequest::OverlayShown { task: task(1) })
        );
        assert_eq!(host.shown(task(1)), None);

        host.apply(Update::ComputerUseOverlay {
            task: task(1),
            visible: false,
            kill_switch: None,
        });
        assert_eq!(host.overlays(), []);
    }

    #[test]
    fn stop_goes_out_once_and_the_overlay_stays_until_the_session_ends() {
        let mut host = ComputerUse::default();
        assert_eq!(host.stop(task(1)), None);
        host.apply(Update::ComputerUseOverlay {
            task: task(1),
            visible: true,
            kill_switch: None,
        });

        assert_eq!(
            host.stop(task(1)),
            Some(HostRequest::Stop { task: task(1) })
        );
        assert_eq!(host.stop(task(1)), None);
        assert_eq!(host.overlays(), [task(1)]);

        host.stop_failed(task(1), "lost the connection".to_owned());
        assert!(host.stop(task(1)).is_some());
    }

    #[test]
    fn registering_starts_from_the_daemons_state_and_owes_no_acknowledgement() {
        let mut host = ComputerUse::default();
        host.apply(asked(3, "old"));

        host.registered(ComputerUseState {
            consents: vec![ConsentRequest {
                task: task(1),
                request: "c1".to_owned(),
            }],
            overlays: vec![OverlayInfo {
                task: task(2),
                kill_switch: None,
            }],
        });

        assert_eq!(host.consents().len(), 1);
        assert_eq!(host.overlays(), [task(2)]);
        assert_eq!(host.shown(task(2)), None);
    }

    #[test]
    fn losing_the_registration_closes_every_question_and_overlay() {
        let mut host = ComputerUse::default();
        host.apply(asked(1, "c1"));
        host.apply(Update::ComputerUseOverlay {
            task: task(2),
            visible: true,
            kill_switch: None,
        });

        host.clear();

        assert_eq!(host.consents(), []);
        assert_eq!(host.overlays(), []);
    }
}
