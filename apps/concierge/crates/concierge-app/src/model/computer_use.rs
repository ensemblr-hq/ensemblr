//! Computer use as this UI hosts it, as plain data: the consent questions
//! waiting for the user and the overlays that must be on screen (ADR 0008,
//! ADR 0022).
//!
//! The daemon runs every session, one at a time. This folds what it says
//! into what the consent prompts and the overlay show, and remembers what
//! the user already answered so nothing is sent twice.

use std::collections::{HashMap, HashSet};

use concierge_client::{ComputerUseState, ConsentRequest, Update};
use concierge_core::{Harness, TaskId};
use ensemblr_lang::Msg;

use crate::words::{msg, tr_with};

/// What the overlay and the prompt say stops a session before the daemon
/// has named the shortcut the desktop bound: on Linux the default it asks
/// for, which the user may have changed in the desktop's shortcut settings;
/// on macOS the keys its event tap watches for, which don't change
/// (ADR 0069).
#[cfg(not(target_os = "macos"))]
pub(crate) const KILL_SWITCH_DEFAULT: Msg = msg("setup-kill-switch-default-linux");
#[cfg(target_os = "macos")]
pub(crate) const KILL_SWITCH_DEFAULT: Msg = msg("setup-kill-switch-default-macos");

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

/// The consent prompt's question.
pub(crate) fn consent_question(harness: Harness) -> String {
    tr_with(
        "setup-computer-use-question",
        &[("agent", harness.agent().into())],
    )
}

/// What the consent prompt says about `title`, the Task asking.
pub(crate) fn consent_body(title: &str, harness: Harness) -> String {
    tr_with(
        "setup-computer-use-body",
        &[("title", title.into()), ("agent", harness.agent().into())],
    )
}

/// What the overlay says about `title`, the Task using the computer.
pub(crate) fn overlay_line(title: &str, harness: Harness) -> String {
    tr_with(
        "setup-computer-use-overlay-line",
        &[("agent", harness.agent().into()), ("title", title.into())],
    )
}

/// The consent questions and overlays, as the daemon last described them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ComputerUse {
    /// The questions waiting, oldest first.
    consents: Vec<ConsentRequest>,
    /// The Task whose overlay must be visible: the one using the computer.
    session: Option<TaskId>,
    /// The overlay the daemon asked for and hasn't been told is shown.
    unacknowledged: Option<TaskId>,
    /// The kill-switch shortcut as the daemon last named it. It outlives
    /// the session, so the next consent prompt can name it too.
    kill_switch: Option<String>,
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
        let overlay = state.overlays.into_iter().next();
        let kill_switch = overlay
            .as_ref()
            .and_then(|overlay| overlay.kill_switch.clone())
            .or_else(|| self.kill_switch.take());
        *self = Self {
            consents: state.consents,
            session: overlay.map(|overlay| overlay.task),
            kill_switch,
            ..Self::default()
        };
    }

    /// The registration is gone, and with it every question and session: the
    /// daemon stops them all when no host is left.
    pub(crate) fn clear(&mut self) {
        *self = Self {
            kill_switch: self.kill_switch.take(),
            ..Self::default()
        };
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
                kill_switch,
            } => {
                self.session = Some(task);
                self.unacknowledged = Some(task);
                if kill_switch.is_some() {
                    self.kill_switch = kill_switch;
                }
            }
            Update::ComputerUseOverlay {
                task,
                visible: false,
                ..
            } => {
                if self.session == Some(task) {
                    self.session = None;
                }
                if self.unacknowledged == Some(task) {
                    self.unacknowledged = None;
                }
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
        (self.unacknowledged == Some(task)).then(|| {
            self.unacknowledged = None;
            HostRequest::OverlayShown { task }
        })
    }

    /// The request that stops `task`'s session, or `None` when there is no
    /// overlay for it or Stop is already on its way. The overlay stays up
    /// until the daemon says the session ended.
    pub(crate) fn stop(&mut self, task: TaskId) -> Option<HostRequest> {
        (self.session == Some(task) && self.stopping.insert(task)).then(|| {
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

    /// The Task using the computer, whose overlay must be on screen.
    pub(crate) const fn session(&self) -> Option<TaskId> {
        self.session
    }

    /// The keys that stop a session, for the overlay and the prompt.
    pub(crate) fn kill_switch(&self) -> &str {
        self.kill_switch
            .as_deref()
            .unwrap_or_else(|| KILL_SWITCH_DEFAULT.get())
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
    use concierge_core::{Harness, TaskId};

    use super::{ComputerUse, HostRequest, consent_body, consent_question, overlay_line};

    #[test]
    fn the_prompts_name_the_agent_of_the_tasks_harness() {
        assert_eq!(
            consent_question(Harness::ClaudeCode),
            "Let Claude use your computer?"
        );
        assert_eq!(
            consent_question(Harness::Codex),
            "Let Codex use your computer?"
        );
        assert_eq!(
            consent_body("Notes", Harness::Codex),
            "“Notes” wants Computer use. Until this turn ends, Codex sees your screen \
             and moves the pointer, clicks and types in your apps."
        );
        assert_eq!(
            overlay_line("Notes", Harness::ClaudeCode),
            "Claude is using your computer for “Notes”"
        );
    }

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
        assert_eq!(host.session(), None);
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
        assert_eq!(host.session(), Some(task(1)));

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
        assert_eq!(host.session(), Some(task(2)));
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
        assert_eq!(host.session(), None);
    }

    #[test]
    fn the_kill_switch_the_daemon_names_is_kept_for_the_next_prompt() {
        let mut host = ComputerUse::default();
        assert_eq!(host.kill_switch(), super::KILL_SWITCH_DEFAULT);

        host.apply(Update::ComputerUseOverlay {
            task: task(1),
            visible: true,
            kill_switch: Some("Super+Escape".to_owned()),
        });
        host.apply(Update::ComputerUseOverlay {
            task: task(1),
            visible: false,
            kill_switch: None,
        });
        host.clear();

        assert_eq!(host.kill_switch(), "Super+Escape");
    }

    #[test]
    fn a_new_session_takes_the_one_overlay_slot() {
        let mut host = ComputerUse::default();
        for n in [1, 2] {
            host.apply(Update::ComputerUseOverlay {
                task: task(n),
                visible: true,
                kill_switch: None,
            });
        }

        assert_eq!(host.session(), Some(task(2)));
        assert_eq!(host.shown(task(1)), None);
        host.apply(Update::ComputerUseOverlay {
            task: task(1),
            visible: false,
            kill_switch: None,
        });
        assert_eq!(host.session(), Some(task(2)));
    }
}
