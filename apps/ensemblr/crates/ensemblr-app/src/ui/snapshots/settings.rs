//! Builder C's scenes: the You panes, field diagnostics, the unparseable block, the root's confirmations, the models list (plan §3.6 #1–16).

use std::path::PathBuf;

use ensemblr_client::settings::{ConfigDiagnostic, ConfigSnapshot, FileState};
use ensemblr_core::catalogue::{Catalogue, ModelEntry};
use ensemblr_core::config::resolve::{Resolved, Source};
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::root::{ManagedDir, RootInfo, RootProblem, RootSource, RootVerdict};
use ensemblr_core::setup::Fact;
use ensemblr_core::{Diagnostic, DiagnosticCode, HarnessId, Severity, ThinkingLevel};
use ensemblr_ui::snapshots::{FROZEN_AT, SIZES};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window};
use serde_json::{Value, json};

use super::fixtures::crowded;
use super::{Chromes, Scene};
use crate::model::View;
use crate::model::settings::root::Confirm;
use crate::model::settings::{Pane, Route};
use crate::state::app::AppState;
use crate::state::config::ConfigModel;
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::ui::main_window::MainWindow;
use crate::ui::settings::row::scenes;

/// Every scene of the You panes.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("settings-general", general),
        scene("settings-about", about),
        scene("settings-models", models),
        scene("settings-harnesses", harnesses),
        scene("settings-environment", environment),
        scene("settings-git", git),
        scene("settings-appearance", appearance),
        scene("settings-integrations", integrations),
        scene("settings-diagnostics", diagnostics),
        scene("settings-shortcuts", shortcuts),
        scene("settings-experimental", experimental),
        scene("settings-harnesses-codex-signed-out", codex_signed_out),
        scene("settings-harnesses-pi", pi_tab),
        scene("settings-harnesses-test-agent", test_agent),
        scene("settings-field-diagnostic", field_diagnostic),
        scene("settings-unparseable", unparseable),
        scene("settings-root-confirm", root_confirm),
        scene("settings-root-refused", root_refused),
        scene("settings-models-visibility", models_visibility),
        scene("settings-models-text-generation", models_text_generation),
    ]
}

/// One value the fixture sets.
type Set = (SettingId, Value, Source, bool);

/// A realistic config: every setting at its default but `set`, which
/// `config.json` (or the managed layer) sets.
pub(super) fn snapshot(set: &[Set]) -> ConfigSnapshot {
    let values = SettingId::ALL
        .iter()
        .map(|id| {
            set.iter().find(|(set, ..)| set == id).map_or_else(
                || Resolved {
                    id: *id,
                    value: id.spec().map_or(Value::Null, |spec| (spec.default)()),
                    source: Source::BuiltIn,
                    locked: false,
                },
                |(id, value, source, locked)| Resolved {
                    id: *id,
                    value: value.clone(),
                    source: *source,
                    locked: *locked,
                },
            )
        })
        .collect();
    ConfigSnapshot {
        revision: 7,
        path: PathBuf::from("/Users/you/Library/Application Support/Ensemblr/config.json"),
        file: FileState::Parsed,
        last_good_at_ms: Some(FROZEN_AT - 14 * 60_000),
        values,
        diagnostics: Vec::new(),
        root: RootInfo {
            path: PathBuf::from("/Users/you/Ensemblr"),
            source: RootSource::Default,
        },
    }
}

/// The values every pane's scene sets: some from the file, one locked.
pub(super) fn usual() -> Vec<Set> {
    let file = |id, value| (id, value, Source::Config, false);
    vec![
        file(SettingId::SendShortcut, json!("mod+enter")),
        file(SettingId::FollowUpBehavior, json!("queue")),
        file(SettingId::BranchPrefixSource, json!("custom")),
        file(SettingId::BranchPrefixCustom, json!("you")),
        file(SettingId::ArchiveAfterMerge, json!(true)),
        file(SettingId::DefaultModel, json!("claude-sonnet-4-5")),
        file(SettingId::DefaultThinkingLevel, json!("high")),
        file(SettingId::CodeTheme, json!("github-dark")),
        file(SettingId::TerminalFontSize, json!(13)),
        file(SettingId::DictationEnabled, json!(true)),
        file(
            SettingId::Environment,
            json!({"DEBUG": "ensemblr:*", "NO_PROXY": "localhost,127.0.0.1"}),
        ),
        (
            SettingId::PermissionMode,
            json!("approval-required"),
            Source::Managed,
            true,
        ),
        (
            SettingId::CoAuthorEnsemblr,
            json!(false),
            Source::Managed,
            true,
        ),
    ]
}

/// Returns the setup checks: Claude Code ready and signed in, Codex signed
/// out, Pi and Muse Code missing, `gh` signed out, each with the role the daemon gives it
/// once Claude Code is ready.
fn setup_report() -> ensemblr_core::setup::SetupReport {
    use crate::model::onboarding::testing;
    let mut report = testing::none_ready();
    for check in &mut report.checks {
        if check.id == ensemblr_core::setup::CheckId::Harness(HarnessId::ClaudeCode) {
            *check = testing::ready(
                HarnessId::ClaudeCode,
                "2.4.1",
                "/Users/you/.local/bin/claude",
            );
            check
                .facts
                .push(Fact::Account("you@example.com".to_owned()));
        }
    }
    ensemblr_core::setup::report(report.checks, &[])
}

/// A Harness's models for the fixture catalogue.
fn models_of(harness: HarnessId, provider: &str, names: &[(&str, &str)]) -> Vec<ModelEntry> {
    names
        .iter()
        .map(|(id, name)| ModelEntry {
            id: (*id).to_owned(),
            harness,
            provider: provider.to_owned(),
            display_name: (*name).to_owned(),
            levels: vec![
                ThinkingLevel::Low,
                ThinkingLevel::Medium,
                ThinkingLevel::High,
            ],
            default_level: Some(ThinkingLevel::Medium),
            is_default: *id == "claude-sonnet-4-5",
            context_window: Some(200_000),
        })
        .collect()
}

/// A small catalogue: four Harnesses, a provider each.
fn catalogue() -> Catalogue {
    Catalogue::of(small_models())
}

/// The small catalogue's models.
fn small_models() -> Vec<ModelEntry> {
    let mut models = models_of(
        HarnessId::ClaudeCode,
        "anthropic",
        &[
            ("claude-opus-4-1", "Claude Opus 4.1"),
            ("claude-sonnet-4-5", "Claude Sonnet 4.5"),
            ("claude-haiku-4-5", "Claude Haiku 4.5"),
        ],
    );
    models.extend(models_of(
        HarnessId::Codex,
        "openai",
        &[("gpt-5-codex", "GPT-5 Codex"), ("gpt-5", "GPT-5")],
    ));
    models.extend(models_of(
        HarnessId::Pi,
        "mistral",
        &[
            ("mistral-large", "Mistral Large"),
            ("codestral", "Codestral"),
        ],
    ));
    models.extend(models_of(
        HarnessId::Muse,
        "meta",
        &[("muse/spark", "Muse Spark"), ("muse/ember", "Muse Ember")],
    ));
    models
}

/// The small catalogue's models, the configured one among them, then 240
/// models over 9 providers, as Pi lists them.
fn big_catalogue() -> Catalogue {
    const PROVIDERS: [&str; 9] = [
        "anthropic",
        "openai",
        "google",
        "mistral",
        "xai",
        "deepseek",
        "openrouter",
        "groq",
        "ollama",
    ];
    const FAMILIES: [&str; 6] = ["sonnet", "mini", "flash", "large", "coder", "nano"];
    let models = (0..240).map(|n: usize| {
        let provider = PROVIDERS
            .get(n % PROVIDERS.len())
            .copied()
            .unwrap_or("ollama");
        let family = FAMILIES
            .get(n / PROVIDERS.len() % FAMILIES.len())
            .copied()
            .unwrap_or("mini");
        let id = format!("{provider}/{family}-{}", n / 54 + 1);
        ModelEntry {
            display_name: format!(
                "{} {family} {}",
                crate::strings::settings_rows::models::provider(provider),
                n / 54 + 1
            ),
            id,
            harness: HarnessId::Pi,
            provider: provider.to_owned(),
            levels: Vec::new(),
            default_level: None,
            is_default: false,
            context_window: None,
        }
    });
    Catalogue::of(small_models().into_iter().chain(models))
}

/// The Main window on Settings at `pane`, its config `snapshot`, after
/// `then` set anything else.
pub(super) fn on_settings(
    pane: Pane,
    snapshot: ConfigSnapshot,
    then: impl FnOnce(&Entity<ConfigModel>, &mut App),
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let app = cx.new(|_| crowded());
    on_settings_in(&app, pane, snapshot, then, chrome, window, cx)
}

/// [`on_settings`] over an `app` the caller prepared.
pub(super) fn on_settings_in(
    app: &Entity<AppState>,
    pane: Pane,
    snapshot: ConfigSnapshot,
    then: impl FnOnce(&Entity<ConfigModel>, &mut App),
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    Prefs::offline(app, cx);
    if let Some(config) = Prefs::get(cx).map(|prefs| prefs.config.clone()) {
        config.update(cx, |config, cx| {
            config.receive(snapshot, cx);
            config.set_catalogue(catalogue(), cx);
            config.set_daemon_version(env!("CARGO_PKG_VERSION"));
        });
        then(&config, cx);
    }
    if let Some(onboarding) = Prefs::get(cx).map(|prefs| prefs.onboarding.clone()) {
        onboarding.update(cx, |onboarding, cx| {
            onboarding.set_report(setup_report(), cx);
        });
    }
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    app.update(cx, |app: &mut AppState, cx| {
        app.show(View::Settings(Route::to(pane)), cx);
    });
    main.into()
}

/// `pane` over the usual config with `id` set to `value` in `config.json`,
/// drawn with `chrome` in `window` through `cx`. Returns the view.
pub(super) fn usual_pane_with(
    pane: Pane,
    id: SettingId,
    value: Value,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let mut set = usual();
    set.push((id, value, Source::Config, false));
    on_settings(pane, snapshot(&set), |_, _| {}, chrome, window, cx)
}

/// A pane with the usual config.
pub(super) fn usual_pane(pane: Pane, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    on_settings(pane, snapshot(&usual()), |_, _| {}, chrome, window, cx)
}

fn about(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual_pane(Pane::About, chrome, window, cx)
}

fn general(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual_pane(Pane::General, chrome, window, cx)
}

fn models(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual_pane(Pane::Models, chrome, window, cx)
}

fn harnesses(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual_pane(Pane::Harnesses, chrome, window, cx)
}

fn environment(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual_pane(Pane::Environment, chrome, window, cx)
}

fn git(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual_pane(Pane::Git, chrome, window, cx)
}

pub(super) fn appearance(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual_pane(Pane::Appearance, chrome, window, cx)
}

fn integrations(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual_pane(Pane::Integrations, chrome, window, cx)
}

fn diagnostics(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual_pane(Pane::Diagnostics, chrome, window, cx)
}

fn shortcuts(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual_pane(Pane::Shortcuts, chrome, window, cx)
}

fn experimental(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual_pane(Pane::Experimental, chrome, window, cx)
}

/// Harnesses on the test agent: its own mark, and no program row.
fn test_agent(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    cx.set_global(scenes::StartTab(HarnessId::Fake));
    usual_pane(Pane::Harnesses, chrome, window, cx)
}

/// Harnesses on Codex's tab: it isn't signed in.
fn codex_signed_out(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    cx.set_global(scenes::StartTab(HarnessId::Codex));
    usual_pane(Pane::Harnesses, chrome, window, cx)
}

fn pi_tab(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    cx.set_global(scenes::StartTab(HarnessId::Pi));
    usual_pane(Pane::Harnesses, chrome, window, cx)
}

/// Appearance with `theme: "blue"`, ignored, and its line under the row.
fn field_diagnostic(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let initial = snapshot(&usual());
    settings_scene(
        Pane::Appearance,
        ConfigSnapshot {
            diagnostics: vec![ConfigDiagnostic {
                setting: Some(SettingId::Theme),
                found: Some(json!("blue")),
                diagnostic: Diagnostic {
                    severity: Severity::Warning,
                    path: "app.appearance.theme".to_owned(),
                    code: DiagnosticCode::InvalidValue,
                },
            }],
            ..initial
        },
        chrome,
        window,
        cx,
    )
}

/// `config.json` doesn't parse: the block error, every control off.
fn unparseable(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let initial = snapshot(&usual());
    settings_scene(
        Pane::General,
        ConfigSnapshot {
            file: FileState::Unparseable {
                line: 12,
                column: 4,
            },
            ..initial
        },
        chrome,
        window,
        cx,
    )
}

/// One Settings snapshot with no interaction after it opens.
fn settings_scene(
    pane: Pane,
    snapshot: ConfigSnapshot,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    on_settings(pane, snapshot, |_, _| {}, chrome, window, cx)
}

/// Returns General with the root's confirmation for `verdict` over it, drawn
/// with `chrome` in `window` of `cx`. The dialog opens after the build, since
/// it needs the window's root.
fn root_dialog(verdict: RootVerdict, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let view = on_settings(
        Pane::General,
        snapshot(&usual()),
        |_, _| {},
        chrome,
        window,
        cx,
    );
    if let Some(config) = Prefs::get(cx).map(|prefs| prefs.config.clone()) {
        let confirm = Confirm::of(
            PathBuf::from("/Users/you/Work/root"),
            verdict,
            Some(std::path::Path::new("/Users/you")),
        );
        window.defer(cx, move |window, cx| {
            scenes::open_root_confirm(config, confirm, window, cx);
        });
    }
    view
}

/// The confirmation, the folder already holding repositories.
fn root_confirm(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let verdict = RootVerdict::Shared {
        dirs: vec![ManagedDir::Repos],
    };
    root_dialog(verdict, chrome, window, cx)
}

/// The confirmation, refused: the folder holds other things.
fn root_refused(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let verdict = RootVerdict::Refused {
        problem: RootProblem::UnmanagedContent { entries: 3 },
    };
    root_dialog(verdict, chrome, window, cx)
}

/// Models with 240 models, filtered "son".
pub(super) fn models_visibility(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    cx.set_global(scenes::StartFilter("son".to_owned()));
    on_settings(
        Pane::Models,
        snapshot(&usual()),
        |config, cx| config.update(cx, |config, cx| config.set_catalogue(big_catalogue(), cx)),
        chrome,
        window,
        cx,
    )
}

/// Models with a Text generation model set and Advanced open, holding the
/// user's title instructions (ADR 0147).
pub(super) fn models_text_generation(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    cx.set_global(scenes::StartAdvanced);
    let mut set = usual();
    let file = |id, value| (id, value, Source::Config, false);
    set.extend([
        file(SettingId::TextGenerationModel, json!("gpt-5")),
        file(SettingId::TextGenerationThinkingLevel, json!("low")),
        file(
            SettingId::TitleInstructions,
            json!("Keep titles to a few words. Name the file or feature first."),
        ),
    ]);
    on_settings(Pane::Models, snapshot(&set), |_, _| {}, chrome, window, cx)
}
