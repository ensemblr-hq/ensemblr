//! Which Harness a new Task starts on, and what the UI says about a Task's
//! own Harness (ADR 0087): the choice offered when more than one is
//! installed, the line for a Task whose Harness this Machine lacks, and the
//! names of the Harness's default model.

use concierge_client::{ClaudeCheck, ClaudeStatus, HarnessCheck, HarnessStatus};
use concierge_core::Harness;

use crate::words::tr_with;

/// What the model picker shows beyond the Task's own `claude`: each
/// installed Harness's models as it last offered them, and the starred
/// models, `<harness word>/<model>` (ADR 0144).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ModelLists {
    /// The starred models, in the order starred.
    pub(crate) starred: Vec<String>,
    /// Each installed Harness's models.
    pub(crate) harnesses: Vec<concierge_client::HarnessModels>,
}

/// The Harnesses this Machine has and the default for new Tasks: what a
/// new Task starts on, and what its composer offers until its first message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct NewTaskHarness {
    installed: Vec<Harness>,
    default: Option<Harness>,
    /// The Harnesses the Setup check last found installed and signed in;
    /// empty until the first check answers.
    ready: Vec<Harness>,
}

impl NewTaskHarness {
    /// Takes in what the daemon said: the installed Harnesses, Claude Code
    /// first, and the default.
    pub(crate) fn set(&mut self, installed: Vec<Harness>, default: Option<Harness>) {
        self.installed = installed;
        self.default = default;
    }

    /// Takes in which Harnesses the Setup check found ready.
    pub(crate) fn set_ready(&mut self, ready: Vec<Harness>) {
        self.ready = ready;
    }

    /// The Harnesses the picker offers: none unless there is a choice, that
    /// is, unless more than one is installed.
    pub(crate) fn offered(&self) -> &[Harness] {
        if self.installed.len() > 1 {
            &self.installed
        } else {
            &[]
        }
    }

    /// The Harness a new Task starts on, by the daemon's rule (ADR 0200):
    /// the default when it is ready, else the first ready one; where none
    /// is ready, the default or the first installed. `None` until the
    /// daemon has said which are installed.
    pub(crate) fn chosen(&self) -> Option<Harness> {
        let ready =
            |harness: &Harness| self.installed.contains(harness) && self.ready.contains(harness);
        self.default
            .filter(ready)
            .or_else(|| Harness::ALL.into_iter().find(ready))
            .or_else(|| chosen_among(self.default, &self.installed))
    }
}

/// The Harnesses the Setup check found installed and signed in, Claude Code
/// first: the app's copy of the daemon's `ready_harnesses`.
pub(crate) fn ready_among(claude: &ClaudeCheck, others: &[HarnessCheck]) -> Vec<Harness> {
    let claude = (claude.status == ClaudeStatus::Ready).then_some(Harness::ClaudeCode);
    claude
        .into_iter()
        .chain(
            others
                .iter()
                .filter(|check| check.status == HarnessStatus::Ready)
                .map(|check| check.harness),
        )
        .collect()
}

/// The Harness a new Task starts on, given the `default` and the
/// `installed` ones: the default, else Claude Code, else the first
/// installed. Settings shows this one as the default, whatever is ready.
pub(crate) fn chosen_among(default: Option<Harness>, installed: &[Harness]) -> Option<Harness> {
    default
        .into_iter()
        .chain([Harness::ClaudeCode])
        .find(|harness| installed.contains(harness))
        .or_else(|| installed.first().copied())
}

/// The Harness after `current` among `offered`, round to the first: what
/// the Quick panel's picker moves to on a click. `current` when nothing is
/// offered.
pub(crate) fn next_harness(current: Harness, offered: &[Harness]) -> Harness {
    offered
        .iter()
        .position(|harness| *harness == current)
        .map_or_else(
            || offered.first().copied(),
            |at| offered.get((at + 1) % offered.len()).copied(),
        )
        .unwrap_or(current)
}

/// What a Task view says above the composer when this Machine doesn't have
/// the Task's Harness: the history reads, but nothing can be sent.
pub(crate) fn missing_line(harness: Harness) -> String {
    tr_with(
        "main-window-harness-missing",
        &[("harness", harness.to_string().into())],
    )
}

/// The line under a Harness in a picker.
pub(crate) fn pick_detail(harness: Harness) -> String {
    tr_with(
        "main-window-harness-pick-detail",
        &[("program", harness.program().into())],
    )
}

/// How the history names a Harness's own pick of a model or thinking
/// level: "Codex's default".
pub(crate) fn default_name(harness: Harness) -> String {
    tr_with(
        "main-window-harness-default",
        &[("harness", harness.to_string().into())],
    )
}

/// The composer's placeholder: "Ask Codex anything…".
pub(crate) fn ask_anything(harness: Harness) -> String {
    tr_with(
        "main-window-harness-ask-anything",
        &[("agent", harness.agent().into())],
    )
}

/// The question card's note field: "Add a note for Codex".
pub(crate) fn note_placeholder(harness: Harness) -> String {
    tr_with(
        "main-window-harness-note-placeholder",
        &[("agent", harness.agent().into())],
    )
}

/// The welcome line, for the Harness a new Task would start on, Claude
/// until the daemon has said.
pub(crate) fn welcome_question(harness: Option<Harness>) -> String {
    tr_with(
        "main-window-harness-welcome-question",
        &[(
            "agent",
            harness.unwrap_or(Harness::ClaudeCode).agent().into(),
        )],
    )
}

/// The Connectors button's tooltip: "2 Connectors this Task's Codex can use".
pub(crate) fn connectors_tooltip(count: &str, harness: Harness) -> String {
    tr_with(
        "main-window-harness-connectors-tooltip",
        &[("count", count.into()), ("agent", harness.agent().into())],
    )
}

/// The Outputs panel's Work files heading tooltip.
pub(crate) fn work_files_tooltip(harness: Harness) -> String {
    tr_with(
        "main-window-harness-work-files-tooltip",
        &[("agent", harness.agent().into())],
    )
}

/// The tooltip of "Send without it" in the Composer's strip.
pub(crate) fn wont_reach_folder(harness: Harness) -> String {
    tr_with(
        "main-window-harness-wont-reach-folder",
        &[("agent", harness.agent().into())],
    )
}

/// The tooltip of "Send without it" under a message the daemon refused.
pub(crate) fn wont_reach_unmapped(harness: Harness) -> String {
    tr_with(
        "main-window-harness-wont-reach-unmapped",
        &[("agent", harness.agent().into())],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn both() -> NewTaskHarness {
        let mut harness = NewTaskHarness::default();
        harness.set(Harness::ALL.to_vec(), None);
        harness
    }

    #[test]
    fn the_picker_is_offered_only_when_more_than_one_harness_is_installed() {
        let mut harness = NewTaskHarness::default();
        assert_eq!(harness.offered(), []);
        harness.set(vec![Harness::Codex], None);
        assert_eq!(harness.offered(), []);
        harness.set(Harness::ALL.to_vec(), None);
        assert_eq!(harness.offered(), Harness::ALL);
    }

    #[test]
    fn a_new_task_starts_on_the_default_harness_else_claude_code() {
        let mut harness = both();
        assert_eq!(harness.chosen(), Some(Harness::ClaudeCode));
        harness.set(Harness::ALL.to_vec(), Some(Harness::Codex));
        assert_eq!(harness.chosen(), Some(Harness::Codex));
        harness.set(Harness::ALL.to_vec(), Some(Harness::Pi));
        assert_eq!(harness.chosen(), Some(Harness::Pi));
    }

    #[test]
    fn a_new_task_starts_on_a_ready_harness_when_the_default_is_signed_out() {
        let mut harness = both();
        harness.set_ready(vec![Harness::Codex]);
        assert_eq!(harness.chosen(), Some(Harness::Codex));
        harness.set(Harness::ALL.to_vec(), Some(Harness::ClaudeCode));
        assert_eq!(harness.chosen(), Some(Harness::Codex));
        harness.set(Harness::ALL.to_vec(), Some(Harness::Pi));
        harness.set_ready(vec![Harness::ClaudeCode, Harness::Codex]);
        assert_eq!(harness.chosen(), Some(Harness::ClaudeCode));
        harness.set(Harness::ALL.to_vec(), Some(Harness::Codex));
        assert_eq!(harness.chosen(), Some(Harness::Codex));
    }

    #[test]
    fn a_new_task_keeps_the_default_when_no_harness_is_ready() {
        let mut harness = both();
        harness.set(Harness::ALL.to_vec(), Some(Harness::Codex));
        harness.set_ready(Vec::new());
        assert_eq!(harness.chosen(), Some(Harness::Codex));
    }

    #[test]
    fn a_harness_that_isnt_installed_is_not_offered_or_started_on() {
        let mut harness = NewTaskHarness::default();
        harness.set(vec![Harness::ClaudeCode], Some(Harness::Codex));
        assert_eq!(harness.chosen(), Some(Harness::ClaudeCode));
        assert_eq!(harness.offered(), []);
        harness.set(vec![Harness::ClaudeCode, Harness::Codex], Some(Harness::Pi));
        assert_eq!(harness.chosen(), Some(Harness::ClaudeCode));
        assert_eq!(harness.offered(), [Harness::ClaudeCode, Harness::Codex]);
    }

    #[test]
    fn settings_shows_the_harness_a_new_task_starts_on() {
        let without_claude = [Harness::Codex, Harness::Pi];
        assert_eq!(chosen_among(None, &without_claude), Some(Harness::Codex));
        assert_eq!(
            chosen_among(Some(Harness::ClaudeCode), &without_claude),
            Some(Harness::Codex)
        );
        assert_eq!(
            chosen_among(Some(Harness::Pi), &without_claude),
            Some(Harness::Pi)
        );
        assert_eq!(chosen_among(None, &Harness::ALL), Some(Harness::ClaudeCode));
        assert_eq!(chosen_among(None, &[]), None);
    }

    #[test]
    fn the_quick_panels_picker_moves_round_the_installed_harnesses() {
        let both = &Harness::ALL[..];
        assert_eq!(next_harness(Harness::ClaudeCode, both), Harness::Codex);
        assert_eq!(next_harness(Harness::Codex, both), Harness::Pi);
        assert_eq!(next_harness(Harness::Pi, both), Harness::ClaudeCode);
        assert_eq!(
            next_harness(Harness::Codex, &[Harness::ClaudeCode]),
            Harness::ClaudeCode
        );
        assert_eq!(next_harness(Harness::Codex, &[]), Harness::Codex);
    }

    #[test]
    fn nothing_is_chosen_before_the_daemon_says_what_is_installed() {
        assert_eq!(NewTaskHarness::default().chosen(), None);
    }

    #[test]
    fn a_task_view_names_the_agent_of_the_tasks_harness() {
        assert_eq!(ask_anything(Harness::ClaudeCode), "Ask Claude anything…");
        assert_eq!(ask_anything(Harness::Codex), "Ask Codex anything…");
        assert_eq!(note_placeholder(Harness::Codex), "Add a note for Codex");
        assert_eq!(welcome_question(None), "What should Claude work on?");
        assert_eq!(
            welcome_question(Some(Harness::Codex)),
            "What should Codex work on?"
        );
        assert_eq!(
            connectors_tooltip("2 Connectors", Harness::ClaudeCode),
            "2 Connectors this Task's Claude can use"
        );
        assert_eq!(
            connectors_tooltip("2 Connectors", Harness::Codex),
            "2 Connectors this Task's Codex can use"
        );
        assert_eq!(
            work_files_tooltip(Harness::ClaudeCode),
            "Files Claude kept for itself, such as snapshots and logs"
        );
        assert_eq!(
            work_files_tooltip(Harness::Codex),
            "Files Codex kept for itself, such as snapshots and logs"
        );
        assert_eq!(
            wont_reach_folder(Harness::Codex),
            "Codex won't reach the Folder in this message"
        );
        assert_eq!(
            wont_reach_unmapped(Harness::ClaudeCode),
            "Claude won't reach the Folders this Machine hasn't mapped"
        );
    }

    #[test]
    fn a_task_without_its_harness_says_which_to_install() {
        assert_eq!(
            missing_line(Harness::Codex),
            "This Task runs on Codex, which isn't installed on this computer. \
             Install Codex to continue it here."
        );
        assert_eq!(
            missing_line(Harness::Pi),
            "This Task runs on Pi, which isn't installed on this computer. \
             Install Pi to continue it here."
        );
    }

    #[test]
    fn the_default_model_is_named_after_the_tasks_harness() {
        assert_eq!(default_name(Harness::ClaudeCode), "Claude Code's default");
        assert_eq!(default_name(Harness::Codex), "Codex's default");
        assert_eq!(default_name(Harness::Pi), "Pi's default");
    }

    #[test]
    fn pi_is_named_in_the_composer_and_the_picker() {
        assert_eq!(ask_anything(Harness::Pi), "Ask Pi anything…");
        assert_eq!(note_placeholder(Harness::Pi), "Add a note for Pi");
        assert_eq!(
            welcome_question(Some(Harness::Pi)),
            "What should Pi work on?"
        );
        assert_eq!(
            pick_detail(Harness::Pi),
            "Runs the pi command on this computer."
        );
    }
}
