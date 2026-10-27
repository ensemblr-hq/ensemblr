//! The prompts whose turns took checkpoints, read from the timeline: the
//! ref is the record (plan §1.4), and the prompt's `UserPrompt` entry
//! names its turn's checkpoint.

use ensemblr_core::SessionId;
use ensemblr_core::checkpoint::TurnId;

use crate::shared::Shared;

/// One prompt that started a turn with a checkpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Prompt {
    /// Its Session.
    pub(crate) session: SessionId,
    /// Its entry's place.
    pub(crate) seq: u64,
    /// Its turn.
    pub(crate) turn: u32,
    /// Its text's first line, at most 120 characters.
    pub(crate) line: String,
    /// The checkpoint its turn took.
    pub(crate) checkpoint: TurnId,
}

/// The most of a prompt's first line a checkpoint shows.
const LINE_MAX: usize = 120;

/// Every prompt of `sessions` that took a checkpoint, the entries still
/// waiting for the writer's tick stored first.
pub(crate) fn of(shared: &Shared, sessions: &[SessionId]) -> Vec<Prompt> {
    crate::sessions::flush_timeline(shared);
    let read = shared.state.store().read(|sql| {
        let mut select = sql.prepare_cached(
            "SELECT seq, turn, json_extract(body, '$.kind.checkpoint'), json_extract(body, '$.kind.text')
             FROM timeline
             WHERE session = ?1 AND kind = 'user_prompt'
               AND json_extract(body, '$.kind.checkpoint') IS NOT NULL",
        )?;
        let mut prompts = Vec::new();
        for session in sessions {
            let rows = select.query_map([session.to_string()], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, u32>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            })?;
            for row in rows {
                let (seq, turn, checkpoint, text) = row?;
                let (Ok(seq), Ok(checkpoint)) = (u64::try_from(seq), checkpoint.parse()) else {
                    continue;
                };
                prompts.push(Prompt {
                    session: *session,
                    seq,
                    turn,
                    line: first_line(text.as_deref().unwrap_or_default()),
                    checkpoint,
                });
            }
        }
        Ok(prompts)
    });
    read.unwrap_or_else(|error| {
        tracing::warn!(%error, "couldn't read the prompts of a Workspace's checkpoints");
        Vec::new()
    })
}

/// `text`'s first non-blank line, cut to [`LINE_MAX`] characters.
fn first_line(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    match line.char_indices().nth(LINE_MAX) {
        Some((end, _)) => format!("{}…", line.get(..end).unwrap_or(line)),
        None => line.to_owned(),
    }
}

/// The turn `session`'s files are now as they were before, once
/// `checkpoint` is restored: its first turn that took that checkpoint or a
/// later one, else the turn after its last (another Session's turns made
/// what went).
pub(crate) fn restored_turn(prompts: &[Prompt], session: SessionId, checkpoint: TurnId) -> u32 {
    let own = prompts.iter().filter(|prompt| prompt.session == session);
    own.clone()
        .filter(|prompt| prompt.checkpoint.uuid() >= checkpoint.uuid())
        .map(|prompt| prompt.turn)
        .min()
        .unwrap_or_else(|| own.map(|prompt| prompt.turn).max().unwrap_or(0) + 1)
}

#[cfg(test)]
mod tests {
    use ensemblr_core::SessionId;
    use ensemblr_core::checkpoint::TurnId;

    use super::{Prompt, first_line, restored_turn};

    fn turn_id(n: u8) -> TurnId {
        format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{n:02x}")
            .parse()
            .unwrap()
    }

    fn session(n: u8) -> SessionId {
        format!("0192f2a0-7c1e-7d3a-9b4e-00000000{n:04x}")
            .parse()
            .unwrap()
    }

    fn prompt(session: SessionId, turn: u32, checkpoint: TurnId) -> Prompt {
        Prompt {
            session,
            seq: u64::from(turn),
            turn,
            line: String::new(),
            checkpoint,
        }
    }

    #[test]
    fn a_prompt_shows_its_first_line_cut_to_120_characters() {
        assert_eq!(
            first_line("\n  Fix the build  \nthen more"),
            "Fix the build"
        );
        let long = "é".repeat(130);
        assert_eq!(first_line(&long), format!("{}…", "é".repeat(120)));
        assert_eq!(first_line(""), "");
    }

    #[test]
    fn each_session_is_told_the_turn_its_files_went_back_before() {
        let (one, two) = (session(1), session(2));
        let prompts = [
            prompt(one, 1, turn_id(1)),
            prompt(two, 1, turn_id(2)),
            prompt(one, 2, turn_id(3)),
            prompt(one, 3, turn_id(4)),
        ];

        assert_eq!(restored_turn(&prompts, one, turn_id(3)), 2);
        assert_eq!(restored_turn(&prompts, two, turn_id(3)), 2);
        assert_eq!(restored_turn(&prompts, two, turn_id(2)), 1);
        assert_eq!(restored_turn(&prompts, session(3), turn_id(1)), 1);
    }
}
