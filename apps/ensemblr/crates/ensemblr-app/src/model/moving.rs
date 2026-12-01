//! Moving a Workspace to another Environment, as plain data (phase 19, part
//! C4): where a running Move stands, and what the dialog says about a
//! Workspace once the source and the target have answered.

use ensemblr_client::move_workspace::MoveStep;
use ensemblr_client::{HarnessInfo, MoveBusy, MoveCheck};
use ensemblr_core::SessionId;

use crate::strings::moving as words;

/// A Move that runs: where it is and who it goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MoveProgress {
    /// The target's Machine.
    pub(crate) machine: String,
    /// The step it is at.
    pub(crate) step: MoveStep,
}

impl MoveProgress {
    /// A Move that has only begun to check.
    pub(crate) const fn begin(machine: String) -> Self {
        Self {
            machine,
            step: MoveStep::Checking,
        }
    }

    /// How far along it is, 0 to 1. Sending is most of the way: the
    /// package's bytes fill the middle of the bar.
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "a bar's fill needs no exact byte count"
    )]
    pub(crate) fn fraction(&self) -> f32 {
        match &self.step {
            MoveStep::Checking => 0.03,
            MoveStep::Cloning(_) => 0.08,
            MoveStep::Packing => 0.14,
            MoveStep::Sending { sent, total } => {
                let whole = (*total).max(1) as f64;
                0.18 + 0.64 * ((*sent as f64 / whole).clamp(0., 1.) as f32)
            }
            MoveStep::Unpacking => 0.86,
            MoveStep::Finishing => 0.94,
            MoveStep::Committing => 0.98,
        }
    }

    /// Whether the user can still stop it: the source's Finish is the
    /// commit point, and a Move past it only rolls forward.
    pub(crate) const fn can_cancel(&self) -> bool {
        !matches!(self.step, MoveStep::Finishing | MoveStep::Committing)
    }

    /// The step in words.
    pub(crate) fn step_text(&self) -> String {
        match &self.step {
            MoveStep::Checking => words::CHECKING_STEP.to_string(),
            MoveStep::Cloning(_) => words::CLONING_STEP.to_string(),
            MoveStep::Packing => words::PACKING_STEP.to_string(),
            MoveStep::Sending { sent, total } => {
                let percent = (*sent).saturating_mul(100) / (*total).max(1);
                words::sending_step(u32::try_from(percent.min(100)).unwrap_or(100))
            }
            MoveStep::Unpacking => words::UNPACKING_STEP.to_string(),
            MoveStep::Finishing => words::FINISHING_STEP.to_string(),
            MoveStep::Committing => words::COMMITTING_STEP.to_string(),
        }
    }

    /// A row's line: "Moving to Studio…".
    pub(crate) fn short(&self) -> String {
        words::moving_short(&self.machine)
    }

    /// What a card says: "Moving to Studio · Sending 40%".
    pub(crate) fn line(&self) -> String {
        words::moving_to(&self.machine, &self.step_text())
    }
}

/// A Move the source archived and the target hasn't confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unfinished {
    /// The Move, so its discard clears this too.
    pub(crate) mv: ensemblr_core::MoveId,
    /// The target's Machine.
    pub(crate) machine: String,
}

/// What the dialog says about one Workspace and one target.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Verdict {
    /// What runs and refuses the Move, a line each.
    pub(crate) busy: Vec<String>,
    /// Harnesses the target can't run for the Sessions that use them.
    pub(crate) warnings: Vec<String>,
    /// How much moves; `None` when something else says it can't.
    pub(crate) size: Option<String>,
    /// Why the Move can't go, apart from what is busy.
    pub(crate) blocker: Option<String>,
}

impl Verdict {
    /// Whether Move can be pressed.
    pub(crate) fn can_move(&self) -> bool {
        self.busy.is_empty() && self.blocker.is_none()
    }
}

/// What `check` (the source's answer) and `target_harnesses` (the target's)
/// say, in the dialog's lines. `sessions` names the Sessions `busy` points
/// at; `machine` is the target.
pub(crate) fn verdict(
    check: &MoveCheck,
    target_harnesses: &[HarnessInfo],
    machine: &str,
    sessions: &[(SessionId, String)],
) -> Verdict {
    let named = |id: SessionId| {
        sessions
            .iter()
            .find(|(session, _)| *session == id)
            .map(|(_, name)| name.as_str())
    };
    let busy = check
        .busy
        .iter()
        .map(|item| {
            let session = match item {
                MoveBusy::Turn { session } | MoveBusy::Queued { session, .. } => named(*session),
                _ => None,
            };
            words::busy(item, session)
        })
        .collect();
    let warnings = check
        .harnesses
        .iter()
        .filter_map(|harness| {
            let known = target_harnesses
                .iter()
                .find(|info| info.harness == *harness)
                .map(|info| &info.readiness);
            words::harness_problem(*harness, known, machine)
        })
        .collect();
    let (blocker, size) = if check.origin.is_none() {
        (Some(words::no_remote(machine)), None)
    } else if check.estimate > check.limit {
        (
            Some(words::too_large(check.estimate, check.limit, &[])),
            None,
        )
    } else {
        (None, Some(words::size(check.estimate)))
    };
    Verdict {
        busy,
        warnings,
        size,
        blocker,
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::Readiness;
    use ensemblr_core::HarnessId;

    use super::*;

    fn check() -> MoveCheck {
        MoveCheck {
            busy: Vec::new(),
            harnesses: vec![HarnessId::ClaudeCode, HarnessId::Codex],
            estimate: 120 * 1024 * 1024,
            limit: 4 * 1024 * 1024 * 1024,
            origin: Some("github.com/you/ensemblr".to_owned()),
        }
    }

    fn info(harness: HarnessId, readiness: Readiness) -> HarnessInfo {
        HarnessInfo {
            harness,
            readiness,
            program: None,
            can_branch: true,
        }
    }

    /// Returns a Harness that runs at a tested version.
    fn ready() -> Readiness {
        Readiness::Ready {
            version: "1".to_owned(),
            fit: ensemblr_client::VersionFit::Tested,
        }
    }

    fn id(n: u128) -> SessionId {
        SessionId::from_uuid(uuid::Uuid::from_u128(n))
    }

    #[test]
    fn a_clean_check_can_move_and_says_how_much() {
        let target = [
            info(HarnessId::ClaudeCode, ready()),
            info(HarnessId::Codex, ready()),
        ];
        let said = verdict(&check(), &target, "Studio", &[]);
        assert!(said.can_move());
        assert_eq!(said.size.as_deref(), Some("About 120 MB moves."));
        assert_eq!(said.warnings, Vec::<String>::new());
    }

    #[test]
    fn busy_work_is_named_by_its_session_and_blocks_the_move() {
        let mut busy = check();
        busy.busy = vec![
            MoveBusy::Turn { session: id(1) },
            MoveBusy::Queued {
                session: id(2),
                count: 2,
            },
            MoveBusy::Setup,
        ];
        let sessions = [(id(1), "Fix the picker".to_owned())];
        let said = verdict(&busy, &[], "Studio", &sessions);
        assert!(!said.can_move());
        assert_eq!(
            said.busy,
            [
                "A turn runs in Fix the picker.",
                "2 messages wait in a Session.",
                "The Setup script is running."
            ]
        );
    }

    #[test]
    fn a_signed_out_harness_warns_and_leaves_the_move_enabled() {
        let target = [
            info(HarnessId::ClaudeCode, ready()),
            info(HarnessId::Codex, Readiness::NotSignedIn),
        ];
        let said = verdict(&check(), &target, "Studio", &[]);
        assert!(said.can_move());
        assert_eq!(said.warnings.len(), 1);
        assert!(said.warnings[0].starts_with("Codex isn't signed in on Studio"));
    }

    #[test]
    fn no_remote_and_too_large_block_without_a_size() {
        let mut none = check();
        none.origin = None;
        assert!(!verdict(&none, &[], "Studio", &[]).can_move());
        let mut big = check();
        big.estimate = big.limit + 1;
        let said = verdict(&big, &[], "Studio", &[]);
        assert!(!said.can_move());
        assert_eq!(said.size, None);
    }

    #[test]
    fn progress_fills_across_the_steps_and_stops_being_cancellable_at_finish() {
        let mut progress = MoveProgress::begin("Studio".to_owned());
        let mut last = progress.fraction();
        for step in [
            MoveStep::Packing,
            MoveStep::Sending {
                sent: 50,
                total: 100,
            },
            MoveStep::Unpacking,
            MoveStep::Finishing,
            MoveStep::Committing,
        ] {
            progress.step = step;
            assert!(progress.fraction() > last);
            last = progress.fraction();
        }
        assert!(!progress.can_cancel());
        progress.step = MoveStep::Packing;
        assert!(progress.can_cancel());
        progress.step = MoveStep::Sending {
            sent: 40,
            total: 100,
        };
        assert_eq!(progress.line(), "Moving to Studio · Sending 40%");
    }
}
