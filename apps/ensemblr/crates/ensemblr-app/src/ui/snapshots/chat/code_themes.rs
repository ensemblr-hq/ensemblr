//! An answer's code on each code theme's own surface: a `rust` block, a
//! `json` block and an inline span, after `theme::apply` with that family.

use ensemblr_client::SessionState;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::theme::{self, CodeTheme, Contrast, Look, Palette};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::super::{Chromes, Scene};
use super::composer::{MakeTimeline, timeline_window};
use super::fixtures;
use super::timeline::app;
use crate::state::chat::timeline::SessionTimeline;

const ANSWER: &str = r#"`Config::load` now falls back to the defaults:

```rust
pub fn load(path: &Path) -> Config {
    match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text).unwrap_or_default(),
        Err(_) => Config::default(),
    }
}
```

The file it reads looks like this:

```json
{ "theme": "dark", "retries": 3, "paths": ["src", "tests"], "strict": true }
```"#;

/// The scene's turn drawn on `code`'s cut.
fn themed(code: CodeTheme, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    theme::apply(Look::Ensemblr, Palette::Default, Contrast::Normal, code, cx);
    let build: MakeTimeline = Box::new(|_, cx| {
        let rows = vec![
            fixtures::prompt(1, 1, "What does loading the config do now?"),
            fixtures::text(2, 1, ANSWER),
        ];
        cx.new(|_| {
            SessionTimeline::with_rows(
                fixtures::session(),
                rows,
                Vec::new(),
                Some(fixtures::idle_detail()),
            )
        })
    });
    timeline_window(
        app(SessionState::Idle),
        Some(build),
        chrome,
        window,
        cx,
        |_, _, _, _| {},
    )
}

/// One scene per code theme family.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("timeline-code-theme-catppuccin", |c, w, cx| {
            themed(CodeTheme::Catppuccin, c, w, cx)
        }),
        scene("timeline-code-theme-github", |c, w, cx| {
            themed(CodeTheme::Github, c, w, cx)
        }),
        scene("timeline-code-theme-one-dark-pro", |c, w, cx| {
            themed(CodeTheme::OneDarkPro, c, w, cx)
        }),
        scene("timeline-code-theme-solarized", |c, w, cx| {
            themed(CodeTheme::Solarized, c, w, cx)
        }),
    ]
}
