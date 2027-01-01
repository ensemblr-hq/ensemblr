//! What the timeline keeps of a background task that ended (ADR 0330).

use ensemblr_core::HarnessId;
use ensemblr_core::terminal::Redactor;
use ensemblr_core::timeline::KeptRun;
use ensemblr_harness::{AssistantMessage, BackgroundEnded, BackgroundTask, ContentBlock};
use ensemblr_protocol::BackgroundTaskView;

use super::{Activity, Actor, RECENT_TASKS};
use crate::sessions::normalize::{self, Change};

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
                && let Some(oldest) = self.commands.iter().position(|(key, _)| !self.runs(key))
            {
                self.commands.remove(oldest);
            }
            let mut command = command.to_owned();
            normalize::cut_text(&mut command, normalize::TOOL_INPUT_STRING_MAX);
            self.commands.push_back((id.clone(), command));
        }
    }

    /// Keeps the command of `call` for the `run` it launched, which no longer
    /// names it once the call returned.
    pub(super) fn hand_over_command(&mut self, call: &str, run: &str) {
        if let Some((key, _)) = self.commands.iter_mut().find(|(key, _)| key == call) {
            run.clone_into(key);
        }
    }

    /// Whether the task whose command is remembered under `key` still runs.
    fn runs(&self, key: &str) -> bool {
        self.view
            .background
            .iter()
            .chain(&self.foreground)
            .any(|row| command_key(row) == key)
    }

    /// The command the task of `row` runs, when its Harness or the call that
    /// launched it said, as an entry keeps it, with the secrets of `redactor`
    /// masked.
    pub(super) fn command_of(
        &self,
        row: &BackgroundTaskView,
        redactor: &Redactor,
    ) -> Option<String> {
        let launched = || {
            let key = command_key(row);
            let (_, command) = self.commands.iter().rev().find(|(id, _)| id == key)?;
            Some(command.as_str())
        };
        let command = row.task.command.as_deref().or_else(launched)?;
        Some(normalize::kept_words(command, redactor))
    }
}

/// What the command of the task in `row` is remembered under: the call that
/// launched it, or the daemon's token of its run once that call returned.
fn command_key(row: &BackgroundTaskView) -> &str {
    row.task.call.as_deref().unwrap_or(&row.run)
}

impl Actor {
    /// Builds an Ended entry for known background work or a correlated Subagent.
    pub(in crate::sessions::actor) fn background_end(
        &self,
        end: BackgroundEnded,
    ) -> Option<Change> {
        let task = self.activity.ending_task(&end);
        let subagent = end.call.is_some() && self.gate.subagents.contains_key(&end.id);
        (task.is_some() || subagent).then(|| {
            let kept = self.kept_run(&end, task);
            normalize::background_end(end, task, subagent, kept, &self.redactor())
        })
    }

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
            command: task.and_then(|row| self.activity.command_of(row, &self.redactor())),
            exit_code: end.exit_code,
            duration_ms: end.duration_ms.or_else(|| self.ran_for(&task?.task)),
            output: end
                .output
                .as_ref()
                .and_then(|output| self.kept_output(output)),
        }
    }
}
