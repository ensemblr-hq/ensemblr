//! Which Harness a new Task starts on, and what the UI says about a Task's
//! own Harness (ADR 0087): the choice offered when more than one is
//! installed, the line for a Task whose Harness this Machine lacks, and the
//! names of the Harness's default model.

use concierge_core::Harness;

/// The Harnesses this Machine has, the default for new Tasks, and the one
/// the user picked since: what the new-Task picker offers and starts on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct NewTaskHarness {
    installed: Vec<Harness>,
    default: Option<Harness>,
    picked: Option<Harness>,
}

impl NewTaskHarness {
    /// Takes in what the daemon said: the installed Harnesses, Claude Code
    /// first, and the default. A pick of a Harness that is gone is dropped.
    pub(crate) fn set(&mut self, installed: Vec<Harness>, default: Option<Harness>) {
        self.installed = installed;
        self.default = default;
        if self
            .picked
            .is_some_and(|picked| !self.installed.contains(&picked))
        {
            self.picked = None;
        }
    }

    /// Picks `harness` for the next new Task. Ignored for one that isn't
    /// installed.
    pub(crate) fn pick(&mut self, harness: Harness) {
        if self.installed.contains(&harness) {
            self.picked = Some(harness);
        }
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

    /// The Harness a new Task starts on: the pick, else the default, else
    /// Claude Code, else the first installed. `None` until the daemon has
    /// said which are installed.
    pub(crate) fn chosen(&self) -> Option<Harness> {
        let installed = |harness: &Harness| self.installed.contains(harness);
        self.picked
            .into_iter()
            .chain(self.default)
            .chain([Harness::ClaudeCode])
            .find(installed)
            .or_else(|| self.installed.first().copied())
    }
}

/// What a Task view says above the composer when this Machine doesn't have
/// the Task's Harness: the history reads, but nothing can be sent.
pub(crate) fn missing_line(harness: Harness) -> String {
    format!(
        "This Task runs on {harness}, which isn't installed on this computer. \
         Install {harness} to continue it here."
    )
}

/// The line under a Harness in a picker.
pub(crate) fn pick_detail(harness: Harness) -> String {
    format!("Runs the {} command on this computer.", harness.program())
}

/// How the history names a Harness's own pick of a model or thinking
/// level: "Codex's default".
pub(crate) fn default_name(harness: Harness) -> String {
    format!("{harness}'s default")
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
    }

    #[test]
    fn a_pick_beats_the_default_until_its_harness_goes() {
        let mut harness = both();
        harness.set(Harness::ALL.to_vec(), Some(Harness::Codex));
        harness.pick(Harness::ClaudeCode);
        assert_eq!(harness.chosen(), Some(Harness::ClaudeCode));
        harness.set(vec![Harness::Codex], Some(Harness::Codex));
        assert_eq!(harness.chosen(), Some(Harness::Codex));
    }

    #[test]
    fn a_harness_that_isnt_installed_is_not_offered_or_picked_or_started_on() {
        let mut harness = NewTaskHarness::default();
        harness.set(vec![Harness::ClaudeCode], Some(Harness::Codex));
        harness.pick(Harness::Codex);
        assert_eq!(harness.chosen(), Some(Harness::ClaudeCode));
        assert_eq!(harness.offered(), []);
    }

    #[test]
    fn nothing_is_chosen_before_the_daemon_says_what_is_installed() {
        assert_eq!(NewTaskHarness::default().chosen(), None);
    }

    #[test]
    fn a_task_without_its_harness_says_which_to_install() {
        assert_eq!(
            missing_line(Harness::Codex),
            "This Task runs on Codex, which isn't installed on this computer. \
             Install Codex to continue it here."
        );
    }

    #[test]
    fn the_default_model_is_named_after_the_tasks_harness() {
        assert_eq!(default_name(Harness::ClaudeCode), "Claude Code's default");
        assert_eq!(default_name(Harness::Codex), "Codex's default");
    }
}
