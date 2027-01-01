//! What a permission prompt says and what the history keeps of it: the
//! reason Concierge asked, the part of the call it quotes, and the answers
//! on offer (ADR 0084).

use concierge_client::{PermissionPrompt, PromptAgent, Resolution};
use concierge_core::AskReason;
use ensemblr_lang::Msg;
use ensemblr_ui::parts::Asker;

use crate::model::{names, picker};
use crate::words::{msg, tr, tr_with};

/// The third answer on a permanent-delete prompt in Auto.
pub(crate) const ALLOW_FOR_TASK: Msg = msg("access-allow-for-task");

/// The most characters of a quoted trigger that show; the rest is cut.
const TRIGGER_CHARS: usize = 120;

/// What `agent` asks to do with `tool`, in words: "wants to run a
/// command" for Bash. A tool without everyday words goes by `shown`, the
/// name the history gives it.
pub(crate) fn asked(agent: &str, tool: &str, shown: &str) -> String {
    let args = [("agent", agent.into())];
    match tool {
        "Bash" => tr_with("access-asked-bash", &args),
        "Read" => tr_with("access-asked-read", &args),
        "Write" => tr_with("access-asked-write", &args),
        "Edit" | "MultiEdit" | "NotebookEdit" => tr_with("access-asked-edit", &args),
        "Glob" | "Grep" => tr_with("access-asked-search-files", &args),
        "WebFetch" => tr_with("access-asked-web-fetch", &args),
        "WebSearch" => tr_with("access-asked-web-search", &args),
        _ => tr_with(
            "access-asked-other",
            &[("agent", agent.into()), ("shown", shown.into())],
        ),
    }
}

/// Which of a Task's Subagents `agent` is, for a prompt or Questions of its
/// own: its Harness with that one's logo, and its work when the call that
/// started it gave any.
pub(crate) fn asker(agent: &PromptAgent) -> Asker {
    let harness = agent.harness.to_string();
    let text = match &agent.description {
        Some(description) => tr_with(
            "access-asker-at-work",
            &[
                ("harness", harness.into()),
                ("description", description.into()),
            ],
        ),
        None => tr_with("access-asker", &[("harness", harness.into())]),
    };
    Asker {
        text: text.into(),
        mark: picker::mark(agent.harness),
    }
}

/// What a prompt opens with, before the tool's details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PromptWhy {
    /// The sentence naming the reason.
    pub(crate) sentence: String,
    /// The part of the call that made it ask, cut to fit a line or two.
    pub(crate) trigger: Option<String>,
    /// What "Allow for the rest of this Task" would allow, when the prompt
    /// offers that answer: the deleting program or the MCP tool.
    pub(crate) allow_for_task: Option<String>,
}

impl PromptWhy {
    pub(crate) fn of(prompt: &PermissionPrompt) -> Self {
        Self {
            sentence: names::ask_reason(prompt.why).to_owned(),
            trigger: prompt.trigger.as_deref().and_then(cut),
            allow_for_task: prompt.allow_for_task.clone(),
        }
    }

    /// What the third answer's tooltip says it allows.
    pub(crate) fn allow_for_task_note(&self) -> Option<String> {
        self.allow_for_task
            .as_ref()
            .map(|deleter| tr_with("access-allow-every-note", &[("deleter", deleter.into())]))
    }

    /// The lasting allow's label: what it covers when that is short enough
    /// for a button, `Allow every "rm" in this Task`; otherwise the plain label,
    /// the line above the answers naming it in full.
    pub(crate) fn allow_for_task_label(&self) -> String {
        match &self.allow_for_task {
            Some(what) if what.chars().count() <= LABEL_SCOPE => {
                tr_with("access-allow-every", &[("what", what.into())])
            }
            _ => ALLOW_FOR_TASK.into(),
        }
    }
}

/// The longest scope the lasting allow's button names itself.
const LABEL_SCOPE: usize = 16;

/// A prompt that ended, as one line of the Task's history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PermissionLine {
    /// Why it asked.
    why: AskReason,
    /// The part of the call it quoted.
    pub(crate) trigger: Option<String>,
    /// The program an "Allowed for the rest of this Task" covers.
    deleter: Option<String>,
    /// How it ended.
    pub(crate) resolution: Resolution,
}

impl PermissionLine {
    /// The line for a prompt that asked because of `why`, quoting `trigger`
    /// and naming `deleter` when its lasting allow covers a program, and
    /// ended as `resolution`.
    pub(crate) fn new(
        why: AskReason,
        trigger: Option<&str>,
        deleter: Option<&str>,
        resolution: Resolution,
    ) -> Self {
        Self {
            why,
            trigger: trigger.and_then(cut),
            deleter: deleter.map(str::to_owned),
            resolution,
        }
    }

    /// The sentence naming the reason it asked, in the language on screen
    /// now.
    pub(crate) fn sentence(&self) -> &'static str {
        names::ask_reason(self.why)
    }

    /// How it ended, in the language on screen now: "Allowed", "Denied" and
    /// so on.
    pub(crate) fn outcome(&self) -> String {
        match (self.resolution, self.deleter.as_deref()) {
            (Resolution::Allowed, _) => tr("access-outcome-allowed").to_owned(),
            (Resolution::AllowedForTask, Some(deleter)) => tr_with(
                "access-outcome-allowed-for-task-named",
                &[("deleter", deleter.into())],
            ),
            (Resolution::AllowedForTask, None) => tr("access-outcome-allowed-for-task").to_owned(),
            (Resolution::Denied, _) => tr("access-outcome-denied").to_owned(),
            (Resolution::Withdrawn, _) => tr("access-outcome-withdrawn").to_owned(),
        }
    }
}

/// The first line of `trigger`, cut at a character boundary with an
/// ellipsis when it is long; `None` when nothing is left.
fn cut(trigger: &str) -> Option<String> {
    let line = trigger
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?;
    let more_lines = trigger
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count()
        > 1;
    if line.chars().count() <= TRIGGER_CHARS {
        return Some(if more_lines {
            format!("{line} …")
        } else {
            line.to_owned()
        });
    }
    let head: String = line.chars().take(TRIGGER_CHARS).collect();
    Some(format!("{}…", head.trim_end()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_lasting_allow_names_a_short_scope_and_keeps_its_label_for_a_long_one() {
        let why = |scope: &str| PromptWhy {
            sentence: String::new(),
            trigger: None,
            allow_for_task: Some(scope.to_owned()),
        };
        assert_eq!(
            why("rm").allow_for_task_label(),
            "Allow every \"rm\" in this Task"
        );
        assert_eq!(
            why("claude.ai Slack send_message").allow_for_task_label(),
            ALLOW_FOR_TASK
        );
    }

    #[test]
    fn a_known_tool_is_asked_for_in_words_and_any_other_by_name() {
        assert_eq!(
            super::asked("Claude", "Bash", "Bash"),
            "Claude wants to run a command"
        );
        assert_eq!(
            super::asked("Codex", "mcp__slack__send", "Slack send"),
            "Codex wants to use Slack send"
        );
    }

    use concierge_client::{PermissionPrompt, Resolution};
    use concierge_core::AskReason;

    use super::{ALLOW_FOR_TASK, PermissionLine, PromptWhy};

    fn prompt(
        why: AskReason,
        trigger: Option<&str>,
        allow_for_task: Option<&str>,
    ) -> PermissionPrompt {
        PermissionPrompt {
            request: "r1".to_owned(),
            tool: "Bash".to_owned(),
            display_name: None,
            description: None,
            input: "{}".to_owned(),
            reason: None,
            blocked_path: None,
            why,
            trigger: trigger.map(str::to_owned),
            allow_for_task: allow_for_task.map(str::to_owned),
            agent: None,
        }
    }

    #[test]
    fn a_prompt_opens_with_the_reason_and_quotes_the_trigger() {
        let why = PromptWhy::of(&prompt(
            AskReason::PermanentDelete,
            Some("rm -rf old"),
            None,
        ));
        assert_eq!(why.sentence, "This permanently deletes files.");
        assert_eq!(why.trigger.as_deref(), Some("rm -rf old"));
    }

    #[test]
    fn a_prompt_without_a_trigger_quotes_nothing() {
        let why = PromptWhy::of(&prompt(AskReason::OutsideAccessLevel, None, None));
        assert_eq!(
            why.sentence,
            "This reaches outside the Task's Access level."
        );
        assert_eq!(why.trigger, None);
        let blank = PromptWhy::of(&prompt(AskReason::OutsideAccessLevel, Some("  \n "), None));
        assert_eq!(blank.trigger, None);
    }

    #[test]
    fn the_third_answer_is_offered_only_when_the_prompt_allows_it() {
        let offered = PromptWhy::of(&prompt(AskReason::PermanentDelete, None, Some("rm")));
        assert_eq!(offered.allow_for_task.as_deref(), Some("rm"));
        assert_eq!(
            offered.allow_for_task_note().as_deref(),
            Some("Allows every later \"rm\" in this Task without asking.")
        );
        let plain = PromptWhy::of(&prompt(AskReason::PermanentDelete, None, None));
        assert_eq!(plain.allow_for_task, None);
        assert_eq!(plain.allow_for_task_note(), None);
    }

    #[test]
    fn a_long_trigger_is_cut_cleanly_on_one_line() {
        let long = format!("rm {}", "a".repeat(300));
        let why = PromptWhy::of(&prompt(AskReason::PermanentDelete, Some(&long), None));
        let shown = why.trigger.unwrap();
        assert!(shown.ends_with('…'));
        assert_eq!(shown.chars().count(), 121);
        assert!(!shown.contains('\n'));
    }

    #[test]
    fn a_multi_line_trigger_shows_its_first_line_and_says_there_is_more() {
        let why = PromptWhy::of(&prompt(
            AskReason::PermanentDelete,
            Some("rm one\nrm two"),
            None,
        ));
        assert_eq!(why.trigger.as_deref(), Some("rm one …"));
    }

    #[test]
    fn each_way_a_prompt_ends_reads_as_one_line() {
        let line = |resolution, deleter| {
            PermissionLine::new(
                AskReason::PermanentDelete,
                Some("rm -rf old"),
                deleter,
                resolution,
            )
        };
        assert_eq!(line(Resolution::Allowed, None).outcome(), "Allowed");
        assert_eq!(line(Resolution::Denied, None).outcome(), "Denied");
        assert_eq!(line(Resolution::Withdrawn, None).outcome(), "Withdrawn");
        assert_eq!(
            line(Resolution::AllowedForTask, Some("rm")).outcome(),
            "Allowed \"rm\" for the rest of this Task"
        );
        assert_eq!(
            line(Resolution::AllowedForTask, None).outcome(),
            "Allowed for the rest of this Task"
        );
        let allowed = line(Resolution::Allowed, None);
        assert_eq!(allowed.sentence(), "This permanently deletes files.");
        assert_eq!(allowed.trigger.as_deref(), Some("rm -rf old"));
    }
}
