//! Appearance's words: the theme, the palettes, contrast, motion, code
//! themes and fonts (phase 15, Builder C).

use ensemblr_ui::theme::CodeTheme;

/// Under the code theme's label.
pub(crate) const CODE_THEME_LINE: &str = "Each theme has a dark and a light cut; the mode picks.";

/// A code theme family's name.
pub(crate) const fn code_theme(theme: CodeTheme) -> &'static str {
    match theme {
        CodeTheme::Catppuccin => "Catppuccin",
        CodeTheme::Github => "GitHub",
        CodeTheme::OneDarkPro => "One Dark Pro",
        CodeTheme::Solarized => "Solarized",
    }
}

/// Its two cuts, under its name in the picker.
pub(crate) const fn code_cuts(theme: CodeTheme) -> &'static str {
    match theme {
        CodeTheme::Catppuccin => "Mocha and Latte",
        CodeTheme::Github | CodeTheme::Solarized => "Dark and Light",
        CodeTheme::OneDarkPro => "One Dark Pro and One Light",
    }
}

/// One cut's name, over its preview.
pub(crate) const fn cut_name(theme: CodeTheme, dark: bool) -> &'static str {
    match (theme, dark) {
        (CodeTheme::Catppuccin, true) => "Mocha",
        (CodeTheme::Catppuccin, false) => "Latte",
        (CodeTheme::Github | CodeTheme::Solarized, true) => "Dark",
        (CodeTheme::Github | CodeTheme::Solarized, false) => "Light",
        (CodeTheme::OneDarkPro, true) => "One Dark Pro",
        (CodeTheme::OneDarkPro, false) => "One Light",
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
    format!("{family} isn't installed, so the bundled JetBrains Mono shows instead.")
}

/// Before the swatches.
pub(crate) const PREVIEW: &str = "Now";

/// The swatches' names.
pub(crate) const NEEDS_YOU: &str = "Needs you";
/// Failed's swatch.
pub(crate) const FAILED: &str = "Failed";
/// Finished's swatch.
pub(crate) const FINISHED: &str = "Finished";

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
