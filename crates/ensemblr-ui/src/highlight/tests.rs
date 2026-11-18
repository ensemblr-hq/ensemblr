//! Spike 2 of phase 8's step 0, kept as a regression test: installing the
//! highlighter again after a fill makes the code blocks on screen ask
//! again and find their highlights, so tree-sitter runs on the worker,
//! once per content, and never inside a frame.

use gpui::base::Root;
use gpui::{
    AppContext as _, Context, Entity, HighlightStyle, IntoElement, ParentElement as _, Render,
    Styled as _, TestAppContext, VisualTestContext, Window, div,
};
use gpui_component::text::{TextView, TextViewState};

use super::HighlightCache;
use super::readable::{FLOOR, ratio};

/// JSON whose Catppuccin Latte colours are too faint for the light code
/// block as they come.
const JSON: &str = "```json\n{\"name\": \"ensemblr\", \"count\": 42, \"on\": true}\n```";

const CODE: &str = "```rust\nfn main() {\n    let answer = 42;\n}\n```";

/// Two answers showing the same code.
struct Blocks(Vec<Entity<TextViewState>>);

impl Render for Blocks {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div().size_full().children(self.0.iter().map(TextView::new))
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

#[gpui::test]
fn code_is_highlighted_off_the_ui_thread_and_once_per_content(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    cx.update(HighlightCache::install);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let texts = vec![
            cx.new(|cx| TextViewState::markdown(CODE, cx)),
            cx.new(|cx| TextViewState::markdown(CODE, cx)),
        ];
        let view = cx.new(|_| Blocks(texts));
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    draw(cx);
    let after = cx.update(|_, cx| HighlightCache::counts(cx));
    assert_eq!(
        (after.misses, after.highlighted),
        (2, 1),
        "both blocks missed once and the worker highlighted the code once: {after:?}"
    );
    assert!(
        after.hits >= 2,
        "both blocks found it after the fill: {after:?}"
    );

    cx.run_until_parked();
    draw(cx);
    let again = cx.update(|_, cx| HighlightCache::counts(cx));
    assert_eq!(
        again.highlighted, 1,
        "nothing is highlighted twice: {again:?}"
    );
}

/// Every syntax colour of `style`, by scope.
fn syntax_colours(
    style: &gpui_component::highlighter::HighlightThemeStyle,
) -> Vec<(String, gpui::Hsla)> {
    let value = serde_json::to_value(style).unwrap();
    let Some(syntax) = value.get("syntax").and_then(serde_json::Value::as_object) else {
        return Vec::new();
    };
    syntax
        .iter()
        .filter_map(|(scope, style)| {
            let text = style.get("color")?.as_str()?;
            let color: gpui::Hsla = gpui::Rgba::try_from(text).ok()?.into();
            Some((scope.clone(), color))
        })
        .collect()
}

/// Every code colour either app can show, in each look, palette's surface
/// and mode, reads at 4.5:1 on the code block once lifted: Concierge's own
/// highlight and each of Ensemblr's four code themes, on each look's
/// `muted`, with normal and increased contrast.
#[gpui::test]
fn every_code_colour_reads_on_the_code_block_in_light_and_dark(cx: &mut TestAppContext) {
    use crate::theme::{CodeTheme, Contrast, Look, Palette, apply, init_with};
    use gpui_component::{ActiveTheme as _, Theme, ThemeMode};

    let mut cases = 0;
    for look in [Look::Concierge, Look::Ensemblr] {
        cx.update(|cx| init_with(look, cx));
        let mut themes = vec![None];
        if look == Look::Ensemblr {
            themes.extend(CodeTheme::ALL.map(Some));
        }
        for code in themes {
            for contrast in [Contrast::Normal, Contrast::Increased] {
                if let Some(code) = code {
                    cx.update(|cx| apply(look, Palette::Default, contrast, code, cx));
                }
                for mode in [ThemeMode::Light, ThemeMode::Dark] {
                    cx.update(|cx| Theme::change(mode, None, cx));
                    let (style, muted, code_surface) = cx.update(|cx| {
                        (
                            cx.theme().highlight_theme.style.clone(),
                            cx.theme().muted,
                            crate::theme::code_surface(cx),
                        )
                    });
                    // Ensemblr's code draws on its theme's cut, then on `muted`.
                    let surface = code_surface.map_or(muted, |(background, _)| background);
                    assert_eq!(code_surface.is_some(), code.is_some(), "{look:?} {code:?}");
                    let colours = syntax_colours(&style);
                    assert!(colours.len() > 10, "{look:?} {code:?} {mode:?}");
                    for (scope, colour) in colours {
                        let lifted = super::lifted(
                            HighlightStyle {
                                color: Some(colour),
                                ..HighlightStyle::default()
                            },
                            [surface, muted],
                        )
                        .color
                        .unwrap_or(colour);
                        for on in [surface, muted] {
                            let ratio = ratio(lifted, on);
                            assert!(
                                ratio >= FLOOR,
                                "{look:?} {code:?} {contrast:?} {mode:?}: {scope} at {ratio:.2}"
                            );
                            cases += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(cases > 400, "{cases}");
}

/// The highlights the worker makes are the lifted ones: Catppuccin Latte's
/// JSON colours, too faint for the light code block as they come, read on
/// it.
#[gpui::test]
fn the_highlighter_lifts_faint_colours_on_the_code_blocks_surface(cx: &mut TestAppContext) {
    use crate::theme::{CodeTheme, Contrast, Look, Palette, apply, init_with};
    use gpui_component::{ActiveTheme as _, Theme, ThemeMode};

    // Each in an update of its own, as the apps do: a subscription made in
    // an update hears only what comes after it.
    cx.update(|cx| init_with(Look::Ensemblr, cx));
    cx.update(|cx| Theme::change(ThemeMode::Light, None, cx));
    cx.update(|cx| {
        apply(
            Look::Ensemblr,
            Palette::Default,
            Contrast::Normal,
            CodeTheme::Catppuccin,
            cx,
        );
    });
    let (_, cx) = cx.add_window_view(|window, cx| {
        let texts = vec![cx.new(|cx| TextViewState::markdown(JSON, cx))];
        let view = cx.new(|_| Blocks(texts));
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    draw(cx);
    cx.run_until_parked();
    draw(cx);
    cx.update(|_, cx| {
        let surface = cx.theme().muted;
        let raw = syntax_colours(&cx.theme().highlight_theme.style);
        assert!(
            raw.iter()
                .any(|(_, colour)| ratio(*colour, surface) < FLOOR),
            "the cut has a faint colour to lift"
        );
        let shared = &cx.global::<HighlightCache>().shared;
        let kept = super::lock(&shared.styles);
        let colours: Vec<gpui::Hsla> = kept
            .values()
            .flat_map(|(styles, _)| styles.iter().filter_map(|(_, style)| style.color))
            .collect();
        assert!(
            colours.len() >= 3,
            "{} blocks, {:?}: {colours:?}",
            kept.len(),
            HighlightCache::counts(cx)
        );
        for colour in colours {
            assert!(ratio(colour, surface) >= FLOOR, "{colour:?}");
        }
    });
}

/// gpui-component installs its own highlighter, which runs tree-sitter on
/// the UI thread, at every theme change: the cache installs itself again
/// after it, so code after a switch to dark is still the worker's.
#[gpui::test]
fn a_switch_to_dark_keeps_highlighting_off_the_ui_thread(cx: &mut TestAppContext) {
    use gpui_component::{Theme, ThemeMode};

    cx.update(|cx| crate::theme::init_with(crate::theme::Look::Concierge, cx));
    cx.update(|cx| Theme::change(ThemeMode::Dark, None, cx));
    let (_, cx) = cx.add_window_view(|window, cx| {
        let texts = vec![cx.new(|cx| TextViewState::markdown(CODE, cx))];
        let view = cx.new(|_| Blocks(texts));
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    draw(cx);
    cx.run_until_parked();
    let counts = cx.update(|_, cx| HighlightCache::counts(cx));
    assert_eq!((counts.misses, counts.highlighted), (1, 1), "{counts:?}");
}

/// The code theme reaches a block already on screen, keyed as the timeline
/// keys its text: after a switch from Catppuccin to GitHub the block asks
/// again, the worker highlights it again, and the colours it gets are
/// GitHub's dark cut's, lifted on the code block.
#[gpui::test]
fn a_code_theme_switch_recolours_the_code_on_screen(cx: &mut TestAppContext) {
    use crate::theme::{CodeTheme, Contrast, Look, Palette, apply, init_with};
    use gpui_component::{ActiveTheme as _, Theme, ThemeMode};

    struct Keyed;
    impl Render for Keyed {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            div().size_full().child(TextView::markdown("answer", JSON))
        }
    }
    fn settle(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            cx.run_until_parked();
            draw(cx);
        }
    }
    /// The colours of the highlights asked for last.
    fn newest(cx: &gpui::App) -> Vec<gpui::Hsla> {
        let shared = &cx.global::<HighlightCache>().shared;
        let kept = super::lock(&shared.styles);
        kept.values()
            .max_by_key(|(_, used)| *used)
            .map(|(styles, _)| styles.iter().filter_map(|(_, style)| style.color).collect())
            .unwrap_or_default()
    }
    let near = |a: gpui::Hsla, b: gpui::Hsla| {
        (a.h - b.h).abs() < 0.01 && (a.s - b.s).abs() < 0.01 && (a.l - b.l).abs() < 0.01
    };
    let code = |theme| {
        move |cx: &mut gpui::App| {
            apply(
                Look::Ensemblr,
                Palette::Default,
                Contrast::Normal,
                theme,
                cx,
            );
        }
    };

    cx.update(|cx| init_with(Look::Ensemblr, cx));
    cx.update(|cx| Theme::change(ThemeMode::Dark, None, cx));
    cx.update(code(CodeTheme::Catppuccin));
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Keyed);
        Root::new(view, window, cx)
    });
    settle(cx);
    let before = cx.update(|_, cx| newest(cx));
    assert!(!before.is_empty(), "the block is highlighted in Catppuccin");

    cx.update(|_, cx| code(CodeTheme::Github)(cx));
    settle(cx);
    cx.update(|_, cx| {
        let muted = cx.theme().muted;
        let surface = crate::theme::code_surface(cx).map_or(muted, |(background, _)| background);
        assert_eq!(
            crate::theme::code_look().surface,
            crate::theme::code_surface(cx),
            "the cache wrote the surface the Markdown styles read"
        );
        let github: Vec<gpui::Hsla> = syntax_colours(&cx.theme().highlight_theme.style)
            .into_iter()
            .map(|(_, colour)| {
                let style = HighlightStyle {
                    color: Some(colour),
                    ..HighlightStyle::default()
                };
                super::lifted(style, [surface, muted])
                    .color
                    .unwrap_or(colour)
            })
            .collect();
        let counts = HighlightCache::counts(cx);
        assert_eq!(
            counts.highlighted, 2,
            "highlighted again after the switch: {counts:?}"
        );
        let after = newest(cx);
        assert_ne!(before, after, "the colours changed");
        for colour in after {
            assert!(
                github.iter().any(|ours| near(*ours, colour)),
                "{colour:?} is GitHub's"
            );
        }
    });
}

/// A streaming block asks again at every delta: the worker highlights only
/// the newest version of it that is queued, and an older one that a block
/// asks for again is queued again.
#[gpui::test]
fn a_streaming_block_is_highlighted_once_for_its_newest_text(cx: &mut TestAppContext) {
    use gpui_component::highlighter::HighlightTheme;

    cx.update(HighlightCache::install);
    cx.update(|cx| {
        let shared = &cx.global::<HighlightCache>().shared;
        for code in ["fn", "fn a", "fn a()"] {
            shared.queue(super::Job {
                key: super::key("rust", code, 0),
                lang: "rust".into(),
                code: code.into(),
                theme: HighlightTheme::default_light(),
                surfaces: [gpui::white(); 2],
            });
        }
    });
    cx.run_until_parked();
    cx.update(|cx| {
        let shared = &cx.global::<HighlightCache>().shared;
        assert_eq!(HighlightCache::counts(cx).highlighted, 1);
        assert!(shared.hit(super::key("rust", "fn a()", 0)).is_some());
        assert!(super::lock(&shared.queued).is_empty());
    });
}
