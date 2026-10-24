//! What a message sent while an agent works does (spec 8): config.json's
//! `app.general.followUpBehavior`, and a Steer the composer asks for.

use serde::{Deserialize, Serialize};

/// config.json's `app.general.followUpBehavior`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FollowUp {
    /// Send it into the turn that runs.
    #[default]
    Steer,
    /// Keep it, and send it as the next turn once this one ends.
    Queue,
    /// Refuse it until the turn ends.
    Block,
}

/// What the daemon did with a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Disposition {
    /// It started a turn.
    Start,
    /// It went into the turn that runs.
    Steer,
    /// It waits in the Session's queue.
    Queue,
    /// It was refused: a turn runs and the Workspace blocks follow-ups.
    Refuse,
}

/// What a message does: `running` says whether a turn runs, `mode` is the
/// configured behaviour, and `steer` says the user asked for a Steer
/// (the composer's shift-send), whatever `mode` says.
#[must_use]
#[expect(clippy::unimplemented, reason = "phase 6 step 0: Builder B implements")]
pub fn on_message(running: bool, mode: FollowUp, steer: bool) -> Disposition {
    let _ = (running, mode, steer);
    unimplemented!("phase 6, Builder B")
}
