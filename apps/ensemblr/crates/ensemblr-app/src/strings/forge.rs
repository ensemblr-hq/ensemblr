//! The `$forge` variable of every message whose words depend on the forge a
//! Project is on: its select is `github`, `gitlab` or `other` (merge request
//! and MR on GitLab, pull request and PR on GitHub). A call site names the
//! message by a literal id through `tr_with`, so the catalogue test sees it:
//! `tr_with("review-label-open-on-forge", &[forge_arg(forge)])`.

use ensemblr_core::forge::Forge;
use ensemblr_lang::Arg;

/// The variable's name in the Fluent files.
const FORGE_VARIABLE: &str = "forge";

/// The select key of `forge`: `other` when the Project's forge isn't known,
/// which reads as the neutral "pull request" and "the forge".
#[must_use]
pub(crate) const fn forge_key(forge: Option<Forge>) -> &'static str {
    match forge {
        Some(Forge::Github) => "github",
        Some(Forge::Gitlab) => "gitlab",
        None => "other",
    }
}

/// The forge's own name, which no language translates.
#[must_use]
pub(crate) const fn name(forge: Forge) -> &'static str {
    match forge {
        Forge::Github => "GitHub",
        Forge::Gitlab => "GitLab",
    }
}

/// The argument that sets `$forge` for a message's select.
///
/// # Arguments
///
/// * `forge`: the Project's forge, `None` when it has none or isn't known.
#[must_use]
pub(crate) fn forge_arg(forge: Option<Forge>) -> (&'static str, Arg) {
    (FORGE_VARIABLE, Arg::Text(forge_key(forge).to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_select_key_names_the_forge_or_other() {
        assert_eq!(forge_key(Some(Forge::Github)), "github");
        assert_eq!(forge_key(Some(Forge::Gitlab)), "gitlab");
        assert_eq!(forge_key(None), "other");
    }

    #[test]
    fn the_argument_is_the_forge_variable() {
        assert_eq!(
            forge_arg(Some(Forge::Gitlab)),
            ("forge", Arg::Text("gitlab".to_owned()))
        );
    }
}
