//! The "Model" and "Thinking level" groups of Settings' "Defaults for new
//! Tasks", as plain data (ADR 0040). The models are the ones the composer's
//! picker lists, from the latest `claude`'s handshake (ADR 0026, ADR 0029),
//! after Claude Code's own default.

use concierge_client::{ModelOption, NewTaskDefaults};
use concierge_core::ThinkingLevel;

use crate::model::composer::shown_name;

/// What the first row of both groups is called.
pub(crate) const CLAUDE_CODE_DEFAULT: &str = "Claude Code default";

/// What the model group says while no `claude` has said what it offers.
pub(crate) const MODELS_UNKNOWN: &str = "The models show up once Claude has started.";

/// What the thinking level group says under its rows.
pub(crate) const THINKING_NOTE: &str = "A model that doesn't offer the level uses the closest \
     one it does, and one without thinking levels starts without one.";

/// The value Claude Code lists for its own pick, which the first row
/// already stands for.
const CLAUDE_CODES_PICK: &str = "default";

/// One model row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ModelRow {
    /// What choosing it sets: a model value, `None` for Claude Code's
    /// default.
    pub(crate) value: Option<String>,
    pub(crate) label: String,
    /// The line under it.
    pub(crate) detail: String,
}

/// The model group: its rows, the one chosen, and what to say about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ModelChoices {
    pub(crate) rows: Vec<ModelRow>,
    /// The row of the saved default. `None` when it is a model Claude Code
    /// no longer offers.
    pub(crate) chosen: Option<usize>,
    /// Says the saved model is gone and what new Tasks start on instead.
    pub(crate) warning: Option<String>,
    /// Says the list isn't known yet.
    pub(crate) waiting: Option<&'static str>,
}

/// The model rows for `defaults`, given the models `offered`.
///
/// Claude Code's default comes first, then each offered model as the
/// composer's picker shows it. While nothing is offered yet, a saved model
/// keeps a row of its own so the choice stays visible. A saved model a
/// known list lacks gets no row: the default row says it applies now.
pub(crate) fn model_choices(defaults: &NewTaskDefaults, offered: &[ModelOption]) -> ModelChoices {
    let picked = offered
        .iter()
        .find(|model| model.value == CLAUDE_CODES_PICK);
    let first = ModelRow {
        value: None,
        label: CLAUDE_CODE_DEFAULT.to_owned(),
        detail: picked
            .map(|model| model.description.clone())
            .filter(|description| !description.is_empty())
            .unwrap_or_else(|| "Whichever model Claude Code picks.".to_owned()),
    };
    let listed = offered
        .iter()
        .filter(|model| model.value != CLAUDE_CODES_PICK)
        .map(|model| ModelRow {
            value: Some(model.value.clone()),
            label: shown_name(model).to_owned(),
            detail: model.description.clone(),
        });
    let mut rows: Vec<ModelRow> = std::iter::once(first).chain(listed).collect();
    let Some(saved) = defaults.model.as_deref() else {
        return ModelChoices {
            rows,
            chosen: Some(0),
            warning: None,
            waiting: offered.is_empty().then_some(MODELS_UNKNOWN),
        };
    };
    if offered.is_empty() {
        rows.push(ModelRow {
            value: Some(saved.to_owned()),
            label: saved.to_owned(),
            detail: String::new(),
        });
        return ModelChoices {
            chosen: Some(rows.len() - 1),
            rows,
            warning: None,
            waiting: Some(MODELS_UNKNOWN),
        };
    }
    let chosen = rows
        .iter()
        .position(|row| row.value.as_deref() == Some(saved));
    if chosen.is_some() {
        return ModelChoices {
            rows,
            chosen,
            warning: None,
            waiting: None,
        };
    }
    if let Some(first) = rows.first_mut() {
        first.detail = format!("In use until Claude Code offers {saved} again.");
    }
    ModelChoices {
        rows,
        chosen: None,
        warning: Some(format!(
            "Claude Code no longer offers {saved}. New Tasks start on Claude Code's default."
        )),
        waiting: None,
    }
}

/// One thinking level row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LevelRow {
    /// What choosing it sets, `None` for Claude Code's default.
    pub(crate) level: Option<ThinkingLevel>,
    pub(crate) label: &'static str,
    pub(crate) detail: &'static str,
}

/// Claude Code's default, then every level from the quickest.
pub(crate) const THINKING_ROWS: [LevelRow; 6] = [
    LevelRow {
        level: None,
        label: CLAUDE_CODE_DEFAULT,
        detail: "Claude Code decides how long to think.",
    },
    LevelRow {
        level: Some(ThinkingLevel::Low),
        label: "Low",
        detail: "Quickest answers, for simple requests.",
    },
    LevelRow {
        level: Some(ThinkingLevel::Medium),
        label: "Medium",
        detail: "Balances speed and depth, for everyday work.",
    },
    LevelRow {
        level: Some(ThinkingLevel::High),
        label: "High",
        detail: "Thinks longer, for harder problems.",
    },
    LevelRow {
        level: Some(ThinkingLevel::Xhigh),
        label: "Extra high",
        detail: "Thinks longer still, for complex work in many steps.",
    },
    LevelRow {
        level: Some(ThinkingLevel::Max),
        label: "Max",
        detail: "Thinks the longest, for the hardest problems.",
    },
];

/// The row of `defaults`' thinking level.
pub(crate) fn chosen_level(defaults: &NewTaskDefaults) -> Option<usize> {
    THINKING_ROWS
        .iter()
        .position(|row| row.level == defaults.thinking_level)
}

#[cfg(test)]
mod tests {
    use concierge_client::{ModelOption, NewTaskDefaults};
    use concierge_core::{AccessLevel, ApprovalMode, ThinkingLevel};

    use super::{CLAUDE_CODE_DEFAULT, MODELS_UNKNOWN, THINKING_ROWS, chosen_level, model_choices};

    fn defaults(model: Option<&str>) -> NewTaskDefaults {
        NewTaskDefaults {
            access: AccessLevel::FullAccess,
            approval_mode: ApprovalMode::Ask,
            grants: Vec::new(),
            follow_last_choice: true,
            model: model.map(str::to_owned),
            thinking_level: None,
        }
    }

    fn offered() -> Vec<ModelOption> {
        [
            (
                "default",
                "Default (recommended)",
                "Opus 5.5 · Best for everyday tasks",
            ),
            ("opus", "Opus 5.5", "For complex work"),
            ("fable", "", "For your toughest challenges"),
        ]
        .into_iter()
        .map(|(value, display_name, description)| ModelOption {
            value: value.to_owned(),
            display_name: display_name.to_owned(),
            description: description.to_owned(),
            thinking_levels: None,
        })
        .collect()
    }

    fn labels(rows: &[super::ModelRow]) -> Vec<&str> {
        rows.iter().map(|row| row.label.as_str()).collect()
    }

    #[test]
    fn claude_codes_default_comes_first_then_each_offered_model() {
        let choices = model_choices(&defaults(None), &offered());

        assert_eq!(
            labels(&choices.rows),
            [CLAUDE_CODE_DEFAULT, "Opus 5.5", "fable"]
        );
        assert_eq!(choices.rows[0].value, None);
        assert_eq!(choices.rows[0].detail, "Opus 5.5 · Best for everyday tasks");
        assert_eq!(choices.rows[1].detail, "For complex work");
        assert_eq!(choices.chosen, Some(0));
        assert_eq!((choices.warning, choices.waiting), (None, None));
    }

    #[test]
    fn the_saved_model_is_chosen_where_it_is_offered() {
        let choices = model_choices(&defaults(Some("opus")), &offered());

        assert_eq!(choices.chosen, Some(1));
        assert_eq!(choices.rows[1].value.as_deref(), Some("opus"));
        assert_eq!(choices.warning, None);
    }

    #[test]
    fn a_saved_model_no_longer_offered_warns_and_the_default_applies() {
        let choices = model_choices(&defaults(Some("sonnet")), &offered());

        assert_eq!(choices.chosen, None);
        assert_eq!(
            choices.warning.as_deref(),
            Some("Claude Code no longer offers sonnet. New Tasks start on Claude Code's default.")
        );
        assert_eq!(
            choices.rows[0].detail,
            "In use until Claude Code offers sonnet again."
        );
        assert!(!labels(&choices.rows).contains(&"sonnet"));
    }

    #[test]
    fn before_claude_starts_the_saved_choice_is_kept_and_the_list_is_awaited() {
        let saved = model_choices(&defaults(Some("opus")), &[]);
        let none = model_choices(&defaults(None), &[]);

        assert_eq!(labels(&saved.rows), [CLAUDE_CODE_DEFAULT, "opus"]);
        assert_eq!(saved.chosen, Some(1));
        assert_eq!(saved.waiting, Some(MODELS_UNKNOWN));
        assert_eq!(saved.warning, None);
        assert_eq!(labels(&none.rows), [CLAUDE_CODE_DEFAULT]);
        assert_eq!(none.chosen, Some(0));
        assert_eq!(none.rows[0].detail, "Whichever model Claude Code picks.");
    }

    #[test]
    fn the_thinking_rows_start_with_claude_codes_default_and_go_from_quickest() {
        let labels: Vec<&str> = THINKING_ROWS.iter().map(|row| row.label).collect();
        let levels: Vec<Option<ThinkingLevel>> =
            THINKING_ROWS.iter().map(|row| row.level).collect();

        assert_eq!(
            labels,
            [
                CLAUDE_CODE_DEFAULT,
                "Low",
                "Medium",
                "High",
                "Extra high",
                "Max"
            ]
        );
        assert_eq!(levels[1..], ThinkingLevel::ALL.map(Some));
        for row in &THINKING_ROWS[1..] {
            assert_eq!(row.level.unwrap().to_string(), row.label);
        }
    }

    #[test]
    fn the_saved_thinking_level_is_the_chosen_row() {
        let max = NewTaskDefaults {
            thinking_level: Some(ThinkingLevel::Max),
            ..defaults(None)
        };

        assert_eq!(chosen_level(&defaults(None)), Some(0));
        assert_eq!(chosen_level(&max), Some(5));
    }
}
