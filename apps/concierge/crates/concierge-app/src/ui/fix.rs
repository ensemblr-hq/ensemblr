//! What a Harness offers to fix, drawn once for the Setup screen's cards and
//! for Settings' Diagnostics (ADR 0199): an Install, with a second way when
//! Homebrew is found; a Sign-in, with the code to type on its page when it has
//! one; the line under each button that names what runs and where it comes
//! from; "Show details" with what the program printed; and, when a run failed,
//! its last lines and the command to copy.

use concierge_client::claude::sign_in_command;
use concierge_client::{InstallWay, SignInCode, SignInMethod};
use concierge_core::Harness;
use ensemblr_ui::parts::{Dense as _, code_chip, command_chip, muted, output_box};
use ensemblr_ui::status_mark::spinner;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, Entity, IntoElement, ParentElement as _, Styled as _, div};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use crate::model::fix::{FAILURE_LINES, Failure, Fix, setup_guide};
use crate::state::app::AppState;
use crate::words::{tr, tr_with};

/// How many of a run's lines "Show details" shows.
const DETAIL_LINES: usize = 12;

/// How a fix's buttons look where it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Look {
    /// Whether the main action is the screen's primary button.
    pub(crate) primary: bool,
    /// Whether the buttons are the dense ones Settings uses.
    pub(crate) small: bool,
}

/// What a click on a fix does: the app asks the daemon.
struct Fixer {
    app: Entity<AppState>,
    harness: Harness,
    /// A request for this Harness is on its way.
    busy: bool,
    look: Look,
}

/// `fix` as the column a card or a Diagnostics section shows. `open` is
/// whether "Show details" is open for it; `busy` whether a request to run or
/// stop it is on its way.
pub(crate) fn fix_view(
    fix: &Fix,
    open: bool,
    busy: bool,
    look: Look,
    app: &Entity<AppState>,
    cx: &App,
) -> AnyElement {
    let fixer = Fixer {
        app: app.clone(),
        harness: fix.harness(),
        busy,
        look,
    };
    match fix {
        Fix::Install {
            ways,
            update,
            failure,
            ..
        } => fixer.install(ways, *update, failure.as_ref(), cx),
        Fix::Installing {
            way, update, lines, ..
        } => fixer.running(
            &installing(fixer.harness, *update),
            &install_runs(fixer.harness, *way),
            lines,
            open,
            Stop::Install,
            None,
            cx,
        ),
        Fix::SignIn {
            console, failure, ..
        } => fixer.sign_in(*console, failure.as_ref(), cx),
        Fix::SigningIn {
            method: SignInMethod::DeviceCode,
            code,
            ..
        } => fixer.with_code(code.as_ref(), cx),
        Fix::SigningIn { method, lines, .. } => fixer.running(
            tr("setup-fix-finish-signing-in"),
            "",
            lines,
            open,
            Stop::SignIn,
            Some(sign_in_command(*method)),
            cx,
        ),
    }
}

/// Which run Stop ends.
#[derive(Debug, Clone, Copy)]
enum Stop {
    Install,
    SignIn,
}

impl Fixer {
    fn id(&self, part: &str) -> String {
        format!("fix-{}-{part}", self.harness.program())
    }

    /// A button, outlined unless it is the primary one.
    fn button(&self, part: &str, label: &'static str, main: bool) -> Button {
        let button = Button::new(self.id(part)).label(label).disabled(self.busy);
        let button = if main && self.look.primary {
            button.primary()
        } else {
            button.outline()
        };
        if self.look.small {
            button.dense()
        } else {
            button
        }
    }

    /// A quiet button: "Show details", Stop.
    fn quiet(&self, part: &str, label: &'static str) -> Button {
        let button = Button::new(self.id(part)).ghost().label(label);
        if self.look.small {
            button.dense()
        } else {
            button
        }
    }

    /// Install, or Update for an `update`, by the first of `ways`, and the
    /// other as a second choice whose tooltip says what it runs, in one row
    /// with one line under it that says what the main way runs; the setup
    /// guide where nothing runs. `failure` is why the last run didn't work.
    /// The vendor's installer is second only for a Codex or a Muse Code from
    /// Homebrew.
    fn install(
        &self,
        ways: &[InstallWay],
        update: bool,
        failure: Option<&Failure>,
        cx: &App,
    ) -> AnyElement {
        let harness = self.harness;
        let app = self.app.clone();
        let mut column = v_flex().items_start().gap_3();
        if let Some(failure) = failure {
            column = column.child(failure_view(
                &self.id("failure"),
                tr("setup-fix-install-failed"),
                failure,
                cx,
            ));
        }
        if ways.is_empty() {
            return column.child(self.guide(update, cx)).into_any_element();
        }
        let mut buttons = h_flex().flex_wrap().gap_2();
        for (index, way) in ways.iter().copied().enumerate() {
            let app = app.clone();
            let button = self
                .button(
                    &format!("install-{index}"),
                    match (index, update, way) {
                        (0, false, _) => tr("setup-fix-install"),
                        (0, true, _) => tr("setup-fix-update"),
                        (_, _, InstallWay::Homebrew) => tr("setup-fix-use-homebrew"),
                        (_, _, InstallWay::Vendor) => use_vendor(harness),
                    },
                    index == 0,
                )
                .on_click(move |_, _, cx| {
                    app.update(cx, |app, cx| app.install_harness(harness, way, cx));
                });
            buttons = buttons.child(if index == 0 {
                button.into_any_element()
            } else {
                button.tip(install_runs(harness, way)).into_any_element()
            });
        }
        column
            .child(option(
                buttons,
                ways.first()
                    .map(|&way| install_runs(harness, way))
                    .unwrap_or_default(),
                cx,
            ))
            .into_any_element()
    }

    /// "Follow the guide", to install or, for an `update`, to update: Linux,
    /// and a Mac the daemon can't install on.
    fn guide(&self, update: bool, cx: &App) -> AnyElement {
        let guide = setup_guide(self.harness);
        let harness = &[("harness", self.harness.to_string().into())];
        v_flex()
            .items_start()
            .gap_2()
            .child(div().text_body().child(muted(
                if update {
                    tr_with("setup-fix-guide-update", harness)
                } else {
                    tr_with("setup-fix-guide", harness)
                },
                cx,
            )))
            .child(
                self.quiet("guide", tr("setup-fix-open-guide"))
                    .outline()
                    .icon(IconName::ExternalLink)
                    .tip(guide)
                    .on_click(|_, _, cx| cx.open_url(guide)),
            )
            .into_any_element()
    }

    /// Sign in, and for Claude Code the Anthropic Console as a second
    /// choice, under why the last sign-in failed.
    fn sign_in(&self, console: bool, failure: Option<&Failure>, cx: &App) -> AnyElement {
        let harness = self.harness;
        let method = match harness {
            Harness::ClaudeCode => SignInMethod::Subscription,
            Harness::Muse => SignInMethod::DeviceCode,
            Harness::Codex | Harness::Pi => SignInMethod::Browser,
        };
        let app = self.app.clone();
        let mut buttons = h_flex().flex_wrap().gap_2().child(
            self.button("sign-in", tr("setup-fix-sign-in"), true)
                .loading(self.busy)
                .on_click(move |_, _, cx| {
                    app.update(cx, |app, cx| app.sign_in_harness(harness, method, cx));
                }),
        );
        if console {
            let app = self.app.clone();
            buttons = buttons.child(
                self.button("sign-in-console", tr("setup-fix-use-console"), false)
                    .max_w_full()
                    .tip(tr("setup-fix-use-console-tip"))
                    .on_click(move |_, _, cx| {
                        app.update(cx, |app, cx| {
                            app.sign_in_harness(harness, SignInMethod::Console, cx);
                        });
                    }),
            );
        }
        v_flex()
            .items_start()
            .gap_3()
            .when_some(failure, |column, failure| {
                column.child(failure_view(
                    &self.id("failure"),
                    tr("setup-fix-sign-in-failed"),
                    failure,
                    cx,
                ))
            })
            .child(option(buttons, sign_in_runs(harness), cx))
            .into_any_element()
    }

    /// A run in progress: a spinner and what it waits for, the line that
    /// says what runs, Stop and "Show details", and the output when open.
    /// `command` is what to run in a terminal if the browser didn't open.
    #[expect(clippy::too_many_arguments, reason = "one run's whole description")]
    fn running(
        &self,
        waiting: &str,
        runs: &str,
        lines: &[String],
        open: bool,
        stop: Stop,
        command: Option<&'static str>,
        cx: &App,
    ) -> AnyElement {
        v_flex()
            .items_start()
            .gap_3()
            .child(waiting_line(waiting, cx))
            .when(!runs.is_empty(), |column| {
                column.child(div().text_small().child(muted(runs.to_owned(), cx)))
            })
            .child(
                h_flex()
                    .gap_2()
                    .child(self.stop(stop))
                    .child(self.details(open)),
            )
            .when(open, |column| {
                column.child(output(&self.id("output"), lines, DETAIL_LINES, cx))
            })
            .when_some(command, |column, command| {
                column
                    .child(
                        div()
                            .text_small()
                            .child(muted(tr("setup-fix-browser-didnt-open"), cx)),
                    )
                    .child(command_chip(self.id("command"), command, cx))
            })
            .into_any_element()
    }

    /// A sign-in whose code is typed on its page: a spinner over all of it,
    /// alone until `code` is there, then with the code to copy and Open page;
    /// Cancel under either. It prints nothing, so it has no "Show details".
    fn with_code(&self, code: Option<&SignInCode>, cx: &App) -> AnyElement {
        let column = v_flex().items_start().gap_3();
        let Some(SignInCode { code, url }) = code else {
            return column
                .child(waiting_line(tr("setup-fix-getting-code"), cx))
                .child(self.stop(Stop::SignIn))
                .into_any_element();
        };
        let page = url.clone();
        column
            .child(
                v_flex()
                    .w_full()
                    .items_start()
                    .gap_2()
                    .child(waiting_line(tr("setup-fix-enter-code"), cx))
                    .child(code_chip(self.id("code"), code.clone(), cx)),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        self.button("open-page", tr("setup-fix-open-page"), true)
                            .icon(IconName::ExternalLink)
                            .tip(Tip::code(url.clone()))
                            .on_click(move |_, _, cx| cx.open_url(&page)),
                    )
                    .child(self.stop(Stop::SignIn)),
            )
            .into_any_element()
    }

    /// The button that ends the run `stop` names.
    fn stop(&self, stop: Stop) -> Button {
        let harness = self.harness;
        let app = self.app.clone();
        let (label, stopping) = match stop {
            Stop::Install => (tr("setup-fix-stop"), "stop-install"),
            Stop::SignIn => (tr("setup-fix-cancel"), "stop-sign-in"),
        };
        self.button(stopping, label, false)
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| match stop {
                    Stop::Install => app.stop_install(harness, cx),
                    Stop::SignIn => app.stop_sign_in(harness, cx),
                });
            })
    }

    /// "Show details", or "Hide details" when they are `open`.
    fn details(&self, open: bool) -> Button {
        let harness = self.harness;
        let app = self.app.clone();
        self.quiet(
            "details",
            if open {
                tr("setup-fix-hide-details")
            } else {
                tr("setup-fix-show-details")
            },
        )
        .on_click(move |_, _, cx| {
            app.update(cx, |app, cx| app.toggle_details(harness, cx));
        })
    }
}

/// A spinner and `waiting`, what a run waits for, which wraps beside it.
fn waiting_line(waiting: &str, cx: &App) -> impl IntoElement + use<> {
    h_flex()
        .w_full()
        .gap_2()
        .child(spinner(16., cx.theme().muted_foreground))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_body()
                .child(waiting.to_owned()),
        )
}

/// The label of the vendor's installer as the second choice for `harness`:
/// Codex's or Muse Code's, the only ones it is second for.
fn use_vendor(harness: Harness) -> &'static str {
    if harness == Harness::Codex {
        tr("setup-fix-use-openai-installer")
    } else {
        tr("setup-fix-use-meta-installer")
    }
}

/// What the card says while an Install of `harness` runs: that it installs, or
/// that it updates for an `update`.
fn installing(harness: Harness, update: bool) -> String {
    let harness = [("harness", harness.to_string().into())];
    if update {
        tr_with("setup-fix-updating", &harness)
    } else {
        tr_with("setup-fix-installing", &harness)
    }
}

/// What an Install of `harness` by `way` runs and where it comes from, as the
/// line under its buttons or the second way's tooltip (ADR 0199). Prose only: no
/// command, flag or path. Pi has no Install, so it says nothing.
fn install_runs(harness: Harness, way: InstallWay) -> String {
    let cask = |cask: &str| tr_with("setup-fix-says-install-homebrew", &[("cask", cask.into())]);
    match (harness, way) {
        (Harness::ClaudeCode, InstallWay::Vendor) => {
            tr("setup-fix-says-install-claude-code").to_owned()
        }
        (Harness::Codex, InstallWay::Vendor) => tr("setup-fix-says-install-codex").to_owned(),
        (Harness::Muse, InstallWay::Vendor) => tr("setup-fix-says-install-muse").to_owned(),
        (Harness::ClaudeCode, InstallWay::Homebrew) => cask("claude-code"),
        (Harness::Codex, InstallWay::Homebrew) => cask("codex"),
        (Harness::Muse, InstallWay::Homebrew) => cask("muse-code"),
        (Harness::Pi, _) => String::new(),
    }
}

/// What a Sign-in to `harness` does, as the line under its buttons. The
/// command itself shows only where the user is to run it, in a command box.
/// Pi has no Sign-in, so it says nothing.
fn sign_in_runs(harness: Harness) -> String {
    match harness {
        Harness::ClaudeCode | Harness::Codex => tr_with(
            "setup-fix-says-sign-in-harness",
            &[("harness", harness.to_string().into())],
        ),
        Harness::Muse => tr("setup-fix-says-sign-in-muse").to_owned(),
        Harness::Pi => String::new(),
    }
}

/// A button and the line under it that names what runs.
fn option(button: impl IntoElement, runs: String, cx: &App) -> impl IntoElement {
    v_flex()
        .items_start()
        .gap_1()
        .child(button)
        .child(div().text_small().child(muted(runs, cx)))
}

/// Why a run failed: what to do first, what the program said, its last
/// lines, and the command to run in a terminal instead.
fn failure_view(id: &str, headline: &'static str, failure: &Failure, cx: &App) -> AnyElement {
    h_flex()
        .w_full()
        .min_w_0()
        .items_start()
        .gap_2()
        .text_body()
        .text_color(cx.theme().danger)
        .child(Icon::new(IconName::CircleAlert).small().mt_0p5())
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_2()
                .child(headline)
                .child(
                    div()
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(failure.message.clone()),
                )
                .when(!failure.lines.is_empty(), |column| {
                    column.child(output(
                        &format!("{id}-lines"),
                        &failure.lines,
                        FAILURE_LINES,
                        cx,
                    ))
                })
                .when(!failure.command.is_empty(), |column| {
                    column
                        .child(
                            div()
                                .text_small()
                                .text_color(cx.theme().muted_foreground)
                                .child(tr("setup-fix-or-run-in-terminal")),
                        )
                        .child(command_chip(
                            format!("{id}-command"),
                            failure.command.clone(),
                            cx,
                        ))
                }),
        )
        .into_any_element()
}

/// The last `most` of `lines`, in `ensemblr_ui`'s output box.
fn output(id: &str, lines: &[String], most: usize, cx: &App) -> AnyElement {
    output_box(
        gpui::SharedString::from(id.to_owned()),
        lines.iter().skip(lines.len().saturating_sub(most)).cloned(),
        tr("setup-fix-nothing-printed"),
        cx,
    )
}

#[cfg(test)]
mod tests {
    use ensemblr_ui::test_support::draw;
    use gpui::{
        AppContext as _, Context, FocusHandle, InteractiveElement as _, KeyUpEvent, Keystroke,
        Render, TestAppContext, Window,
    };
    use serde_json::json;

    use super::*;
    use crate::state::app::tests::connected;
    use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};
    use crate::ui::keyboard::{TabStops as _, bind_keys};

    /// A window with one fix in it, which takes Tab as the real ones do.
    struct Offered {
        app: Entity<AppState>,
        fix: Fix,
        focus: FocusHandle,
    }

    impl Render for Offered {
        /// Draws the fix as a card does, in `window` through `cx`.
        fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
            let look = Look {
                primary: true,
                small: false,
            };
            div()
                .track_focus(&self.focus)
                .tab_stops()
                .child(fix_view(&self.fix, false, false, look, &self.app, cx))
        }
    }

    #[gpui::test]
    fn the_keyboard_updates_a_codex_from_homebrew_by_the_cask_or_by_openais_installer(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_component::init);
        cx.update(bind_keys);
        for (tabs, way) in [(1, "homebrew"), (2, "vendor")] {
            let fake = FakeDaemon::start(|request| match request["type"].as_str() {
                Some("fix_harness") => done(),
                _ => refused("unsupported", "not in this test"),
            });
            let (app, _runtime) = connected(&fake, cx);
            let (_, cx) = cx.add_window_view(|window, cx| {
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                let view = cx.new(|_| Offered {
                    app: app.clone(),
                    focus,
                    fix: Fix::Install {
                        harness: Harness::Codex,
                        ways: vec![InstallWay::Homebrew, InstallWay::Vendor],
                        update: true,
                        failure: None,
                    },
                });
                gpui::base::Root::new(view, window, cx)
            });
            draw(cx);

            for _ in 0..tabs {
                cx.simulate_keystrokes("tab");
                draw(cx);
            }
            cx.simulate_keystrokes("enter");
            cx.simulate_event(KeyUpEvent {
                keystroke: Keystroke::parse("enter").unwrap(),
            });
            wait_until(cx, |_| !fake.requests("fix_harness").is_empty());

            assert_eq!(
                fake.requests("fix_harness"),
                [json!({
                    "type": "fix_harness",
                    "harness": "codex",
                    "action": {"action": "install", "way": way},
                })]
            );
        }
    }

    #[test]
    fn the_second_choice_names_the_vendor_whose_installer_it_runs() {
        assert_eq!(use_vendor(Harness::Codex), "Use OpenAI's installer");
        assert_eq!(use_vendor(Harness::Muse), "Use Meta's installer");
    }
}
