//! What a Harness offers to fix, drawn once for the Setup screen's cards and
//! for Settings' Diagnostics (ADR 0196): an Install, with Homebrew as a
//! second choice when it is found; a Sign-in; the line under each button
//! that names what runs and where it comes from; "Show details" with what
//! the program printed; and, when a run failed, its last lines and the
//! command to copy.

use concierge_client::claude::sign_in_command;
use concierge_client::harness::{install_runs, sign_in_runs};
use concierge_client::{InstallWay, SignInMethod};
use concierge_core::Harness;
use ensemblr_ui::parts::{Dense as _, SmallText as _, command_chip, muted, sunken};
use ensemblr_ui::status_mark::spinner;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use crate::model::fix::{FAILURE_LINES, Failure, Fix, setup_guide};
use crate::state::app::AppState;

/// How many of a run's lines "Show details" shows.
const DETAIL_LINES: usize = 12;

/// The tallest the output gets before it scrolls.
const OUTPUT_HEIGHT: f32 = 180.;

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
        Fix::Install { ways, failure, .. } => fixer.install(ways, failure.as_ref(), cx),
        Fix::Installing { way, lines, .. } => fixer.running(
            &format!("Installing {}…", fixer.harness),
            install_runs(fixer.harness, *way),
            lines,
            open,
            Stop::Install,
            None,
            cx,
        ),
        Fix::SignIn {
            console, failure, ..
        } => fixer.sign_in(*console, failure.as_ref(), cx),
        Fix::SigningIn { method, lines, .. } => fixer.running(
            "Finish signing in in your browser.",
            sign_in_runs(fixer.harness),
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

    /// Install, then Homebrew's cask as a second choice, each with the line
    /// that says what it runs; the setup guide where nothing runs.
    fn install(&self, ways: &[InstallWay], failure: Option<&Failure>, cx: &App) -> AnyElement {
        let harness = self.harness;
        let app = self.app.clone();
        let mut column = v_flex().items_start().gap_3();
        if let Some(failure) = failure {
            column = column.child(failure_view(
                &self.id("failure"),
                "The install didn't finish.",
                failure,
                cx,
            ));
        }
        if ways.is_empty() {
            return column.child(self.guide(cx)).into_any_element();
        }
        for (index, way) in ways.iter().copied().enumerate() {
            let app = app.clone();
            let label = match way {
                InstallWay::Vendor => "Install",
                InstallWay::Homebrew => "Install with Homebrew",
            };
            let button = self
                .button(&format!("install-{index}"), label, index == 0)
                .on_click(move |_, _, cx| {
                    app.update(cx, |app, cx| app.install_harness(harness, way, cx));
                });
            column = column.child(option(button, install_runs(harness, way), cx));
        }
        column.into_any_element()
    }

    /// "Follow the guide": Linux, and a Mac the daemon can't install on.
    fn guide(&self, cx: &App) -> AnyElement {
        let guide = setup_guide(self.harness);
        v_flex()
            .items_start()
            .gap_2()
            .child(div().text_body().child(muted(
                format!(
                    "There are several ways to install {}. Follow the guide, and Concierge \
                     carries on once it's installed.",
                    self.harness
                ),
                cx,
            )))
            .child(
                self.quiet("guide", "Open the setup guide")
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
        let method = if harness == Harness::ClaudeCode {
            SignInMethod::Subscription
        } else {
            SignInMethod::Browser
        };
        let app = self.app.clone();
        let mut buttons = h_flex().flex_wrap().gap_2().child(
            self.button("sign-in", "Sign in", true)
                .loading(self.busy)
                .on_click(move |_, _, cx| {
                    app.update(cx, |app, cx| app.sign_in_harness(harness, method, cx));
                }),
        );
        if console {
            let app = self.app.clone();
            buttons = buttons.child(
                self.button(
                    "sign-in-console",
                    "Sign in with the Anthropic Console",
                    false,
                )
                .max_w_full()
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
                    "Sign-in didn't finish. Try again.",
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
        runs: &'static str,
        lines: &[String],
        open: bool,
        stop: Stop,
        command: Option<&'static str>,
        cx: &App,
    ) -> AnyElement {
        let harness = self.harness;
        let app = self.app.clone();
        let toggle = self.app.clone();
        let (label, stopping) = match stop {
            Stop::Install => ("Stop", "stop-install"),
            Stop::SignIn => ("Cancel", "stop-sign-in"),
        };
        let stop_button = self
            .button(stopping, label, false)
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| match stop {
                    Stop::Install => app.stop_install(harness, cx),
                    Stop::SignIn => app.stop_sign_in(harness, cx),
                });
            });
        let details = self
            .quiet(
                "details",
                if open { "Hide details" } else { "Show details" },
            )
            .on_click(move |_, _, cx| {
                toggle.update(cx, |app, cx| app.toggle_details(harness, cx));
            });
        v_flex()
            .items_start()
            .gap_3()
            .child(
                h_flex()
                    .gap_2()
                    .child(spinner(16., cx.theme().muted_foreground))
                    .child(div().text_body().child(waiting.to_owned())),
            )
            .child(div().text_small().child(muted(runs, cx)))
            .child(h_flex().gap_2().child(stop_button).child(details))
            .when(open, |column| {
                column.child(output(&self.id("output"), lines, DETAIL_LINES, cx))
            })
            .when_some(command, |column, command| {
                column
                    .child(div().text_small().child(muted(
                        "Browser didn't open? Run this in a terminal instead:",
                        cx,
                    )))
                    .child(command_chip(self.id("command"), command, cx))
            })
            .into_any_element()
    }
}

/// A button and the line under it that names what runs.
fn option(button: impl IntoElement, runs: &'static str, cx: &App) -> impl IntoElement {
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
                                .child("Or run this in a terminal:"),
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

/// The last `most` of `lines`, in the code font on the sunken fill, which
/// scrolls when it is taller than it should be.
fn output(id: &str, lines: &[String], most: usize, cx: &App) -> AnyElement {
    let shown: Vec<&String> = lines
        .iter()
        .skip(lines.len().saturating_sub(most))
        .collect();
    v_flex()
        .id(gpui::SharedString::from(id.to_owned()))
        .w_full()
        .max_h(px(OUTPUT_HEIGHT))
        .overflow_y_scroll()
        .gap_1()
        .p_2()
        .rounded_md()
        .bg(sunken(cx))
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .when(shown.is_empty(), |column| {
            column.child("Nothing printed yet.")
        })
        .children(shown.into_iter().map(|line| div().child(line.clone())))
        .into_any_element()
}
