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

impl FollowUp {
    /// The behaviour config.json names `word`: `steer`, `queue` or `block`.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "steer" => Some(Self::Steer),
            "queue" => Some(Self::Queue),
            "block" => Some(Self::Block),
            _ => None,
        }
    }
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
pub fn on_message(running: bool, mode: FollowUp, steer: bool) -> Disposition {
    match (running, steer, mode) {
        (false, _, _) => Disposition::Start,
        (true, true, _) | (true, false, FollowUp::Steer) => Disposition::Steer,
        (true, false, FollowUp::Queue) => Disposition::Queue,
        (true, false, FollowUp::Block) => Disposition::Refuse,
    }
}

#[cfg(test)]
mod tests {
    use super::{Disposition, FollowUp, on_message};

    #[test]
    fn a_message_starts_a_turn_unless_one_runs() {
        for mode in [FollowUp::Steer, FollowUp::Queue, FollowUp::Block] {
            for steer in [false, true] {
                assert_eq!(on_message(false, mode, steer), Disposition::Start);
            }
        }
    }

    #[test]
    fn while_a_turn_runs_the_behaviour_decides_and_a_steer_always_steers() {
        assert_eq!(on_message(true, FollowUp::Steer, false), Disposition::Steer);
        assert_eq!(on_message(true, FollowUp::Queue, false), Disposition::Queue);
        assert_eq!(
            on_message(true, FollowUp::Block, false),
            Disposition::Refuse
        );
        for mode in [FollowUp::Steer, FollowUp::Queue, FollowUp::Block] {
            assert_eq!(on_message(true, mode, true), Disposition::Steer);
        }
    }

    #[test]
    fn a_behaviour_reads_from_its_config_word() {
        for mode in [FollowUp::Steer, FollowUp::Queue, FollowUp::Block] {
            let word = serde_json::to_value(mode).unwrap();
            assert_eq!(FollowUp::from_word(word.as_str().unwrap()), Some(mode));
        }
        assert_eq!(FollowUp::from_word("interrupt"), None);
    }
}
