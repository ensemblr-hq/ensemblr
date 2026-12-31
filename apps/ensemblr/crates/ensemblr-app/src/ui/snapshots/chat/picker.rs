//! The model picker's scenes (climb 3): each state of the shared picker
//! as the composer opens it, and the composer's model control on each
//! Harness with a long name. Rendered at every size in both chromes (ADR
//! 0116): the picker sizes its list from the window's height.

use ensemblr_core::catalogue::{Catalogue, ModelEntry};
use ensemblr_core::{HarnessId, ThinkingLevel};
use ensemblr_ui::model_picker::{ModelPicker, Tab};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Context, Entity, Window};

use super::super::{Scene, fixtures, scene};
use super::composer::{app_with, catalogue, chat_window, open_session, three_tabs};
use crate::model::chat::TabKey;
use crate::model::chat::draft::Draft;
use crate::model::workspaces::testing::workspace_id;
use crate::ui::chat::composer::ComposerView;

/// The draft tab the open-picker scenes use: nothing sent, nothing held.
const DRAFT: u32 = 9_101;

/// This file's scenes.
pub(super) fn scenes() -> Vec<Scene> {
    vec![
        scene("picker-harness", harness),
        scene("picker-harness-muse", harness_muse),
        scene("picker-favorites-empty", favorites_empty),
        scene("picker-favorites", favorites),
        scene("picker-search", search),
        scene("picker-search-none", search_none),
        scene("picker-levels", levels),
        scene("picker-fast", fast),
        scene("picker-keyboard", keyboard),
        scene("picker-held", held),
        scene("picker-footer", footer),
        scene("picker-trigger-claude", trigger_claude),
        scene("picker-trigger-codex", trigger_codex),
        scene("picker-trigger-pi", trigger_pi),
        scene("picker-trigger-muse", trigger_muse),
    ]
}

/// The scenes' catalogue: the composer's, with a Pi model whose name
/// runs long and Muse Code's two.
fn models() -> Catalogue {
    let mut models: Vec<ModelEntry> = catalogue()
        .groups
        .into_iter()
        .flat_map(|group| group.models)
        .collect();
    models.push(ModelEntry {
        id: "openrouter/qwen/qwen3-coder-480b-a35b-instruct".to_owned(),
        harness: HarnessId::Pi,
        provider: "openrouter".to_owned(),
        display_name: "Qwen3 Coder 480B A35B Instruct Turbo".to_owned(),
        levels: vec![
            ThinkingLevel::Low,
            ThinkingLevel::Medium,
            ThinkingLevel::High,
        ],
        default_level: Some(ThinkingLevel::Medium),
        is_default: false,
        context_window: Some(262_144),
    });
    models.push(ModelEntry {
        id: "google/gemini-3-pro".to_owned(),
        harness: HarnessId::Pi,
        provider: "google".to_owned(),
        display_name: "Gemini 3 Pro".to_owned(),
        levels: Vec::new(),
        default_level: None,
        is_default: false,
        context_window: Some(1_000_000),
    });
    models.extend(
        [("muse/spark", "Muse Spark"), ("muse/ember", "Muse Ember")].map(|(id, name)| ModelEntry {
            id: id.to_owned(),
            harness: HarnessId::Muse,
            provider: "meta".to_owned(),
            display_name: name.to_owned(),
            levels: vec![
                ThinkingLevel::Low,
                ThinkingLevel::Medium,
                ThinkingLevel::High,
                ThinkingLevel::Xhigh,
            ],
            default_level: Some(ThinkingLevel::High),
            is_default: false,
            context_window: Some(1_000_000),
        }),
    );
    Catalogue::of(models)
}

/// The Main window on a draft tab running `model` at `level`, then
/// `drive` on its composer.
fn on_draft(
    model: Option<&str>,
    level: Option<ThinkingLevel>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
    drive: impl FnOnce(&Entity<ComposerView>, &mut Window, &mut App),
) -> AnyView {
    let draft = Draft {
        model: model.map(str::to_owned),
        thinking: level,
        ..Draft::default()
    };
    let mut app = app_with(three_tabs(), TabKey::Draft(DRAFT), Some(draft));
    app.chat_mut()
        .workspaces
        .entry(workspace_id(fixtures::SELECTED))
        .or_default()
        .drafts
        .push(DRAFT);
    chat_window(app, None, chrome, window, cx, |_, composer, window, cx| {
        if let Some(composer) = composer {
            let state = composer.read(cx).state().clone();
            state.update(cx, |state, _| state.set_catalogue(models()));
            drive(composer, window, cx);
        }
    })
}

/// Opens `composer`'s picker and runs `then` on it.
fn open(
    composer: &Entity<ComposerView>,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(&mut ModelPicker, &mut Window, &mut Context<'_, ModelPicker>),
) {
    composer.update(cx, |composer, cx| composer.toggle_picker(window, cx));
    if let Some(picker) = composer.read(cx).picker().cloned() {
        picker.update(cx, |picker, cx| then(picker, window, cx));
    }
}

/// A picker scene on the draft tab, Opus 4.1 at High.
fn picker_scene(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(&mut ModelPicker, &mut Window, &mut Context<'_, ModelPicker>) + 'static,
) -> AnyView {
    on_draft(
        Some("claude-opus-4-1"),
        Some(ThinkingLevel::High),
        chrome,
        window,
        cx,
        |composer, window, cx| open(composer, window, cx, then),
    )
}

/// Stars `keys` in the picker's own copy.
fn starred(picker: &mut ModelPicker, keys: &[&str], cx: &mut Context<'_, ModelPicker>) {
    let mut data = picker.data().clone();
    data.starred = keys.iter().map(|key| (*key).to_owned().into()).collect();
    picker.set_data(data, cx);
}

/// One Harness's tab, the current model checked and highlighted.
fn harness(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    picker_scene(chrome, window, cx, |_, _, _| {})
}

/// Returns the scene of Muse Code's tab open on its current model, in
/// `chrome` and `window` through `cx`.
fn harness_muse(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    on_draft(
        Some("muse/spark"),
        Some(ThinkingLevel::High),
        chrome,
        window,
        cx,
        |composer, window, cx| open(composer, window, cx, |_, _, _| {}),
    )
}

/// Favorites with nothing starred.
fn favorites_empty(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    picker_scene(chrome, window, cx, |picker, window, cx| {
        picker.select_tab(Tab::Favorites, window, cx);
    })
}

/// Favorites across three Harnesses.
fn favorites(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    picker_scene(chrome, window, cx, |picker, window, cx| {
        starred(
            picker,
            &[
                "claude-sonnet-4-5",
                "gpt-5.2-codex",
                "openrouter/qwen/qwen3-coder-480b-a35b-instruct",
            ],
            cx,
        );
        picker.select_tab(Tab::Favorites, window, cx);
    })
}

/// A search that finds models in two Harnesses.
fn search(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    picker_scene(chrome, window, cx, |picker, window, cx| {
        picker.search("4", window, cx);
    })
}

/// A search that finds nothing.
fn search_none(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    picker_scene(chrome, window, cx, |picker, window, cx| {
        picker.search("llama", window, cx);
    })
}

/// The keyboard in the levels column, a level highlighted.
fn levels(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    picker_scene(chrome, window, cx, |picker, window, cx| {
        picker.cross(true, cx);
        picker.step(1, window, cx);
    })
}

/// Fast on, where a Harness has it: no Harness does yet, so the scene
/// gives the picker the toggle itself.
fn fast(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    picker_scene(chrome, window, cx, |picker, _, cx| {
        let mut data = picker.data().clone();
        data.fast = Some(true);
        picker.set_data(data, cx);
    })
}

/// The highlight moved down the list by the keyboard.
fn keyboard(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    picker_scene(chrome, window, cx, |picker, window, cx| {
        picker.step(2, window, cx);
    })
}

/// A Claude Code Session that has sent, Codex's tab shown: its models
/// held with the reason.
fn held(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = app_with(three_tabs(), TabKey::Session(open_session()), None);
    chat_window(
        app,
        Some(ensemblr_client::SessionDetail::default()),
        chrome,
        window,
        cx,
        |_, composer, window, cx| {
            if let Some(composer) = composer {
                let state = composer.read(cx).state().clone();
                state.update(cx, |state, _| state.set_catalogue(models()));
                open(composer, window, cx, |picker, window, cx| {
                    let codex = picker
                        .data()
                        .harnesses
                        .iter()
                        .position(|harness| harness.name.as_ref() == "Codex")
                        .unwrap_or(1);
                    picker.select_tab(Tab::Harness(codex), window, cx);
                });
            }
        },
    )
}

/// The Permission mode's list open over the footer.
fn footer(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    picker_scene(chrome, window, cx, |picker, _, cx| {
        picker.toggle_footer(0, cx);
    })
}

/// The control on Claude Code.
fn trigger_claude(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    on_draft(
        Some("claude-opus-4-1"),
        Some(ThinkingLevel::Xhigh),
        chrome,
        window,
        cx,
        |_, _, _| {},
    )
}

/// The control on Codex.
fn trigger_codex(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    on_draft(
        Some("gpt-5.2-codex"),
        Some(ThinkingLevel::High),
        chrome,
        window,
        cx,
        |_, _, _| {},
    )
}

/// Returns the scene of the control on Muse Code, in `chrome` and `window`
/// through `cx`.
fn trigger_muse(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    on_draft(
        Some("muse/spark"),
        Some(ThinkingLevel::High),
        chrome,
        window,
        cx,
        |_, _, _| {},
    )
}

/// The control on Pi, with a long name.
fn trigger_pi(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    on_draft(
        Some("openrouter/qwen/qwen3-coder-480b-a35b-instruct"),
        None,
        chrome,
        window,
        cx,
        |_, _, _| {},
    )
}
