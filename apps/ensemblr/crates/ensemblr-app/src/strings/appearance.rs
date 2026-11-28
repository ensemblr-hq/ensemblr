//! Appearance's words: the theme, the palettes, contrast, motion, code
//! themes and fonts (phase 15, Builder C).

use ensemblr_ui::theme::CodeTheme;

use ensemblr_lang::Msg;

use crate::strings::{msg, tr, tr_with};

/// Under the code theme's label.
pub(crate) const CODE_THEME_LINE: Msg = msg("appearance-code-theme-line");

/// A code theme family's name (a proper name, so it stays as written).
pub(crate) const fn code_theme(theme: CodeTheme) -> &'static str {
    match theme {
        CodeTheme::Catppuccin => "Catppuccin",
        CodeTheme::Github => "GitHub",
        CodeTheme::OneDarkPro => "One Dark Pro",
        CodeTheme::Solarized => "Solarized",
    }
}

/// Its two cuts, under its name in the picker.
pub(crate) fn code_cuts(theme: CodeTheme) -> &'static str {
    match theme {
        CodeTheme::Catppuccin => tr("appearance-cuts-catppuccin"),
        CodeTheme::Github | CodeTheme::Solarized => tr("appearance-cuts-dark-light"),
        CodeTheme::OneDarkPro => tr("appearance-cuts-one-dark-pro"),
    }
}

/// One cut's name, over its preview.
pub(crate) fn cut_name(theme: CodeTheme, dark: bool) -> &'static str {
    match (theme, dark) {
        (CodeTheme::Catppuccin, true) => tr("appearance-cut-mocha"),
        (CodeTheme::Catppuccin, false) => tr("appearance-cut-latte"),
        (CodeTheme::Github | CodeTheme::Solarized, true) => tr("appearance-cut-dark"),
        (CodeTheme::Github | CodeTheme::Solarized, false) => tr("appearance-cut-light"),
        (CodeTheme::OneDarkPro, true) => tr("appearance-cut-one-dark-pro"),
        (CodeTheme::OneDarkPro, false) => tr("appearance-cut-one-light"),
    }
}

/// The id a family is written as in `config.json`: its dark cut's, which
/// the schema treats as the family's.
pub(crate) const fn code_id(theme: CodeTheme) -> &'static str {
    match theme {
        CodeTheme::Catppuccin => "catppuccin-mocha",
        CodeTheme::Github => "github-dark",
        CodeTheme::OneDarkPro => "one-dark-pro",
        CodeTheme::Solarized => "solarized-dark",
    }
}

/// Under a font field whose family isn't installed.
pub(crate) fn font_missing(family: &str) -> String {
    tr_with("appearance-font-missing", &[("family", family.into())])
}

/// Before the swatches.
pub(crate) const PREVIEW: Msg = msg("appearance-preview");

/// The swatches' names.
pub(crate) const NEEDS_YOU: Msg = msg("appearance-needs-you");
/// Failed's swatch.
pub(crate) const FAILED: Msg = msg("appearance-failed");
/// Finished's swatch.
pub(crate) const FINISHED: Msg = msg("appearance-finished");

/// The About pane's row labels, headings and buttons (a leftover of the
/// settings sweep; no settings module fit).
pub(crate) const BUILD: Msg = msg("appearance-about-build");
/// About's "Installed" row label.
pub(crate) const INSTALLED: Msg = msg("appearance-about-installed");
/// About's "Creator" row label.
pub(crate) const CREATOR: Msg = msg("appearance-about-creator");
/// About's "App id" row label.
pub(crate) const APP_ID: Msg = msg("appearance-about-app-id");
/// About's "Background service" row label.
pub(crate) const BACKGROUND_SERVICE: Msg = msg("appearance-about-background-service");
/// About's "License" row label.
pub(crate) const LICENSE: Msg = msg("appearance-about-license");
/// About's "Rust crates" row label.
pub(crate) const RUST_CRATES: Msg = msg("appearance-about-rust-crates");
/// About's heading over the open source credits.
pub(crate) const OPEN_SOURCE: Msg = msg("appearance-about-open-source");
/// About's button that copies the version info.
pub(crate) const COPY_VERSION_INFO: Msg = msg("appearance-about-copy-version-info");
/// What shows beside that button once the copy worked.
pub(crate) const COPIED: Msg = msg("appearance-about-copied");
/// What the background service row shows when its version can't be read.
pub(crate) const UNAVAILABLE: Msg = msg("appearance-about-unavailable");

/// About's line under the app name.
pub(crate) fn version(version: &str) -> String {
    tr_with("appearance-about-version", &[("version", version.into())])
}

/// The Secrets pane's note under the resolved names (a leftover of the
/// settings sweep; no settings module fit).
pub(crate) const SECRETS_READ_ONLY: Msg = msg("appearance-secrets-read-only");
/// The Secrets pane's row label over the scope picker.
pub(crate) const SCOPE: Msg = msg("appearance-secrets-scope");

/// A hostname the Fleet pane refuses, in words.
pub(crate) fn hostname_problem(problem: ensemblr_core::fleet::HostnameProblem) -> &'static str {
    use ensemblr_core::fleet::HostnameProblem;
    match problem {
        HostnameProblem::Empty => tr("appearance-hostname-empty"),
        HostnameProblem::TooLong => tr("appearance-hostname-too-long"),
        HostnameProblem::Label => tr("appearance-hostname-label"),
        HostnameProblem::Character => tr("appearance-hostname-character"),
        HostnameProblem::NotAHostname => tr("appearance-hostname-not-a-hostname"),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_ui::theme::CodeTheme;

    use super::code_id;

    #[test]
    fn a_familys_id_names_the_family() {
        for theme in CodeTheme::ALL {
            assert_eq!(CodeTheme::from_id(code_id(theme)), Some(theme));
        }
    }
}
