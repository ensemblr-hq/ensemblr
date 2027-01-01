//! The shell commands that hold the turn, and the user's move of one to the
//! background (ADR 0329).

use ensemblr_harness::{BackgroundKind, ContentBlock, Event};
use ensemblr_protocol::Failure;

use super::{Activity, Actor};

impl Activity {
    /// Notes that no call waits any more for the shells whose results `event`
    /// carries. Their details stay, for a move reported after the result.
    pub(super) fn note_returned(&mut self, event: &Event) {
        let Event::User(message) = event else {
            return;
        };
        for content in &message.message.content {
            let ContentBlock::ToolResult { tool_use_id, .. } = content else {
                continue;
            };
            let returned = self.foreground.iter_mut().find(|row| {
                row.task.kind == BackgroundKind::Shell
                    && row.task.call.as_ref() == Some(tool_use_id)
            });
            if let Some(row) = returned {
                row.task.call = None;
                let id = row.task.id.clone();
                self.hand_over_command(tool_use_id, &id);
            }
        }
    }

    /// Lists the calls whose shell commands the Harness runs in the foreground
    /// and can move. Returns whether the list changed.
    pub(super) fn list_foreground(&mut self) -> bool {
        let calls = if self.view.capabilities.move_to_background {
            self.foreground
                .iter()
                .filter(|row| row.task.kind == BackgroundKind::Shell)
                .filter_map(|row| row.task.call.clone())
                .collect()
        } else {
            Vec::new()
        };
        let changed = self.view.foreground_calls != calls;
        self.view.foreground_calls = calls;
        changed
    }
}

impl Actor {
    /// Moves the foreground command of the tool call `call` to the background.
    /// A command that already ended or moved is done, and so is one the Harness
    /// doesn't find: the turn is left alone.
    ///
    /// # Errors
    ///
    /// [`Failure::Unsupported`] when the Harness can't move one, and the
    /// Harness's refusal or a failed request.
    pub(super) async fn move_to_background(&mut self, call: &str) -> Result<(), Failure> {
        if !self.session.capabilities().move_to_background {
            return Err(Failure::Unsupported);
        }
        if !self
            .activity
            .view
            .foreground_calls
            .iter()
            .any(|known| known == call)
        {
            return Ok(());
        }
        match self.session.move_to_background(call).await {
            Ok(moved) => {
                tracing::debug!(session = %self.out.id, call, moved, "asked for a move to the background");
                Ok(())
            }
            Err(error) => self.turn_request_failed(&error),
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::HarnessId;
    use ensemblr_core::terminal::Redactor;
    use ensemblr_harness::{Background, BackgroundStarted, BackgroundStatus, Event};
    use ensemblr_protocol::SessionCapabilities;
    use serde_json::json;
    use tokio::time::Instant;

    use super::super::tests::call;
    use super::super::{Activity, Update};

    /// The task `id` of `kind`, started in the foreground by the call `call`.
    fn foreground(id: &str, kind: &str, call: &str) -> Event {
        Event::Background(Background::Started(BackgroundStarted {
            id: id.to_owned(),
            run_id: None,
            call: Some(call.to_owned()),
            kind: kind.to_owned(),
            is_backgrounded: Some(false),
            description: "Render".to_owned(),
            extra: serde_json::Map::new(),
        }))
    }

    /// The patch that moves the task `id` to the background.
    fn moved(id: &str) -> Event {
        Event::Background(Background::Updated {
            id: id.to_owned(),
            run_id: None,
            status: None,
            is_backgrounded: Some(true),
            error: None,
        })
    }

    /// The result of the call `call`.
    fn returned(call: &str) -> Event {
        let message = json!({
            "message": {"role": "user", "content": [
                {"type": "tool_result", "tool_use_id": call, "content": "done"}
            ]}
        });
        Event::User(serde_json::from_value(message).unwrap())
    }

    /// A registry of a Harness that can move a command when `can_move`.
    fn registry(can_move: bool) -> Activity {
        let capabilities = SessionCapabilities {
            move_to_background: can_move,
            ..SessionCapabilities::default()
        };
        Activity::new(HarnessId::ClaudeCode, capabilities)
    }

    #[test]
    fn a_shell_that_holds_the_turn_is_listed_until_it_moves_or_returns() {
        let now = Instant::now();
        let mut activity = registry(true);
        assert_eq!(
            activity.observe(&foreground("a", "local_bash", "call-a"), now),
            Update::Immediate
        );
        activity.observe(&foreground("b", "local_bash", "call-b"), now);
        activity.observe(&foreground("c", "local_agent", "call-c"), now);
        assert_eq!(activity.view.foreground_calls, ["call-a", "call-b"]);

        assert_eq!(activity.observe(&moved("a"), now), Update::Immediate);
        assert_eq!(activity.view.foreground_calls, ["call-b"]);
        let task = &activity.view.background[0].task;
        assert_eq!(
            (task.id.as_str(), task.status),
            ("a", BackgroundStatus::Running)
        );

        assert_eq!(
            activity.observe(&returned("call-b"), now),
            Update::Immediate
        );
        assert_eq!(activity.view.foreground_calls, Vec::<String>::new());
    }

    #[test]
    fn a_move_reported_after_the_result_still_finds_the_shells_details() {
        let now = Instant::now();
        let mut activity = registry(true);
        activity.observe(&call("call-a", "just render"), now);
        activity.observe(&foreground("a", "local_bash", "call-a"), now);
        activity.observe(&returned("call-a"), now);
        assert_eq!(activity.view.foreground_calls, Vec::<String>::new());

        assert_eq!(activity.observe(&moved("a"), now), Update::Immediate);
        let task = &activity.view.background[0].task;
        assert_eq!(task.description, "Render");
        assert!(task.started_at.is_some());
        let command = activity.command_of(task, &Redactor::default());
        assert_eq!(command.as_deref(), Some("just render"));
    }

    #[test]
    fn a_harness_that_cannot_move_lists_nothing() {
        let mut activity = registry(false);
        let update = activity.observe(&foreground("a", "local_bash", "call-a"), Instant::now());
        assert_eq!(update, Update::None);
        assert_eq!(activity.view.foreground_calls, Vec::<String>::new());
    }
}
