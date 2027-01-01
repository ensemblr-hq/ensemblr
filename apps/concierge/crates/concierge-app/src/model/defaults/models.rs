//! The "Model" and "Thinking level" groups of Settings' "Defaults for new
//! Tasks", as plain data (ADR 0040). The models are the ones the composer's
//! picker lists, from the latest `claude`'s handshake (ADR 0026, ADR 0029),
//! after Claude Code's own default.

use concierge_client::{ModelOption, NewTaskDefaults};
use concierge_core::ThinkingLevel;
use ensemblr_lang::Msg;

use crate::model::composer::shown_name;
use crate::words::{msg, tr, tr_with};

/// What the first row of both groups is called.
pub(crate) const CLAUDE_CODE_DEFAULT: Msg = msg("settings-m-defaults-claude-code-default");

/// What the model group says while no `claude` has said what it offers.
pub(crate) const MODELS_UNKNOWN: Msg = msg("settings-m-defaults-models-unknown");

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
    /// The row new Tasks start on: the saved default's, or Claude Code's
    /// default while the saved model isn't offered.
    pub(crate) chosen: usize,
    /// Says the saved model is gone and what new Tasks start on instead.
    pub(crate) warning: Option<String>,
    /// Says the list isn't known yet.
    pub(crate) waiting: Option<Msg>,
}

/// The model rows for `defaults`, given the models `offered`.
///
/// Claude Code's default comes first, then each offered model as the
/// composer's picker shows it. While nothing is offered yet, a saved model
/// keeps a row of its own so the choice stays visible. A saved model a
/// known list lacks gets no row: the default row is chosen, and says it
/// applies until the saved model is offered again.
pub(crate) fn model_choices(defaults: &NewTaskDefaults, offered: &[ModelOption]) -> ModelChoices {
    let picked = offered
        .iter()
        .find(|model| model.value == CLAUDE_CODES_PICK);
    let first = ModelRow {
        value: None,
        label: CLAUDE_CODE_DEFAULT.to_string(),
        detail: picked
            .map(|model| sentence(&model.description))
            .filter(|description| !description.is_empty())
            .unwrap_or_else(|| tr("settings-m-defaults-whichever-model").to_owned()),
    };
    let listed = offered
        .iter()
        .filter(|model| model.value != CLAUDE_CODES_PICK)
        .map(|model| ModelRow {
            value: Some(model.value.clone()),
            label: model_name(&model.value, offered),
            detail: sentence(&model.description),
        });
    let mut rows: Vec<ModelRow> = std::iter::once(first).chain(listed).collect();
    let Some(saved) = defaults.model.as_deref() else {
        return ModelChoices {
            rows,
            chosen: 0,
            warning: None,
            waiting: offered.is_empty().then_some(MODELS_UNKNOWN),
        };
    };
    if offered.is_empty() {
        rows.push(ModelRow {
            value: Some(saved.to_owned()),
            label: model_name(saved, offered),
            detail: String::new(),
        });
        return ModelChoices {
            chosen: rows.len() - 1,
            rows,
            warning: None,
            waiting: Some(MODELS_UNKNOWN),
        };
    }
    if let Some(chosen) = rows
        .iter()
        .position(|row| row.value.as_deref() == Some(saved))
    {
        return ModelChoices {
            rows,
            chosen,
            warning: None,
            waiting: None,
        };
    }
    let name = model_name(saved, offered);
    if let Some(first) = rows.first_mut() {
        first.detail = tr_with(
            "settings-m-defaults-in-use-until",
            &[("name", name.as_str().into())],
        );
    }
    ModelChoices {
        rows,
        chosen: 0,
        warning: Some(tr_with(
            "settings-m-defaults-no-longer-offered",
            &[("name", name.into())],
        )),
        waiting: None,
    }
}

/// What to call the model `value`: its display name where `offered` has
/// one, else the value, an alias such as `sonnet` capitalised.
pub(crate) fn model_name(value: &str, offered: &[ModelOption]) -> String {
    if let Some(model) = offered
        .iter()
        .find(|model| model.value == value && !model.display_name.is_empty())
    {
        return shown_name(model).to_owned();
    }
    let (alias, wide) = value
        .strip_suffix(WIDE_CONTEXT)
        .map_or((value, false), |alias| (alias, true));
    let is_alias = !alias.is_empty() && alias.chars().all(|c| c.is_ascii_lowercase());
    if !is_alias {
        return value.to_owned();
    }
    let mut chars = alias.chars();
    let capitalised: String = chars
        .next()
        .map(|first| first.to_ascii_uppercase())
        .into_iter()
        .chain(chars)
        .collect();
    if wide {
        tr_with(
            "settings-m-defaults-wide-context",
            &[("name", capitalised.into())],
        )
    } else {
        capitalised
    }
}

/// The suffix Claude Code puts on an alias for its 1M token context.
const WIDE_CONTEXT: &str = "[1m]";

/// `text` ending in a full stop, like every other line in the pane: Claude
/// Code's descriptions leave it out. Empty stays empty.
fn sentence(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() || text.ends_with(['.', '!', '?']) {
        text.to_owned()
    } else {
        format!("{text}.")
    }
}

/// One thinking level row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LevelRow {
    /// What choosing it sets, `None` for Claude Code's default.
    pub(crate) level: Option<ThinkingLevel>,
    pub(crate) label: Msg,
    pub(crate) detail: Msg,
}

/// Claude Code's default, then every level from the quickest.
pub(crate) const THINKING_ROWS: [LevelRow; 6] = [
    LevelRow {
        level: None,
        label: CLAUDE_CODE_DEFAULT,
        detail: msg("settings-m-defaults-think-default-detail"),
    },
    LevelRow {
        level: Some(ThinkingLevel::Low),
        label: msg("settings-m-defaults-think-low"),
        detail: msg("settings-m-defaults-think-low-detail"),
    },
    LevelRow {
        level: Some(ThinkingLevel::Medium),
        label: msg("settings-m-defaults-think-medium"),
        detail: msg("settings-m-defaults-think-medium-detail"),
    },
    LevelRow {
        level: Some(ThinkingLevel::High),
        label: msg("settings-m-defaults-think-high"),
        detail: msg("settings-m-defaults-think-high-detail"),
    },
    LevelRow {
        level: Some(ThinkingLevel::Xhigh),
        label: msg("settings-m-defaults-think-xhigh"),
        detail: msg("settings-m-defaults-think-xhigh-detail"),
    },
    LevelRow {
        level: Some(ThinkingLevel::Max),
        label: msg("settings-m-defaults-think-max"),
        detail: msg("settings-m-defaults-think-max-detail"),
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

    use super::{
        CLAUDE_CODE_DEFAULT, MODELS_UNKNOWN, THINKING_ROWS, chosen_level, model_choices, model_name,
    };

    /// Full access defaults that name `model`, or no model when it is `None`.
    /// Returns them with everything else unset.
    fn defaults(model: Option<&str>) -> NewTaskDefaults {
        NewTaskDefaults {
            access: AccessLevel::FullAccess,
            approval_mode: ApprovalMode::Ask,
            grants: Vec::new(),
            follow_last_choice: true,
            model: model.map(str::to_owned),
            thinking_level: None,
            harness: None,
            account: None,
            muse_contributor_mode: concierge_client::MuseContributorMode::default(),
            agents: concierge_client::AgentSettings::default(),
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
            is_default: false,
            default_level: None,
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
            [CLAUDE_CODE_DEFAULT.get(), "Opus 5.5", "Fable"]
        );
        assert_eq!(choices.rows[0].value, None);
        assert_eq!(
            choices.rows[0].detail,
            "Opus 5.5 · Best for everyday tasks."
        );
        assert_eq!(choices.rows[1].detail, "For complex work.");
        assert_eq!(choices.chosen, 0);
        assert_eq!((choices.warning, choices.waiting), (None, None));
    }

    #[test]
    fn the_saved_model_is_chosen_where_it_is_offered() {
        let choices = model_choices(&defaults(Some("opus")), &offered());

        assert_eq!(choices.chosen, 1);
        assert_eq!(choices.rows[1].value.as_deref(), Some("opus"));
        assert_eq!(choices.warning, None);
    }

    #[test]
    fn a_saved_model_no_longer_offered_warns_and_the_default_applies() {
        let choices = model_choices(&defaults(Some("sonnet")), &offered());

        assert_eq!(choices.chosen, 0);
        assert_eq!(
            choices.warning.as_deref(),
            Some("Claude Code no longer offers Sonnet. New Tasks start on Claude Code's default.")
        );
        assert_eq!(
            choices.rows[0].detail,
            "In use until Claude Code offers Sonnet again."
        );
        assert!(!labels(&choices.rows).contains(&"Sonnet"));
    }

    #[test]
    fn before_claude_starts_the_saved_choice_is_kept_and_the_list_is_awaited() {
        let saved = model_choices(&defaults(Some("opus")), &[]);
        let none = model_choices(&defaults(None), &[]);

        assert_eq!(labels(&saved.rows), [CLAUDE_CODE_DEFAULT.get(), "Opus"]);
        assert_eq!(saved.chosen, 1);
        assert_eq!(saved.waiting, Some(MODELS_UNKNOWN));
        assert_eq!(saved.warning, None);
        assert_eq!(labels(&none.rows), [CLAUDE_CODE_DEFAULT]);
        assert_eq!(none.chosen, 0);
        assert_eq!(none.rows[0].detail, "Whichever model Claude Code picks.");
    }

    #[test]
    fn a_model_is_named_by_its_display_name_else_by_its_alias_capitalised() {
        assert_eq!(model_name("opus", &offered()), "Opus 5.5");
        assert_eq!(model_name("sonnet", &offered()), "Sonnet");
        assert_eq!(model_name("sonnet[1m]", &[]), "Sonnet (1M context)");
        assert_eq!(
            model_name("claude-opus-4-1-20250805", &[]),
            "claude-opus-4-1-20250805"
        );
    }

    #[test]
    fn the_thinking_rows_start_with_claude_codes_default_and_go_from_quickest() {
        let labels: Vec<&str> = THINKING_ROWS.iter().map(|row| row.label.get()).collect();
        let levels: Vec<Option<ThinkingLevel>> =
            THINKING_ROWS.iter().map(|row| row.level).collect();

        assert_eq!(
            labels,
            [
                CLAUDE_CODE_DEFAULT.get(),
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
