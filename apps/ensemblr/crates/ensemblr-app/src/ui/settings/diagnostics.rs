//! Diagnostics: the setup checks with their fixes (B's `ui::setup`), the
//! daemon's facts, the diagnostics bundle, compacting the store, Re-run
//! wizard (phase 15 §1.11, Builder C).

use ensemblr_core::config::spec::SettingId;
use ensemblr_core::setup::SetupReport;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{fact, group, note, section, section_with_action};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    Action as _, AnyElement, AnyView, App, AppContext as _, Context, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Window, div,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};

use super::pane::{PaneContext, blank};
use super::row::form::{Form, stack};
use super::row::setting_row;
use crate::command::settings::{CopyDiagnosticsBundle, RunSetupWizard};
use crate::model::settings::Pane;
use crate::model::settings::panes::GroupId;
use crate::strings::settings_rows::diagnostics as words;
use crate::strings::settings_rows::forges as forge_words;
use crate::strings::settings_rows::{self as rows};

/// The setup report, once the checks have reported: the one the wizard
/// follows (`state::onboarding`'s seam with B's `Setup`).
pub(super) fn setup_report(cx: &App) -> Option<SetupReport> {
    let prefs = crate::state::prefs::Prefs::get(cx)?;
    let report = prefs.onboarding.read(cx).report();
    (!report.checks.is_empty()).then(|| report.clone())
}

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let Some(config) = context.config.clone() else {
        return blank(cx);
    };
    cx.new(|cx| {
        let pane = DiagnosticsPane {
            form: Form::new(Pane::Diagnostics, config.clone(), window, cx),
            daemon: None,
            compact: Compact::Idle,
            _report: crate::state::prefs::Prefs::get(cx)
                .map(|prefs| prefs.onboarding.clone())
                .map(|onboarding| cx.observe(&onboarding, |_, _, cx| cx.notify())),
        };
        let asked = config.update(cx, |config, cx| config.daemon_version(cx));
        cx.spawn(async move |this, cx| {
            let version = asked.await.ok();
            let _gone = this.update(cx, |pane: &mut DiagnosticsPane, cx| {
                pane.daemon = version;
                cx.notify();
            });
        })
        .detach();
        pane
    })
    .into()
}

/// Where Compact store is: its two clicks, then what it reclaimed.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Compact {
    /// Not asked.
    Idle,
    /// Compacting.
    Running,
    /// Done: the bytes reclaimed.
    Done(u64),
    /// It failed, and why.
    Failed(String),
}

/// Diagnostics, while it shows.
struct DiagnosticsPane {
    form: Form,
    /// The daemon's version, once it said.
    daemon: Option<String>,
    compact: Compact,
    /// The checks' report: it changes as an Install or a Sign-in goes on.
    _report: Option<gpui::Subscription>,
}

impl std::fmt::Debug for DiagnosticsPane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiagnosticsPane")
            .field("daemon", &self.daemon)
            .field("compact", &self.compact)
            .finish_non_exhaustive()
    }
}

impl DiagnosticsPane {
    /// The checks: each with its fixes and Retry, B's rows. The two forges'
    /// rows are their own section, first, so both forges' state shows
    /// without scrolling: GitHub and GitLab are equals, and one forge ready
    /// is enough. A sign-in row waits while its CLI isn't installed, and the
    /// ready forge leads. One Check all again sits by the Setup heading and
    /// covers the Setup rows only, as the Forges section has its own; each row
    /// that isn't Ready keeps its own.
    /// `own`: the rows are this computer's Environment's, where an Install
    /// and a Sign-in run by their buttons.
    fn checks(own: bool, cx: &App) -> Vec<AnyElement> {
        let report = setup_report(cx);
        let rows_of = |checks: Vec<&ensemblr_core::setup::Check>| -> Vec<AnyElement> {
            checks
                .into_iter()
                .map(|check| {
                    crate::ui::setup::check_row(check, crate::model::setup::dimmed(check), own, cx)
                })
                .collect()
        };
        let Some(report) = report.as_ref() else {
            let checking = div()
                .px_4()
                .py_2()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(words::CHECKING)
                .into_any_element();
            return vec![
                section(words::SETUP.get(), None, group(vec![checking], cx), cx).into_any_element(),
            ];
        };
        let (mut forges, setup): (Vec<_>, Vec<_>) = crate::model::setup::shown(report)
            .into_iter()
            .partition(|check| check.id.forge().is_some());
        let order = crate::model::onboarding::forge_checks(report);
        forges.retain(|check| !crate::model::forges::hidden(report, check.id));
        forges.sort_by_key(|check| order.iter().position(|id| *id == check.id));
        let line = if report.ready {
            words::READY.get()
        } else {
            words::NOT_READY.get()
        };
        let mut sections = Vec::new();
        if !forges.is_empty() {
            sections.push(
                section_with_action(
                    forge_words::FORGES.get(),
                    Some(forge_words::LINE.get().into()),
                    crate::ui::setup::check_forges(report, cx),
                    group(rows_of(forges), cx),
                    cx,
                )
                .into_any_element(),
            );
        }
        let check_all = crate::ui::setup::check_all(&setup, cx);
        sections.push(
            section_with_action(
                words::SETUP.get(),
                Some(line.into()),
                check_all,
                group(rows_of(setup), cx),
                cx,
            )
            .into_any_element(),
        );
        sections
    }

    /// The daemon's facts, and the bundle and Compact store.
    fn daemon(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let config = self.form.config().read(cx);
        let developer = self
            .form
            .row(SettingId::DeveloperMode, cx)
            .is_some_and(|row| row.on());
        let snapshot = config.snapshot();
        let mono = |text: String| {
            div()
                .text_small()
                .font_family(cx.theme().mono_font_family.clone())
                .child(text)
        };
        let mut facts = v_flex().py_1().child(fact(
            words::DAEMON_VERSION,
            SharedString::from(
                self.daemon
                    .clone()
                    .unwrap_or_else(|| words::UNKNOWN.to_string()),
            ),
            cx,
        ));
        if let Some(snapshot) = snapshot {
            facts = facts
                .child(fact(
                    words::CONFIG_FILE,
                    mono(snapshot.path.display().to_string()),
                    cx,
                ))
                .child(fact(
                    words::ROOT,
                    mono(snapshot.root.path.display().to_string()),
                    cx,
                ));
        }
        if developer {
            facts = facts.child(fact(
                words::PROTOCOL,
                SharedString::from(ensemblr_client::PROTOCOL_VERSION.to_string()),
                cx,
            ));
        }
        let bundle = Button::new("diagnostics-bundle")
            .outline()
            .dense()
            .label(words::COPY_BUNDLE)
            .on_click(|_, window, cx| {
                // Only the daemon builds the bundle: with none, say so.
                if window.is_action_available(&CopyDiagnosticsBundle, cx) {
                    window.dispatch_action(CopyDiagnosticsBundle.boxed_clone(), cx);
                } else {
                    let why =
                        crate::strings::failures::of(&ensemblr_client::ClientError::Disconnected);
                    crate::state::toast::error(window.window_handle(), why, cx);
                }
            });
        let compact = self.compact_button(cx);
        let actions = h_flex()
            .flex_wrap()
            .gap_2()
            .px_4()
            .py_2()
            .child(bundle)
            .child(compact)
            .children(self.compact_note(cx));
        section(
            words::DAEMON.get(),
            None,
            group(
                vec![facts.into_any_element(), actions.into_any_element()],
                cx,
            ),
            cx,
        )
        .into_any_element()
    }

    /// Compact store: Compact…, then Compact now, then what it reclaimed. It
    /// asks in the confirmation every destructive action uses. Takes the
    /// pane's `cx` and returns the button.
    fn compact_button(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let running = self.compact == Compact::Running;
        let label = if running {
            words::COMPACTING
        } else {
            words::COMPACT
        };
        let pane = cx.entity();
        Button::new("diagnostics-compact")
            .probe("diagnostics-compact")
            .dense()
            .outline()
            .label(label)
            .loading(running)
            .disabled(running)
            .on_click(move |_, window, cx| {
                let pane = pane.clone();
                ensemblr_ui::dialog::confirm(
                    ensemblr_ui::dialog::Question {
                        title: words::COMPACT_QUESTION.into(),
                        description: words::COMPACT_CONFIRM.into(),
                        ok: words::COMPACT_NOW.into(),
                        variant: gpui_component::button::ButtonVariant::Primary,
                    },
                    move |cx| pane.update(cx, DiagnosticsPane::compact),
                    window,
                    cx,
                );
            })
            .into_any_element()
    }

    /// What Compact store said, beside it.
    fn compact_note(&self, cx: &App) -> Option<AnyElement> {
        let text = match &self.compact {
            Compact::Done(bytes) => words::reclaimed(*bytes),
            Compact::Failed(why) => why.clone(),
            Compact::Idle | Compact::Running => return None,
        };
        Some(note(text, cx).into_any_element())
    }

    /// Compacts the store, once the user said yes.
    fn compact(&mut self, cx: &mut Context<'_, Self>) {
        if self.compact == Compact::Running {
            return;
        }
        self.compact = Compact::Running;
        cx.notify();
        let asked = self
            .form
            .config()
            .update(cx, |config, cx| config.compact_store(cx));
        cx.spawn(async move |this, cx| {
            let answer = asked.await;
            let _gone = this.update(cx, |pane: &mut Self, cx| {
                pane.compact = match answer {
                    Ok((before, after)) => Compact::Done(before.saturating_sub(after)),
                    Err(why) => Compact::Failed(why),
                };
                cx.notify();
            });
        })
        .detach();
    }

    /// The wizard: when it finished, and Re-run.
    fn wizard(&self, cx: &App) -> AnyElement {
        let finished = self
            .form
            .row(SettingId::OnboardingCompletedAt, cx)
            .and_then(|row| row.text().map(str::to_owned));
        let control = Button::new("diagnostics-rerun")
            .outline()
            .dense()
            .label(words::RERUN)
            .disabled(!self.form.config().read(cx).connected())
            .on_click(|_, window, cx| window.dispatch_action(RunSetupWizard.boxed_clone(), cx))
            .into_any_element();
        let line = finished.map_or_else(
            || words::NOT_FINISHED.to_string(),
            |at| words::finished(&at),
        );
        let row = setting_row(
            line,
            rows::description(SettingId::OnboardingCompletedAt).map(SharedString::from),
            control,
            &super::row::RowState::default(),
            cx,
        );
        section(
            rows::group(GroupId::SetupWizard),
            None,
            group(vec![row], cx),
            cx,
        )
        .into_any_element()
    }
}

impl Render for DiagnosticsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let own = !self.form.config().read(cx).is_elsewhere();
        let mut sections = Self::checks(own, cx);
        sections.push(self.daemon(cx));
        sections.push(self.wizard(cx));
        stack(sections)
    }
}
