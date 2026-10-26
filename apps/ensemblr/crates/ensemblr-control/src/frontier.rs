//! The frontier tier (phase 12's §3.8 and Q19; Builder B): a named
//! frontier model confirms with the user once per Workspace and model for
//! the daemon's run, and a default never picks one. Classified from the
//! catalogue row's display name first, because a Harness may advertise a
//! moving alias whose id names no family; the bare id only when the
//! catalogue has no row for it, so an unreadable catalogue never turns the
//! confirmation off.
//!
//! Ensemblr 0.2's docs name the tier only as "not Opus, Sonnet or GPT", so
//! the families are this table (Q19, logged for the user to confirm): a
//! name with a `pro`, `ultra` or `fable` word, or `deep think`. Everything
//! else, unknown ids included, is standard.

/// The frontier families, each as the words it is written with.
const FAMILIES: [&[&str]; 5] = [
    &["pro"],
    &["ultra"],
    &["fable"],
    &["deep", "think"],
    &["deepthink"],
];

/// Whether `name` is written with a frontier family's words: split on
/// anything that isn't a letter or a digit, case ignored, so
/// `gpt-5.2-pro` and `Gemini 3 Ultra` are and `prompt-router` isn't.
fn named(name: &str) -> bool {
    let words: Vec<String> = name
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    FAMILIES
        .iter()
        .any(|family| words.windows(family.len()).any(|window| window == *family))
}

/// Whether the model `id`, shown as `display` by the catalogue row it has,
/// is of the frontier tier. A row's display name decides with its id; with
/// no row (`display` is `None`) the id alone does.
#[must_use]
pub fn is_frontier(id: &str, display: Option<&str>) -> bool {
    display.is_some_and(named) || named(id)
}

#[cfg(test)]
mod tests {
    use super::is_frontier;

    #[test]
    fn the_display_name_decides_and_the_id_stands_in_without_a_row() {
        assert!(is_frontier("default", Some("Fable (recommended)")));
        assert!(is_frontier("gpt-5.2-pro", Some("GPT-5.2 Pro")));
        assert!(is_frontier("gpt-5.2-pro", None));
        assert!(is_frontier("google/gemini-3-ultra", None));
        assert!(is_frontier("x", Some("Gemini 2.5 Deep Think")));
        assert!(is_frontier("deepthink-1", None));
    }

    #[test]
    fn opus_sonnet_and_gpt_are_standard_and_so_is_what_is_unknown() {
        for (id, display) in [
            ("opus", Some("Opus 4.5")),
            ("sonnet", Some("Sonnet 4.5")),
            ("gpt-5.2", Some("GPT-5.2")),
            ("prompt-router", None),
            ("propel", Some("Propel")),
            ("", None),
        ] {
            assert!(!is_frontier(id, display), "{id}");
        }
    }
}
