//! Settings' Text generation section (ADR 0147).

use ensemblr_core::text_generation::INSTRUCTIONS_MAX;
use ensemblr_lang::Msg;

use crate::strings::{msg, tr, tr_with};

/// The control's tooltip.
pub(crate) const PICK_MODEL: Msg = msg("settings-rows-text-generation-pick-model");
/// The control's label while no model is set and none is small enough.
pub(crate) const FIRST_LINE: Msg = msg("settings-rows-text-generation-first-line");
/// The button that clears the setting.
pub(crate) const USE_DEFAULT: Msg = msg("settings-rows-text-generation-use-default");
/// Its tooltip.
pub(crate) const USE_DEFAULT_TIP: Msg = msg("settings-rows-text-generation-use-default-tip");
/// The disclosure over the instructions.
pub(crate) const ADVANCED: Msg = msg("settings-rows-text-generation-advanced");
/// The instructions field's placeholder.
pub(crate) const PLACEHOLDER: Msg = msg("settings-rows-text-generation-placeholder");
/// The picker's words when no Harness offers a model.
pub(crate) const NO_MODELS: Msg = msg("settings-rows-text-generation-no-models");

/// What the row says of the default: `name`, the model the daemon picks
/// while none is set, or that tabs keep their first line.
pub(crate) fn default_line(name: Option<&str>) -> String {
    match name {
        Some(name) => tr_with(
            "settings-rows-text-generation-default",
            &[("name", name.into())],
        ),
        None => tr("settings-rows-text-generation-default-none").to_owned(),
    }
}

/// Under the instructions once they pass the limit: `count` characters,
/// of which only the first [`INSTRUCTIONS_MAX`] are used.
pub(crate) fn over_limit(count: usize) -> Option<String> {
    (count > INSTRUCTIONS_MAX).then(|| {
        tr_with(
            "settings-rows-text-generation-over-limit",
            &[("count", count.into()), ("max", INSTRUCTIONS_MAX.into())],
        )
    })
}

#[cfg(test)]
mod tests {
    use super::{default_line, over_limit};

    #[test]
    fn the_default_names_its_model_or_says_tabs_keep_their_first_line() {
        assert_eq!(default_line(Some("Haiku")), "Default: Haiku.");
        assert!(default_line(None).contains("first line"));
    }

    #[test]
    fn the_limit_shows_only_once_it_is_passed() {
        assert_eq!(over_limit(500), None);
        assert_eq!(
            over_limit(512).as_deref(),
            Some("512 / 500 characters. Only the first 500 are used.")
        );
    }
}
