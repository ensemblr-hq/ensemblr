//! What the timeline keeps of a background task that ended (ADR 0329).

use ensemblr_core::HarnessId;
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
            if self.commands.len() >= RECENT_TASKS
                && let Some(oldest) = self.commands.iter().position(|(call, _)| !self.runs(call))
            {
                self.commands.remove(oldest);
            }
            self.commands
                .push_back((id.clone(), normalize::kept_command(command)));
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
    /// said.
    pub(super) fn command_of(&self, task: &BackgroundTask) -> Option<String> {
        task.command
            .as_deref()
            .map(normalize::kept_command)
            .or_else(|| {
                let call = task.call.as_deref()?;
                let (_, command) = self.commands.iter().rev().find(|(id, _)| id == call)?;
                Some(command.clone())
            })
    }
}

impl Actor {
    /// What the timeline keeps of `end`, the end of `task`: its command, exit
    /// code and run time, and its output when the Harness sent that along.
    ///
    /// Codex lists a terminal only once the turn that started it is over, so
    /// the time since its start here would be short. Its own figure is used
    /// or none.
    pub(super) fn kept_run(
        &self,
        end: &BackgroundEnded,
        task: Option<&BackgroundTaskView>,
    ) -> KeptRun {
        let since_start = || {
            let started = task?.task.started_at?;
            let timed = self.out.harness != HarnessId::Codex;
            timed.then(|| u64::try_from(chrono::Utc::now().timestamp_millis() - started).ok())?
        };
        KeptRun {
            command: task.and_then(|row| self.activity.command_of(&row.task)),
            exit_code: end.exit_code,
            duration_ms: end.duration_ms.or_else(since_start),
            output: end
                .output
                .as_ref()
                .and_then(|output| self.kept_output(output)),
        }
    }
}
