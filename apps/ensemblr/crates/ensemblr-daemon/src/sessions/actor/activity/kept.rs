//! What the timeline keeps of a background task that ended (ADR 0329).

use ensemblr_core::HarnessId;
use ensemblr_core::terminal::Redactor;
use ensemblr_core::timeline::KeptRun;
use ensemblr_harness::{AssistantMessage, BackgroundEnded, BackgroundTask, ContentBlock};
use ensemblr_protocol::BackgroundTaskView;

use super::{Activity, Actor, RECENT_TASKS};
use crate::sessions::normalize;

impl Activity {
    /// Remembers the command of each call in `message`, in the place of the
    /// oldest one that launched no task still running.
    pub(super) fn remember_commands(&mut self, message: &AssistantMessage) {
        for block in &message.message.content {
            let ContentBlock::ToolUse { id, input, .. } = block else {
                continue;
            };
            let Some(command) = input.get("command").and_then(serde_json::Value::as_str) else {
                continue;
            };
            while self.commands.len() >= RECENT_TASKS
                && let Some(oldest) = self.commands.iter().position(|(call, _)| !self.runs(call))
            {
                self.commands.remove(oldest);
            }
            let mut command = command.to_owned();
            normalize::cut_text(&mut command, normalize::TOOL_INPUT_STRING_MAX);
            self.commands.push_back((id.clone(), command));
        }
    }

    /// Whether a task that `call` launched still runs.
    fn runs(&self, call: &str) -> bool {
        self.view
            .background
            .iter()
            .chain(&self.foreground)
            .any(|row| row.task.call.as_deref() == Some(call))
    }

    /// The command `task` runs, when its Harness or the call that launched it
    /// said, as an entry keeps it, with the secrets of `redactor` masked.
    pub(super) fn command_of(&self, task: &BackgroundTask, redactor: &Redactor) -> Option<String> {
        let launched = || {
            let call = task.call.as_deref()?;
            let (_, command) = self.commands.iter().rev().find(|(id, _)| id == call)?;
            Some(command.as_str())
        };
        let command = task.command.as_deref().or_else(launched)?;
        Some(normalize::kept_command(command, redactor))
    }
}

impl Actor {
    /// What masks the Workspace's secrets in text the timeline keeps.
    pub(super) fn redactor(&self) -> Redactor {
        crate::integrations::workspace_redactor(&self.out.shared, self.out.workspace)
    }

    /// How long `task` has run, in milliseconds, when its start is known.
    ///
    /// Codex lists a terminal only once the turn that started it is over, so
    /// the time since its start here would be short, and there is none.
    pub(super) fn ran_for(&self, task: &BackgroundTask) -> Option<u64> {
        let started = task.started_at?;
        let timed = self.out.harness != HarnessId::Codex;
        timed.then(|| u64::try_from(chrono::Utc::now().timestamp_millis() - started).ok())?
    }

    /// What the timeline keeps of `end`, the end of `task`: its command, exit
    /// code and run time, which is the Harness's own figure when it gives
    /// one, and its output when the Harness sent that along.
    pub(super) fn kept_run(
        &self,
        end: &BackgroundEnded,
        task: Option<&BackgroundTaskView>,
    ) -> KeptRun {
        KeptRun {
            command: task.and_then(|row| self.activity.command_of(&row.task, &self.redactor())),
            exit_code: end.exit_code,
            duration_ms: end.duration_ms.or_else(|| self.ran_for(&task?.task)),
            output: end
                .output
                .as_ref()
                .and_then(|output| self.kept_output(output)),
        }
    }
}
