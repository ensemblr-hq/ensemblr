//! The Language section of the General pane (ADR 0212): a picker with
//! "Match system" and every language the UI ships in, each by its own name.
//! Picking one saves it and puts it on screen at once.

use ensemblr_lang::Choice;
use gpui::{AnyElement, App, IntoElement as _, SharedString};

use super::parts::{group, row, section};
use crate::language;
use crate::words::msg;
use ensemblr_ui::settings_parts::choices::{Pick, picker};

/// The section: its heading, the line under it and the picker's row.
pub(crate) fn language_section(cx: &App) -> AnyElement {
    let current = language::choice(cx);
    let offers = language::offers();
    let shown = offers
        .iter()
        .find(|(choice, _)| *choice == current)
        .map(|(_, name)| SharedString::from(name.clone()))
        .unwrap_or_default();
    let picks = picks(&offers, current);
    let choices: Vec<Choice> = offers.iter().map(|(choice, _)| *choice).collect();
    let control = picker(
        "settings-language",
        shown,
        false,
        picks,
        move |index, _, cx| {
            if let Some(choice) = choices.get(index).copied() {
                language::pick(choice, cx);
            }
        },
    )
    .into_any_element();
    let rows = vec![row(
        msg("settings-language-row").get(),
        Some(SharedString::from(
            msg("settings-language-description").get(),
        )),
        control,
        None,
        cx,
    )];
    section(
        msg("settings-language-title").get(),
        None,
        group(rows, cx),
        cx,
    )
    .into_any_element()
}

/// The picker's items for `offers`, with the one for `current` checked.
pub(crate) fn picks(offers: &[(Choice, String)], current: Choice) -> Vec<Pick> {
    offers
        .iter()
        .map(|(choice, name)| Pick {
            label: SharedString::from(name.clone()),
            detail: SharedString::default(),
            checked: *choice == current,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use ensemblr_lang::{Choice, Language};

    use super::picks;
    use crate::language::offers;

    #[test]
    fn the_picker_checks_only_the_current_choice() {
        let offered = offers();
        let picks = picks(&offered, Choice::Fixed(Language::German));
        let checked: Vec<&str> = picks
            .iter()
            .filter(|pick| pick.checked)
            .map(|pick| pick.label.as_ref())
            .collect();
        assert_eq!(checked, [Language::German.endonym()]);
        assert_eq!(picks.len(), Language::ALL.len() + 1);
    }

    #[test]
    fn the_picker_starts_with_match_system_checked_by_default() {
        let offered = offers();
        let picks = picks(&offered, Choice::System);
        assert_eq!(picks[0].label.as_ref(), "Match system");
        assert!(picks[0].checked);
        assert!(picks[1..].iter().all(|pick| !pick.checked));
    }
}
