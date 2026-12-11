//! Harnesses (`app.providers` in the file; phase 15 Q1): one tab each for
//! Claude Code, Codex and Pi, with the executable and its source, Claude
//! Code's sub-agents, and the read-only tools (phase 15 §1.2, Builder C).

use ensemblr_client::{HarnessInfo, Readiness, VersionFit};
use ensemblr_core::HarnessId;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::setup::CheckId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::{group, section};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyView, App, AppContext as _, Context, Entity, FontWeight, IntoElement,
    ParentElement as _, PathPromptOptions, Render, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::tab::Tab;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use serde_json::Value;

use super::diagnostics::setup_report;
use super::pane::{Blank, PaneContext};
use super::row::form::{Form, stack};
use super::row::setting_row;
use crate::model::fix_row;
use crate::model::settings::Pane;
use crate::model::settings::panes::GroupId;
use crate::state::app::AppState;
use crate::strings::environments as env_words;
use crate::strings::fixes;
use crate::strings::settings_rows::{self as rows, harnesses as words};
use crate::strings::sidebar::harness as harness_name;

/// The Harnesses, in their tabs' order.
const TABS: [HarnessId; 3] = [HarnessId::ClaudeCode, HarnessId::Codex, HarnessId::Pi];

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let Some(config) = context.config.clone() else {
        return Blank::view(cx);
    };
    let app = context.app.clone();
    cx.new(|cx| HarnessesPane {
        form: Form::new(Pane::Harnesses, config, window, cx),
        app,
        tab: first_tab(cx),
        _report: crate::state::prefs::Prefs::get(cx)
            .map(|prefs| prefs.onboarding.clone())
            .map(|onboarding| cx.observe(&onboarding, |_, _, cx| cx.notify())),
    })
    .into()
}

/// The tab Harnesses opens on: a scene can pick it.
fn first_tab(cx: &App) -> HarnessId {
    #[cfg(any(test, feature = "ui-snapshots"))]
    if let Some(tab) = cx.try_global::<StartTab>() {
        return tab.0;
    }
    let _ = cx;
    HarnessId::ClaudeCode
}

/// The tab a scene opens Harnesses on.
#[cfg(any(test, feature = "ui-snapshots"))]
#[derive(Debug, Clone, Copy)]
pub(crate) struct StartTab(pub(crate) HarnessId);

#[cfg(any(test, feature = "ui-snapshots"))]
impl gpui::Global for StartTab {}

/// Harnesses, while it shows.
struct HarnessesPane {
    form: Form,
    app: Entity<AppState>,
    tab: HarnessId,
    /// The checks' report: an Install or a Sign-in changes it as it goes.
    _report: Option<gpui::Subscription>,
}

impl std::fmt::Debug for HarnessesPane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HarnessesPane")
            .field("tab", &self.tab)
            .finish_non_exhaustive()
    }
}

/// Each Harness's executable setting; the test agent runs no program.
const fn executable(harness: HarnessId) -> Option<SettingId> {
    match harness {
        HarnessId::ClaudeCode => Some(SettingId::ClaudeExecutablePath),
        HarnessId::Codex => Some(SettingId::CodexExecutablePath),
        HarnessId::Pi => Some(SettingId::PiExecutablePath),
        HarnessId::Fake => None,
    }
}

/// A Harness's mark, from `ensemblr-ui`'s icons: the test agent's is a
/// neutral one, never another Harness's.
pub(crate) const fn mark_path(harness: HarnessId) -> &'static str {
    match harness {
        HarnessId::ClaudeCode => "icons/claude.svg",
        HarnessId::Codex => "icons/codex.svg",
        HarnessId::Pi => "icons/pi.svg",
        HarnessId::Fake => "icons/test-tube.svg",
    }
}

/// A Harness's mark.
fn mark(harness: HarnessId) -> Icon {
    Icon::default().path(mark_path(harness))
}

impl HarnessesPane {
    /// The tabs, one per Harness with its mark.
    fn tabs(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let tabs = TABS.map(|harness| {
            Tab::new()
                .prefix(mark(harness).small())
                .label(harness_name(harness))
        });
        let chosen = TABS.iter().position(|harness| *harness == self.tab);
        super::tabs::strip("harness-tabs", tabs, chosen)
            .on_click(cx.listener(|this, index: &usize, _, cx| {
                if let Some(harness) = TABS.get(*index) {
                    this.tab = *harness;
                    cx.notify();
                }
            }))
            .into_any_element()
    }

    /// The Harness's status: its state, version, program and the setup
    /// check's fixes, read through `cx`. Returns the card.
    ///
    /// Another Environment's Harnesses are its daemon's to report, and the
    /// setup checks are this computer's: another's fixes run there. The
    /// heading names the Harness and its state, so the check adds only what
    /// to do about it, its Check again by the pill it answers. The account,
    /// with Sign in again for a Harness signed in on this computer, is prose
    /// and not a value to copy, so it keeps the UI font (`commands.rs`).
    fn status(&self, cx: &App) -> AnyElement {
        let env = self.form.config().read(cx).env();
        let app = self.app.read(cx);
        let store = match env {
            Some(env) => app.store_for(env),
            None => Some(app.store()),
        };
        let info: Option<HarnessInfo> = store
            .and_then(|store| {
                store
                    .harnesses()
                    .iter()
                    .find(|info| info.harness == self.tab)
            })
            .cloned();
        let readiness = info
            .as_ref()
            .map_or(Readiness::Unprobed, |info| info.readiness.clone());
        let version = match &readiness {
            Readiness::Ready { version, .. } => Some(version.clone()),
            _ => None,
        };
        let program = info
            .and_then(|info| info.program)
            .map(|program| program.display().to_string());
        let mono = |text: String| {
            div()
                .text_small()
                .font_family(cx.theme().mono_font_family.clone())
                .text_color(cx.theme().muted_foreground)
                .child(text)
        };
        let report = env.is_none().then(|| setup_report(cx)).flatten();
        let found = report.and_then(|report| {
            report
                .checks
                .into_iter()
                .find(|check| check.id == CheckId::Harness(self.tab))
        });
        let account = found
            .as_ref()
            .and_then(|check| fix_row::account(check))
            .map(str::to_owned);
        let signed_in = found.as_ref().is_some_and(|check| check.state.passes());
        let check = found.filter(|check| check.state != ensemblr_core::setup::CheckState::Passed);
        let head = h_flex()
            .gap_2()
            .px_4()
            .py_2()
            .child(mark(self.tab).size(px(20.)))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .child(harness_name(self.tab)),
                    )
                    .children(program.map(mono))
                    .children(account.map(|account| {
                        div()
                            .text_small()
                            .text_color(cx.theme().muted_foreground)
                            .child(fixes::signed_in_as(&account))
                    })),
            )
            .children(version.map(mono))
            .child(state(self.tab, &readiness, cx))
            .children(check.as_ref().and_then(crate::ui::setup::retry));
        let fixes = check.map(|check| {
            div()
                .px_4()
                .py_2()
                .child(crate::ui::setup::check_recovery(
                    &check,
                    words::readiness(&readiness),
                    None,
                    true,
                    cx,
                ))
                .into_any_element()
        });
        let again = (env.is_none() && signed_in)
            .then(|| crate::ui::setup::sign_in_again(self.tab, cx))
            .flatten()
            .map(|controls| div().px_4().py_2().child(controls).into_any_element());
        group(
            std::iter::once(head.into_any_element())
                .chain(fixes)
                .chain(again)
                .collect(),
            cx,
        )
        .into_any_element()
    }

    /// The program: where it was found, the override, Choose… and Reset.
    fn program(&self, cx: &App) -> AnyElement {
        let Some(id) = executable(self.tab) else {
            return div().into_any_element();
        };
        let Some(row) = self.form.row(id, cx) else {
            return div().into_any_element();
        };
        let set = row.text().map(str::to_owned);
        let off = row.off.is_some();
        // The file picker browses this computer, not the one edited.
        let elsewhere = self.form.config().read(cx).is_elsewhere();
        let config = self.form.config().clone();
        let choose = Button::new("harness-choose")
            .outline()
            .dense()
            .label(words::CHOOSE)
            .disabled(off || elsewhere)
            .when(elsewhere, |button| button.tip(env_words::PICK_ELSEWHERE))
            .on_click(move |_, _, cx| choose(config.clone(), id, cx));
        let config = self.form.config().clone();
        let reset = Button::new("harness-reset")
            .ghost()
            .dense()
            .label(words::RESET)
            .disabled(off || set.is_none())
            .on_click(move |_, _, cx| {
                config.update(cx, |config, cx| config.set(id, None, cx));
            });
        let description = set
            .as_deref()
            .map_or_else(|| words::FROM_PATH.to_string(), words::overridden);
        setting_row(
            words::PROGRAM,
            Some(description.into()),
            h_flex()
                .gap_1()
                .child(choose)
                .child(reset)
                .into_any_element(),
            &self.form.state(&row, cx),
            cx,
        )
    }
}

/// Asks for a program file and sets `id` to it.
fn choose(config: Entity<crate::state::config::ConfigModel>, id: SettingId, cx: &mut App) {
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(words::CHOOSE_PROMPT.into()),
    });
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(paths))) = paths.await else {
            return;
        };
        if let Some(path) = paths.into_iter().next() {
            let value = Some(Value::String(path.display().to_string()));
            cx.update(|cx| config.update(cx, |config, cx| config.set(id, value, cx)));
        }
    })
    .detach();
}

/// `harness`'s `readiness` as a pill in `cx`'s theme: ready in the finished
/// colour, a version newer than the tested ones included; an older one or
/// a problem neutral with its words (the design language, §2.3). Returns
/// the pill, after the mark of a newer version.
fn state(harness: HarnessId, readiness: &Readiness, cx: &App) -> AnyElement {
    let newer = matches!(
        readiness,
        Readiness::Ready {
            fit: VersionFit::Newer,
            ..
        }
    );
    let tone = match readiness {
        Readiness::Ready {
            fit: VersionFit::Tested | VersionFit::Newer,
            ..
        } => ensemblr_ui::pill::Tone::Finished,
        _ => ensemblr_ui::pill::Tone::Neutral,
    };
    h_flex()
        .flex_none()
        .gap_2()
        .children(newer.then(|| crate::ui::setup::newer_mark(harness, cx)))
        .child(ensemblr_ui::pill::pill(
            tone,
            words::readiness(readiness),
            cx,
        ))
        .into_any_element()
}

impl Render for HarnessesPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let mut sections = vec![self.tabs(cx), self.status(cx)];
        if executable(self.tab).is_some() {
            let program = group(vec![self.program(cx)], cx);
            sections.push(
                section(rows::group(GroupId::Executable), None, program, cx).into_any_element(),
            );
        }
        let tools = match self.tab {
            HarnessId::ClaudeCode => Some(SettingId::ClaudeReadOnlyTools),
            HarnessId::Pi => Some(SettingId::PiReadOnlyTools),
            HarnessId::Codex | HarnessId::Fake => None,
        };
        if self.tab == HarnessId::ClaudeCode {
            sections.push(self.form.group(GroupId::SubAgents, window, cx));
        }
        if let Some(tools) = tools {
            let body = self.form.body(&[tools], Vec::new(), window, cx);
            sections.push(
                section(
                    rows::group(GroupId::ReadOnlyTools),
                    rows::group_line(GroupId::ReadOnlyTools),
                    body,
                    cx,
                )
                .into_any_element(),
            );
        }
        stack(sections)
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::HarnessId;

    use super::{executable, mark_path};

    #[test]
    fn the_test_agent_borrows_no_harness_mark_and_has_no_program_row() {
        assert_eq!(executable(HarnessId::Fake), None);
        let fake = mark_path(HarnessId::Fake);
        for harness in [HarnessId::ClaudeCode, HarnessId::Codex, HarnessId::Pi] {
            assert_ne!(mark_path(harness), fake, "{harness:?}");
            assert!(executable(harness).is_some(), "{harness:?}");
        }
    }
}
