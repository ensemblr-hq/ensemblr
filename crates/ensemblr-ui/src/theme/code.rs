//! The code themes (phase 15 §1.9): four families, each in a dark and a
//! light cut, as gpui-component highlight themes. `config.json`'s six ids
//! name the families; a light id stands for its dark sibling and the
//! reverse (the schema's `codeTheme`), so the cut follows the mode. One
//! Light is One Dark Pro's light cut. Their palettes' notices are in
//! `assets/themes/code/LICENSE`.

use gpui_component::highlighter::HighlightThemeStyle;

/// A code theme's family.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CodeTheme {
    /// Catppuccin: Mocha dark, Latte light. The schema's default.
    #[default]
    Catppuccin,
    /// GitHub's: Dark and Light.
    Github,
    /// One Dark Pro, and One Light.
    OneDarkPro,
    /// Solarized: Dark and Light.
    Solarized,
}

impl CodeTheme {
    /// Every family, in Appearance's order.
    pub const ALL: [Self; 4] = [
        Self::Catppuccin,
        Self::Github,
        Self::OneDarkPro,
        Self::Solarized,
    ];

    /// The family `config.json`'s `app.appearance.codeTheme` id names;
    /// `None` for an id the schema doesn't have.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "catppuccin-mocha" | "catppuccin-latte" => Some(Self::Catppuccin),
            "github-dark" | "github-light" => Some(Self::Github),
            "one-dark-pro" => Some(Self::OneDarkPro),
            "solarized-dark" => Some(Self::Solarized),
            _ => None,
        }
    }

    /// Its cut for light or `dark` mode, as gpui-component's highlight
    /// JSON.
    const fn json(self, dark: bool) -> &'static str {
        match (self, dark) {
            (Self::Catppuccin, true) => {
                include_str!("../../assets/themes/code/catppuccin-mocha.json")
            }
            (Self::Catppuccin, false) => {
                include_str!("../../assets/themes/code/catppuccin-latte.json")
            }
            (Self::Github, true) => include_str!("../../assets/themes/code/github-dark.json"),
            (Self::Github, false) => include_str!("../../assets/themes/code/github-light.json"),
            (Self::OneDarkPro, true) => include_str!("../../assets/themes/code/one-dark-pro.json"),
            (Self::OneDarkPro, false) => include_str!("../../assets/themes/code/one-light.json"),
            (Self::Solarized, true) => include_str!("../../assets/themes/code/solarized-dark.json"),
            (Self::Solarized, false) => {
                include_str!("../../assets/themes/code/solarized-light.json")
            }
        }
    }

    /// A colour of its cut for light or `dark` mode, for a preview drawn
    /// by hand: `editor.background`, `editor.foreground`,
    /// `editor.line_number`, or a syntax scope's (`keyword`, `string`,
    /// `function`, `comment`, `type`, `number`…). `None` where the cut has
    /// none.
    #[must_use]
    pub fn color(self, dark: bool, key: &str) -> Option<gpui::Hsla> {
        let json: serde_json::Value = serde_json::from_str(self.json(dark)).ok()?;
        let text = json
            .get(key)
            .or_else(|| {
                json.get("syntax")
                    .and_then(|syntax| syntax.get(key))
                    .and_then(|style| style.get("color"))
            })?
            .as_str()?;
        gpui::Rgba::try_from(text).ok().map(Into::into)
    }

    /// Its cut for light or `dark` mode; `None`, logged, if it doesn't read.
    pub(super) fn highlight(self, dark: bool) -> Option<HighlightThemeStyle> {
        serde_json::from_str(self.json(dark))
            .inspect_err(
                |error| tracing::error!(%error, ?self, dark, "couldn't read the code theme"),
            )
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::CodeTheme;

    /// Each cut's syntax scopes, as the file names them.
    fn scopes(theme: CodeTheme, dark: bool) -> BTreeSet<String> {
        let json: serde_json::Value = serde_json::from_str(theme.json(dark)).unwrap();
        json["syntax"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect()
    }

    #[test]
    fn a_preview_reads_the_cuts_colours() {
        for theme in CodeTheme::ALL {
            for dark in [false, true] {
                for key in [
                    "editor.background",
                    "editor.foreground",
                    "keyword",
                    "string",
                ] {
                    assert!(theme.color(dark, key).is_some(), "{theme:?} {dark} {key}");
                }
            }
        }
        assert!(CodeTheme::Catppuccin.color(true, "no-such-scope").is_none());
    }

    #[test]
    fn every_cut_reads_and_sets_the_same_scopes() {
        let first = scopes(CodeTheme::Catppuccin, true);
        assert!(first.len() > 30, "{first:?}");
        for theme in CodeTheme::ALL {
            for dark in [false, true] {
                let style = theme.highlight(dark).unwrap();
                assert!(style.editor_background.is_some(), "{theme:?} {dark}");
                assert!(style.syntax.style("keyword").is_some(), "{theme:?} {dark}");
                assert_eq!(scopes(theme, dark), first, "{theme:?} {dark}");
            }
        }
    }

    /// Every scope a file names is one gpui-component reads, so none is
    /// silently dropped.
    #[test]
    fn every_scope_is_one_the_highlighter_reads() {
        let style = CodeTheme::OneDarkPro.highlight(true).unwrap();
        for scope in scopes(CodeTheme::OneDarkPro, true) {
            // The highlighter asks for `comment.doc`; serde reads its field
            // as `comment_doc`.
            let asked = if scope == "comment_doc" {
                "comment.doc".to_owned()
            } else {
                scope
            };
            assert!(style.syntax.style(&asked).is_some(), "{asked}");
        }
    }

    #[test]
    fn the_six_ids_name_four_families() {
        let ids = [
            ("catppuccin-mocha", CodeTheme::Catppuccin),
            ("catppuccin-latte", CodeTheme::Catppuccin),
            ("github-dark", CodeTheme::Github),
            ("github-light", CodeTheme::Github),
            ("one-dark-pro", CodeTheme::OneDarkPro),
            ("solarized-dark", CodeTheme::Solarized),
        ];
        for (id, family) in ids {
            assert_eq!(CodeTheme::from_id(id), Some(family), "{id}");
        }
        assert_eq!(CodeTheme::from_id("blue"), None);
        assert_eq!(CodeTheme::from_id("one-light"), None);
    }
}
