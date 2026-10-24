//! What a message sent while an agent works does (spec 8): config.json's
//! `app.general.followUpBehavior`, or what the composer asks for whatever
//! it says: Send now steers, Queue queues (phase 8).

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

/// What the user asked a message to do while a turn runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SendHow {
    /// What config.json's behaviour says: the composer's Send.
    #[default]
    Auto,
    /// Into the turn that runs, whatever it says: Send now.
    Steer,
    /// Into the queue, whatever it says: Queue.
    Queue,
}

/// What a message does: `running` says whether a turn runs, `mode` is the
/// configured behaviour, and `how` what the user asked for, which wins
/// over `mode`. With no turn running, any message starts one.
#[must_use]
pub const fn on_message(running: bool, mode: FollowUp, how: SendHow) -> Disposition {
    match (running, how, mode) {
        (false, _, _) => Disposition::Start,
        (true, SendHow::Steer, _) | (true, SendHow::Auto, FollowUp::Steer) => Disposition::Steer,
        (true, SendHow::Queue, _) | (true, SendHow::Auto, FollowUp::Queue) => Disposition::Queue,
        (true, SendHow::Auto, FollowUp::Block) => Disposition::Refuse,
    }
}

#[cfg(test)]
mod tests {
    use super::{Disposition, FollowUp, SendHow, on_message};

    const MODES: [FollowUp; 3] = [FollowUp::Steer, FollowUp::Queue, FollowUp::Block];

    #[test]
    fn a_message_starts_a_turn_unless_one_runs() {
        for mode in MODES {
            for how in [SendHow::Auto, SendHow::Steer, SendHow::Queue] {
                assert_eq!(on_message(false, mode, how), Disposition::Start);
            }
        }
    }

    #[test]
    fn while_a_turn_runs_the_behaviour_decides_unless_the_user_asked() {
        assert_eq!(
            on_message(true, FollowUp::Steer, SendHow::Auto),
            Disposition::Steer
        );
        assert_eq!(
            on_message(true, FollowUp::Queue, SendHow::Auto),
            Disposition::Queue
        );
        assert_eq!(
            on_message(true, FollowUp::Block, SendHow::Auto),
            Disposition::Refuse
        );
        for mode in MODES {
            assert_eq!(on_message(true, mode, SendHow::Steer), Disposition::Steer);
            assert_eq!(on_message(true, mode, SendHow::Queue), Disposition::Queue);
        }
    }

    #[test]
    fn a_behaviour_reads_from_its_config_word() {
        for mode in MODES {
            let word = serde_json::to_value(mode).unwrap();
            assert_eq!(FollowUp::from_word(word.as_str().unwrap()), Some(mode));
        }
        assert_eq!(FollowUp::from_word("interrupt"), None);
    }
}
