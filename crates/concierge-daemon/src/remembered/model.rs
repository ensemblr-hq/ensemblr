//! The model and thinking level a new Task starts with (ADR 0040).
//!
//! Both are set only from Settings or `concierge defaults`; switching a
//! Task's model never changes them. A default model the latest `claude` no
//! longer offers is kept, so it applies again once it is offered, and new
//! Tasks start on Claude Code's default meanwhile.

use concierge_core::{Harness, Model, ThinkingLevel};
use concierge_protocol::{Failure, ModelOption};

use super::recall;
use crate::options::Offered;
use crate::store::StoreHandle;

/// The meta key of the default model: a model value, empty for Claude
/// Code's default.
pub(super) const MODEL_KEY: &str = "new_task_model";
/// The meta key of the default thinking level: Claude Code's word for it,
/// empty for Claude Code's default.
pub(super) const THINKING_LEVEL_KEY: &str = "new_task_thinking_level";

/// The model value Claude Code lists for its own pick.
const CLAUDE_CODE_DEFAULT: &str = "default";

/// The stored default model, `None` for Claude Code's default or a value
/// this version can't read.
pub(super) async fn stored_model(store: &StoreHandle) -> Result<Option<Model>, Failure> {
    Ok(recall(store, MODEL_KEY, parse_model)
        .await?
        .and_then(|Chosen(model)| model))
}

/// The stored default thinking level, `None` for Claude Code's default or a
/// word this version doesn't know.
pub(super) async fn stored_level(store: &StoreHandle) -> Result<Option<ThinkingLevel>, Failure> {
    Ok(recall(store, THINKING_LEVEL_KEY, parse_level)
        .await?
        .and_then(|Chosen(level)| level))
}

/// The meta pairs that store `model` and `level`.
pub(super) fn meta(model: Option<&Model>, level: Option<ThinkingLevel>) -> [(String, String); 2] {
    [
        (
            MODEL_KEY.to_owned(),
            model.map(ToString::to_string).unwrap_or_default(),
        ),
        (
            THINKING_LEVEL_KEY.to_owned(),
            level
                .map(ThinkingLevel::word)
                .unwrap_or_default()
                .to_owned(),
        ),
    ]
}

/// The model and thinking level a new Task on `harness` starts with: the
/// defaults on Claude Code, whose models they name, and the Harness's own
/// default on another (ADR 0087).
pub(crate) async fn for_new_task_on(
    store: &StoreHandle,
    offered: &Offered,
    harness: Harness,
) -> Result<(Option<Model>, Option<ThinkingLevel>), Failure> {
    if harness == Harness::ClaudeCode {
        for_new_task(store, offered).await
    } else {
        Ok((None, None))
    }
}

/// The model and thinking level a new Task starts with, from the stored
/// defaults and the models the latest `claude` offered: see [`starting`].
pub(crate) async fn for_new_task(
    store: &StoreHandle,
    offered: &Offered,
) -> Result<(Option<Model>, Option<ThinkingLevel>), Failure> {
    let model = stored_model(store).await?;
    let level = stored_level(store).await?;
    Ok(starting(model, level, &offered.models(), &offered.values()))
}

/// What a new Task starts on, given the default `model` and `level`, the
/// models `shown` to the composer and every model `value` the latest
/// `claude` listed.
///
/// The model is the default unless `values` is known and lacks it; then it
/// is Claude Code's default. `shown` holds only the newest of each family,
/// so it isn't what a model's presence is checked against. The level is
/// fitted by [`fit_level`].
pub(crate) fn starting(
    model: Option<Model>,
    level: Option<ThinkingLevel>,
    shown: &[ModelOption],
    values: &[String],
) -> (Option<Model>, Option<ThinkingLevel>) {
    let model = model.filter(|model| {
        let kept = values.is_empty() || values.iter().any(|value| value == model.as_str());
        if !kept {
            tracing::info!(%model, "the default model isn't offered any more; the new Task starts on Claude Code's default");
        }
        kept
    });
    let level = fit_level(model.as_ref(), level, shown);
    (model, level)
}

/// `level` narrowed to what `model` (Claude Code's default for none) takes,
/// as `shown` says: the closest level it lists, none for a model that lists
/// none, so `claude` gets no `--effort` it would refuse, and `level` as it is
/// when `shown` doesn't say, as for a model it doesn't list.
pub(crate) fn fit_level(
    model: Option<&Model>,
    level: Option<ThinkingLevel>,
    shown: &[ModelOption],
) -> Option<ThinkingLevel> {
    let value = model.map_or(CLAUDE_CODE_DEFAULT, Model::as_str);
    let supported = shown
        .iter()
        .find(|option| option.value == value)
        .and_then(|option| option.thinking_levels.as_deref());
    match (level, supported) {
        (Some(level), Some(supported)) => level.closest_supported(supported),
        (level, None) => level,
        (None, Some(_)) => None,
    }
}

/// A stored choice that is readable: `None` inside for Claude Code's
/// default, which an empty value stores.
#[derive(Debug, PartialEq, Eq)]
struct Chosen<T>(Option<T>);

/// A stored model, or `None` for a value that can't be a model.
fn parse_model(word: &str) -> Option<Chosen<Model>> {
    if word.is_empty() {
        return Some(Chosen(None));
    }
    Model::new(word).ok().map(|model| Chosen(Some(model)))
}

/// A stored thinking level, or `None` for a word this version doesn't
/// know.
fn parse_level(word: &str) -> Option<Chosen<ThinkingLevel>> {
    if word.is_empty() {
        return Some(Chosen(None));
    }
    ThinkingLevel::from_word(word).map(|level| Chosen(Some(level)))
}

#[cfg(test)]
mod tests {
    use concierge_core::{Model, ThinkingLevel};
    use concierge_protocol::ModelOption;

    use super::{Chosen, fit_level, meta, parse_level, parse_model, starting as start};

    fn option(value: &str, levels: &[ThinkingLevel]) -> ModelOption {
        ModelOption {
            thinking_levels: Some(levels.to_vec()),
            ..unsaid(value)
        }
    }

    /// A model whose levels Claude Code didn't list.
    fn unsaid(value: &str) -> ModelOption {
        ModelOption {
            value: value.to_owned(),
            display_name: String::new(),
            description: String::new(),
            thinking_levels: None,
            is_default: false,
            default_level: None,
        }
    }

    fn opus() -> Model {
        Model::new("opus").unwrap()
    }

    /// [`start`] when what is shown is also every model listed.
    fn starting(
        model: Option<Model>,
        level: Option<ThinkingLevel>,
        offered: &[ModelOption],
    ) -> (Option<Model>, Option<ThinkingLevel>) {
        let values: Vec<String> = offered.iter().map(|option| option.value.clone()).collect();
        start(model, level, offered, &values)
    }

    #[test]
    fn the_default_model_applies_while_the_list_is_unknown_or_offers_it() {
        let offered = [unsaid("default"), unsaid("opus")];

        assert_eq!(starting(Some(opus()), None, &[]), (Some(opus()), None));
        assert_eq!(starting(Some(opus()), None, &offered), (Some(opus()), None));
    }

    #[test]
    fn a_default_model_no_longer_offered_falls_back_to_claude_codes_default() {
        let offered = [unsaid("default"), unsaid("fable")];

        assert_eq!(starting(Some(opus()), None, &offered), (None, None));
    }

    #[test]
    fn the_level_is_narrowed_to_what_the_chosen_model_offers() {
        let offered = [
            option("default", &[ThinkingLevel::Low, ThinkingLevel::High]),
            option("opus", &[ThinkingLevel::Medium]),
        ];

        assert_eq!(
            starting(None, Some(ThinkingLevel::Max), &offered),
            (None, Some(ThinkingLevel::High))
        );
        assert_eq!(
            starting(Some(opus()), Some(ThinkingLevel::Max), &offered),
            (Some(opus()), Some(ThinkingLevel::Medium))
        );
    }

    #[test]
    fn the_level_stays_as_set_when_the_model_does_not_say_what_it_offers() {
        let offered = [unsaid("opus")];

        assert_eq!(
            starting(Some(opus()), Some(ThinkingLevel::Xhigh), &offered),
            (Some(opus()), Some(ThinkingLevel::Xhigh))
        );
        assert_eq!(
            starting(None, Some(ThinkingLevel::Low), &[]),
            (None, Some(ThinkingLevel::Low))
        );
    }

    #[test]
    fn a_model_that_takes_no_thinking_level_starts_without_one() {
        let offered = [option("default", &[]), option("haiku", &[])];
        let haiku = Model::new("haiku").unwrap();

        assert_eq!(
            starting(Some(haiku.clone()), Some(ThinkingLevel::Max), &offered),
            (Some(haiku), None)
        );
        assert_eq!(
            starting(None, Some(ThinkingLevel::Low), &offered),
            (None, None)
        );
    }

    #[test]
    fn a_model_listed_but_not_shown_is_still_offered() {
        // "claude-opus-4-6" is an older version the composer's list leaves out.
        let older = Model::new("claude-opus-4-6").unwrap();
        let shown = [unsaid("default"), unsaid("opus")];
        let listed: Vec<String> = ["default", "opus", "claude-opus-4-6"]
            .map(str::to_owned)
            .to_vec();

        assert_eq!(
            start(Some(older.clone()), None, &shown, &listed),
            (Some(older.clone()), None)
        );
        assert_eq!(start(Some(older), None, &shown, &listed[..2]), (None, None));
    }

    #[test]
    fn a_level_is_fitted_to_the_model_it_runs_on_and_left_alone_for_an_unlisted_one() {
        let shown = [
            option("default", &[ThinkingLevel::Low, ThinkingLevel::High]),
            option("opus", &[ThinkingLevel::Medium]),
            option("haiku", &[]),
        ];
        let haiku = Model::new("haiku").unwrap();
        let older = Model::new("claude-opus-4-6").unwrap();
        let high = Some(ThinkingLevel::High);

        assert_eq!(
            fit_level(Some(&opus()), high, &shown),
            Some(ThinkingLevel::Medium)
        );
        assert_eq!(fit_level(Some(&haiku), high, &shown), None);
        assert_eq!(fit_level(None, Some(ThinkingLevel::Max), &shown), high);
        assert_eq!(fit_level(Some(&older), high, &shown), high);
        assert_eq!(fit_level(Some(&opus()), None, &shown), None);
        assert_eq!(fit_level(Some(&opus()), high, &[]), high);
    }

    #[test]
    fn empty_values_are_claude_codes_default_and_unreadable_ones_are_nothing_stored() {
        assert_eq!(parse_model(""), Some(Chosen(None)));
        assert_eq!(parse_model("opus"), Some(Chosen(Some(opus()))));
        assert_eq!(parse_model("--bare"), None);
        assert_eq!(parse_level(""), Some(Chosen(None)));
        assert_eq!(
            parse_level("xhigh"),
            Some(Chosen(Some(ThinkingLevel::Xhigh)))
        );
        assert_eq!(parse_level("ultra"), None);
    }

    #[test]
    fn the_model_and_level_are_stored_as_words_and_none_as_empty() {
        let [model, level] = meta(Some(&opus()), Some(ThinkingLevel::Max));
        let [no_model, no_level] = meta(None, None);

        assert_eq!(model, ("new_task_model".to_owned(), "opus".to_owned()));
        assert_eq!(
            level,
            ("new_task_thinking_level".to_owned(), "max".to_owned())
        );
        assert_eq!(no_model.1, "");
        assert_eq!(no_level.1, "");
    }
}
