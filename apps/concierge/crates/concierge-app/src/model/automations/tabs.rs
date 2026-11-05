//! The Automation screen's tabs: which one shows, which one a key opens,
//! and the dot each one carries for what it holds that isn't saved or
//! can't be. Plain data; the view draws the tab bar from it.

use super::AutomationDraft;
use super::form::{Field, Shown, field_error};

/// A tab of the Automation screen, in the order the bar shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum AutomationTab {
    /// The prompt, in an editor as tall as the tab.
    #[default]
    Prompt,
    /// The Trigger, the Project and Folders, the Access level, the Approval
    /// mode and the Grants.
    Settings,
    /// Which Connectors each Run gets.
    Connectors,
    /// The Run history.
    Runs,
}

/// What a tab's dot says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    /// Something on the tab isn't saved.
    Unsaved,
    /// Something on the tab is wrong, and Save would refuse it.
    Invalid,
}

impl AutomationTab {
    /// Every tab, in the bar's order. Ctrl+1 opens the first.
    pub(crate) const ALL: [Self; 4] = [Self::Prompt, Self::Settings, Self::Connectors, Self::Runs];

    /// What the bar calls it.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Prompt => "Prompt",
            Self::Settings => "Settings",
            Self::Connectors => "Connectors",
            Self::Runs => "Runs",
        }
    }

    /// The name the layout file keeps it under. Never change one: the tab
    /// an Automation last showed would be forgotten.
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::Prompt => "prompt",
            Self::Settings => "settings",
            Self::Connectors => "connectors",
            Self::Runs => "runs",
        }
    }

    /// The tab whose id is `id`.
    pub(crate) fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tab| tab.id() == id)
    }

    /// Where it sits in the bar, from 0.
    pub(crate) fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|tab| *tab == self)
            .unwrap_or_default()
    }

    /// The tab at `index` in the bar.
    pub(crate) fn at(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    /// The fields of the form the tab holds. The name is in the header,
    /// above every tab.
    const fn fields(self) -> &'static [Field] {
        match self {
            Self::Prompt => &[Field::Prompt],
            Self::Settings => &[Field::Schedule, Field::WatchedFolder, Field::Machines],
            Self::Connectors | Self::Runs => &[],
        }
    }
}

/// The dot on `tab`: red when a field on it shows an error, else a dot when
/// it holds something that isn't saved, against `baseline`, the draft as
/// last saved (or as a new Automation starts). `connectors_unsaved` says a
/// new Automation's Connectors were changed; a saved one's go out at once.
pub(crate) fn mark(
    tab: AutomationTab,
    draft: &AutomationDraft,
    baseline: &AutomationDraft,
    shown: &Shown,
    connectors_unsaved: bool,
) -> Option<Mark> {
    let invalid = tab
        .fields()
        .iter()
        .any(|field| field_error(draft, shown, *field).is_some());
    if invalid {
        return Some(Mark::Invalid);
    }
    let unsaved = match tab {
        AutomationTab::Prompt => draft.prompt != baseline.prompt,
        AutomationTab::Settings => {
            let without_name_and_prompt = |d: &AutomationDraft| AutomationDraft {
                name: String::new(),
                prompt: String::new(),
                ..d.clone()
            };
            without_name_and_prompt(draft) != without_name_and_prompt(baseline)
        }
        AutomationTab::Connectors => connectors_unsaved,
        AutomationTab::Runs => false,
    };
    unsaved.then_some(Mark::Unsaved)
}

/// How many lines of text `text` has, as the Prompt tab counts them:
/// "1 line", "42 lines". A last line break ends a line rather than starting
/// one, so the editor can show a row more than the count: the empty one the
/// cursor goes to after it.
pub(crate) fn line_count(text: &str) -> String {
    match text.lines().count() {
        1 => "1 line".to_owned(),
        lines => format!("{lines} lines"),
    }
}

/// Where the cursor goes in `text` when the user turns from reading the
/// prompt to editing it `share` of the way down what they read, 0 at the
/// top and 1 at the bottom: the end of the line about that far down, as a
/// line and a character. `None` puts it at the end of the text, where
/// typing in the reading carries on.
pub(crate) fn edit_point(text: &str, share: Option<f32>) -> (u32, u32) {
    let lines: Vec<&str> = text.split('\n').collect();
    let last = lines.len().saturating_sub(1);
    let line = share.map_or(last, |share| {
        // The text's own lines, not the editor's last empty row.
        let written = text.lines().count().max(1);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "a share of a prompt's lines, clamped to them"
        )]
        let at = (share.clamp(0., 1.) * written as f32) as usize;
        at.min(written - 1)
    });
    let characters = lines.get(line).map_or(0, |line| line.chars().count());
    (
        u32::try_from(line).unwrap_or(u32::MAX),
        u32::try_from(characters).unwrap_or(u32::MAX),
    )
}

#[cfg(test)]
mod tests {
    use concierge_core::{AccessLevel, Grant};

    use super::{AutomationTab, Mark, edit_point, line_count, mark};
    use crate::model::automations::AutomationDraft;
    use crate::model::automations::form::{Field, Shown};

    fn saved() -> AutomationDraft {
        AutomationDraft {
            name: "Receipts".to_owned(),
            prompt: "Sort them".to_owned(),
            schedule: "0 9 * * MON".to_owned(),
            ..AutomationDraft::default()
        }
    }

    fn marks(draft: &AutomationDraft, shown: &Shown, connectors: bool) -> Vec<Option<Mark>> {
        AutomationTab::ALL
            .into_iter()
            .map(|tab| mark(tab, draft, &saved(), shown, connectors))
            .collect()
    }

    #[test]
    fn a_form_as_saved_has_no_dots() {
        assert_eq!(marks(&saved(), &Shown::default(), false), [None; 4]);
    }

    #[test]
    fn each_edit_dots_the_tab_it_was_made_on() {
        let prompt = AutomationDraft {
            prompt: "Sort them by month".to_owned(),
            ..saved()
        };
        assert_eq!(
            marks(&prompt, &Shown::default(), false),
            [Some(Mark::Unsaved), None, None, None]
        );

        let mut settings = saved();
        settings.set_access(AccessLevel::HomeAccess);
        settings.set_grant(Grant::BrowserControl, true);
        assert_eq!(
            marks(&settings, &Shown::default(), false),
            [None, Some(Mark::Unsaved), None, None]
        );

        // The name is in the header, on no tab.
        let renamed = AutomationDraft {
            name: "Receipts 2026".to_owned(),
            ..saved()
        };
        assert_eq!(marks(&renamed, &Shown::default(), false), [None; 4]);

        assert_eq!(
            marks(&saved(), &Shown::default(), true),
            [None, None, Some(Mark::Unsaved), None]
        );
    }

    #[test]
    fn an_error_shown_on_a_tab_turns_its_dot_red() {
        let broken = AutomationDraft {
            prompt: String::new(),
            schedule: "0 9 * *".to_owned(),
            ..saved()
        };
        // Not called wrong until the user leaves the field or tries to save.
        assert_eq!(
            marks(&broken, &Shown::default(), false),
            [Some(Mark::Unsaved), Some(Mark::Unsaved), None, None]
        );

        let mut left = Shown::default();
        left.leave(Field::Schedule);
        assert_eq!(
            marks(&broken, &left, false),
            [Some(Mark::Unsaved), Some(Mark::Invalid), None, None]
        );

        let mut tried = Shown::default();
        tried.tried_saving();
        assert_eq!(
            marks(&broken, &tried, false),
            [Some(Mark::Invalid), Some(Mark::Invalid), None, None]
        );
    }

    #[test]
    fn a_tab_is_found_by_its_place_and_by_its_id() {
        assert_eq!(AutomationTab::at(0), Some(AutomationTab::Prompt));
        assert_eq!(AutomationTab::at(3), Some(AutomationTab::Runs));
        assert_eq!(AutomationTab::at(4), None);
        for tab in AutomationTab::ALL {
            assert_eq!(AutomationTab::from_id(tab.id()), Some(tab));
            assert_eq!(AutomationTab::at(tab.index()), Some(tab));
        }
        assert_eq!(AutomationTab::from_id("history"), None);
    }

    #[test]
    fn the_line_count_counts_lines_of_text() {
        assert_eq!(line_count(""), "0 lines");
        assert_eq!(line_count("Sort them"), "1 line");
        assert_eq!(line_count("Sort them\n"), "1 line");
        assert_eq!(line_count("# Step 1\n\nRead\n# Step 2"), "4 lines");
    }

    #[test]
    fn editing_starts_at_the_end_or_at_the_line_the_user_pointed_at() {
        let prompt = "# Receipts\n\nSort them by month.\nThen total them.\n";
        assert_eq!(edit_point(prompt, None), (4, 0));
        assert_eq!(edit_point("Sort them", None), (0, 9));
        assert_eq!(edit_point(prompt, Some(0.)), (0, 10));
        assert_eq!(edit_point(prompt, Some(0.6)), (2, 19));
        assert_eq!(edit_point(prompt, Some(1.)), (3, 16));
        assert_eq!(edit_point("", Some(0.5)), (0, 0));
    }
}
