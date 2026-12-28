//! The windows Computer use needs (ADR 0008): the consent prompt, asked
//! each time a Task starts using it, and the overlay that stays on screen
//! the whole time it runs, with Stop. Both float over the desktop like the
//! Quick panel, so they show whether or not the Main window is open, and
//! neither takes the keyboard from the app Claude is driving.
//!
//! [`start`] registers the app as Computer use's host for as long as it
//! runs, then opens and closes the windows to match what the daemon says.

use concierge_core::TaskId;
use ensemblr_ui::icon_size::Row as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, FontWeight, Global,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Pixels, Render,
    ScrollHandle, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    WindowBackgroundAppearance, div, px, size,
};
use gpui_component::Sizable as _;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex, v_flex};

use crate::model::computer_use::{consent_body, consent_question, overlay_line};
use crate::state::app::AppState;
use crate::state::computer_use::ComputerUseHost;
use crate::ui::overlay::{self, Fallback, Keyboard, Overlay};
use crate::ui::parts::{brand, muted};
use crate::words::{tr, tr_with};

/// The consent prompt's width, and the height it opens with before it has
/// measured its text.
pub(crate) const PROMPT_WIDTH: f32 = 500.;
pub(crate) const PROMPT_HEIGHT: f32 = 232.;

/// The room a tall consent prompt leaves under it on the display.
const PROMPT_BOTTOM_MARGIN: f32 = 24.;

/// The most the consent prompt grows, whatever the display says. On X11 GPUI
/// reports one screen for every monitor, so a height capped by it alone can
/// put the buttons below a shorter monitor.
const PROMPT_MAX_HEIGHT: f32 = 640.;

/// The overlay's size: a bar across the top of the screen.
pub(crate) const OVERLAY_WIDTH: f32 = 640.;
pub(crate) const OVERLAY_HEIGHT: f32 = 56.;

/// How far below the top of the screen the overlay sits.
const OVERLAY_TOP: f32 = 12.;

/// Where the consent prompt sits, as a share of the display's height, and
/// where when the display isn't known.
const PROMPT_TOP_FRACTION: f32 = 0.18;
const PROMPT_TOP_FALLBACK: f32 = 160.;

/// The layer-shell namespaces, for compositor rules.
const PROMPT_NAMESPACE: &str = "concierge-computer-use-consent";
const OVERLAY_NAMESPACE: &str = "concierge-computer-use-overlay";

/// The host and the windows open for it.
struct Windows {
    host: Entity<ComputerUseHost>,
    /// One consent prompt per question, by its request id.
    prompts: Vec<(String, AnyWindowHandle)>,
    /// The overlay for the Task using the computer. The daemon runs one
    /// session at a time.
    overlay: Option<(TaskId, AnyWindowHandle)>,
}

impl Global for Windows {}

/// Registers as Computer use's host for the app's lifetime and keeps its
/// windows in step with what the daemon asks for.
pub(crate) fn start(app: &Entity<AppState>, cx: &mut App) {
    let host = cx.new(|cx| ComputerUseHost::new(app.clone(), cx));
    cx.set_global(Windows {
        host: host.clone(),
        prompts: Vec::new(),
        overlay: None,
    });
    cx.observe(&host, |_, cx| show(cx)).detach();
}

/// Opens a window for every question and for the session the host holds,
/// and closes the ones it no longer does.
fn show(cx: &mut App) {
    let host = cx.global::<Windows>().host.clone();
    let model = host.read(cx).model();
    let consents = model.consents().to_vec();
    let session = model.session();
    let windows = cx.global_mut::<Windows>();
    let (prompts, closed): (Vec<_>, Vec<_>) = windows
        .prompts
        .drain(..)
        .partition(|(request, _)| consents.iter().any(|asked| &asked.request == request));
    windows.prompts = prompts;
    let mut closed: Vec<AnyWindowHandle> = closed.into_iter().map(|(_, window)| window).collect();
    if let Some((task, window)) = windows.overlay.take() {
        if session == Some(task) {
            windows.overlay = Some((task, window));
        } else {
            closed.push(window);
        }
    }
    for window in closed {
        // A window already gone needs no closing.
        let _gone = window.update(cx, |_, window, _| window.remove_window());
    }
    for asked in consents {
        let open = cx
            .global::<Windows>()
            .prompts
            .iter()
            .any(|(request, _)| *request == asked.request);
        if !open && let Some(window) = open_prompt(&host, asked.task, &asked.request, cx) {
            cx.global_mut::<Windows>()
                .prompts
                .push((asked.request, window));
        }
    }
    if let Some(task) = session
        && cx.global::<Windows>().overlay.is_none()
        && let Some(window) = open_overlay(&host, task, cx)
    {
        cx.global_mut::<Windows>().overlay = Some((task, window));
    }
}

/// Opens the consent prompt for `task`'s question `request`, answered
/// through `host`, on the display `cx` picks. Closing the prompt, where the
/// desktop gives it a close button, is a no. Returns its window, or `None`,
/// logged, when the platform can't open one.
fn open_prompt(
    host: &Entity<ComputerUseHost>,
    task: TaskId,
    request: &str,
    cx: &mut App,
) -> Option<AnyWindowHandle> {
    let options = Overlay {
        namespace: PROMPT_NAMESPACE,
        top: prompt_top(cx),
        size: size(px(PROMPT_WIDTH), px(PROMPT_HEIGHT)),
        keyboard: Keyboard::OnDemand,
        background: WindowBackgroundAppearance::Transparent,
        fallback: Fallback::AboveUnfocused,
    };
    let opened = overlay::open(&options, cx, |window, cx| {
        let (closing, refused) = (host.clone(), request.to_owned());
        window.on_window_should_close(cx, move |_, cx| {
            closing.update(cx, |host, cx| host.answer(task, &refused, false, cx));
            false
        });
        cx.new(|cx| ConsentPrompt::new(host.clone(), task, request.to_owned(), cx))
    });
    opened
        .inspect_err(
            |error| tracing::error!(%error, "couldn't open the Computer use consent prompt"),
        )
        .ok()
        .map(|(window, _, _)| window)
}

/// How far below the top of the screen the consent prompt opens, on `cx`'s
/// display.
fn prompt_top(cx: &App) -> Pixels {
    overlay::below_top(cx, PROMPT_TOP_FRACTION, px(PROMPT_TOP_FALLBACK))
}

/// The consent prompt's height: its `window`'s, with the part of it `shown`
/// for the text made as tall as the whole `text`, and `most` at the most.
fn prompt_height(window: Pixels, shown: Pixels, text: Pixels, most: Pixels) -> Pixels {
    (window - shown + text).ceil().min(most.floor())
}

fn open_overlay(
    host: &Entity<ComputerUseHost>,
    task: TaskId,
    cx: &mut App,
) -> Option<AnyWindowHandle> {
    let options = Overlay {
        namespace: OVERLAY_NAMESPACE,
        top: px(OVERLAY_TOP),
        size: size(px(OVERLAY_WIDTH), px(OVERLAY_HEIGHT)),
        keyboard: Keyboard::None,
        background: WindowBackgroundAppearance::Transparent,
        fallback: Fallback::AboveUnfocused,
    };
    let opened = overlay::open(&options, cx, |window, cx| {
        // The daemon starts the session only once it hears the overlay is
        // drawn, and fails closed when it doesn't hear in time.
        let drawn = host.clone();
        window.on_next_frame(move |_, cx| drawn.update(cx, |host, cx| host.shown(task, cx)));
        // The overlay can't be dismissed while Claude uses the computer:
        // closing it, where the desktop allows that, is Stop.
        let closing = host.clone();
        window.on_window_should_close(cx, move |_, cx| {
            closing.update(cx, |host, cx| host.stop(task, cx));
            false
        });
        cx.new(|cx| ComputerUseOverlay::new(host.clone(), task, cx))
    });
    opened
        .inspect_err(|error| tracing::error!(%error, "couldn't open the Computer use overlay"))
        .ok()
        .map(|(window, _, _)| window)
}

/// Asks whether a Task may use the computer for the rest of its turn.
pub(crate) struct ConsentPrompt {
    host: Entity<ComputerUseHost>,
    task: TaskId,
    request: String,
    /// How far below the top of the screen the window opened.
    top: Pixels,
    /// The height the window was last given.
    height: Pixels,
    /// The text above the buttons, which scrolls when the display is too
    /// short for it.
    scroll: ScrollHandle,
    _watching: Subscription,
}

impl ConsentPrompt {
    /// The prompt for `task`'s question `request`, answered through `host`,
    /// redrawn through `cx` whenever `host` changes.
    pub(crate) fn new(
        host: Entity<ComputerUseHost>,
        task: TaskId,
        request: String,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let watching = cx.observe(&host, |_, _, cx| cx.notify());
        Self {
            host,
            task,
            request,
            top: prompt_top(cx),
            height: px(PROMPT_HEIGHT),
            scroll: ScrollHandle::new(),
            _watching: watching,
        }
    }

    /// The height the window was last given.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn fitted_height(&self) -> Pixels {
        self.height
    }

    /// Makes `window` as tall as the question, once the text has been laid
    /// out: up to what the display holds below its top edge, and never more
    /// than [`PROMPT_MAX_HEIGHT`]. `cx` asks for it.
    ///
    /// The window is resized on its next frame, not in this one: the first
    /// draw comes before a Wayland compositor's first configure, which would
    /// overwrite a size asked for that early. A change of a pixel or less is
    /// left alone, so that rounding on a scaled display can't resize the
    /// window back and forth.
    fn fit(&mut self, window: &mut Window, cx: &Context<'_, Self>) {
        let Some(text) = self.scroll.bounds_for_item(0) else {
            return;
        };
        let most = (overlay::display_height(window, cx) - self.top - px(PROMPT_BOTTOM_MARGIN))
            .min(px(PROMPT_MAX_HEIGHT));
        let height = prompt_height(
            window.viewport_size().height,
            self.scroll.bounds().size.height,
            text.size.height,
            most,
        );
        if (height - self.height).abs() > px(1.) {
            self.height = height;
            window.on_next_frame(move |window, cx| {
                overlay::resize(window, size(px(PROMPT_WIDTH), height), cx);
            });
        }
    }

    fn answer(&self, allow: bool, cx: &mut Context<'_, Self>) {
        let (task, request) = (self.task, self.request.clone());
        self.host
            .update(cx, |host, cx| host.answer(task, &request, allow, cx));
    }
}

impl Render for ConsentPrompt {
    /// Draws the question in `window` through `cx`. Its text is as tall as
    /// it is, and scrolls where the window can't be, so that the buttons under
    /// it always show. The window is fitted after each layout; a prompt just
    /// answered is gone with its window, so there is nothing left to fit.
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let host = self.host.read(cx);
        let answering = host.model().is_answering(&self.request);
        let text = div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("computer-use-text")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(self.text(cx)),
            )
            .vertical_scrollbar(&self.scroll);
        let view = cx.entity().downgrade();
        v_flex()
            .on_children_prepainted(move |_, window, cx| {
                let _gone = view.update(cx, |this, cx| this.fit(window, cx));
            })
            .id("computer-use-consent")
            .size_full()
            .p_6()
            .gap_3()
            .rounded_xl()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    this.answer(false, cx);
                }
            }))
            .child(text)
            .child(Self::buttons(answering, cx))
    }
}

impl ConsentPrompt {
    /// What the question says, through `cx`: the question, what allowing it
    /// means, how to stop it, and why it couldn't start, when it couldn't.
    fn text(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let host = self.host.read(cx);
        let title = host.task_title(self.task, cx);
        let harness = host.task_harness(self.task, cx);
        let kill_switch = host.model().kill_switch().to_owned();
        let error = host.model().error(self.task).map(str::to_owned);
        v_flex()
            .flex_none()
            .gap_3()
            .child(
                h_flex()
                    .gap_2()
                    .child(Icon::new(IconName::Eye).medium().text_color(brand(cx)))
                    .child(
                        div()
                            .debug_selector(|| "computer-use-title".to_owned())
                            .flex_1()
                            .min_w_0()
                            .text_heading()
                            .child(consent_question(harness)),
                    ),
            )
            .child(div().text_body().child(consent_body(&title, harness)))
            .child(muted(
                tr_with(
                    "setup-computer-use-bar-note",
                    &[("kill_switch", kill_switch.as_str().into())],
                ),
                cx,
            ))
            .children(error.map(|error| {
                h_flex()
                    .items_start()
                    .gap_2()
                    .text_body()
                    .text_color(cx.theme().danger)
                    .child(
                        Icon::new(IconName::CircleAlert)
                            .small()
                            .flex_none()
                            .mt(px(3.)),
                    )
                    .child(div().flex_1().min_w_0().child(error))
            }))
    }

    /// Deny and Allow, through `cx`. While an answer is on its way,
    /// `answering`, neither can be pressed again.
    fn buttons(answering: bool, cx: &Context<'_, Self>) -> impl IntoElement {
        h_flex()
            .flex_none()
            .justify_end()
            .gap_2()
            .debug_selector(|| "computer-use-buttons".to_owned())
            .child(
                Button::new("computer-use-deny")
                    .dense()
                    .outline()
                    .label(tr("setup-computer-use-deny"))
                    .disabled(answering)
                    .on_click(cx.listener(|this, _, _, cx| this.answer(false, cx))),
            )
            .child(
                Button::new("computer-use-allow")
                    .dense()
                    .primary()
                    .label(tr("setup-computer-use-allow"))
                    .loading(answering)
                    .on_click(cx.listener(|this, _, _, cx| this.answer(true, cx))),
            )
    }
}

/// The bar that stays on screen while a Task uses the computer.
pub(crate) struct ComputerUseOverlay {
    host: Entity<ComputerUseHost>,
    task: TaskId,
    _watching: Subscription,
}

impl ComputerUseOverlay {
    pub(crate) fn new(
        host: Entity<ComputerUseHost>,
        task: TaskId,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let watching = cx.observe(&host, |_, _, cx| cx.notify());
        Self {
            host,
            task,
            _watching: watching,
        }
    }
}

impl Render for ComputerUseOverlay {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let host = self.host.read(cx);
        let title = host.task_title(self.task, cx);
        let harness = host.task_harness(self.task, cx);
        let stopping = host.model().is_stopping(self.task);
        let kill_switch = host.model().kill_switch().to_owned();
        let error = host.model().error(self.task).map(str::to_owned);
        let hint = match &error {
            Some(error) => div().text_color(cx.theme().danger).child(error.clone()),
            None => div().text_color(cx.theme().muted_foreground).child(tr_with(
                "setup-computer-use-overlay-hint",
                &[("kill_switch", kill_switch.as_str().into())],
            )),
        };
        h_flex()
            .id("computer-use-overlay")
            .size_full()
            .pl_4()
            .pr_2()
            .gap_3()
            .items_center()
            .rounded_xl()
            .border_2()
            .border_color(brand(cx))
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(div().size(px(10.)).flex_none().rounded_full().bg(brand(cx)))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_body()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(overlay_line(&title, harness)),
                    )
                    .child(hint.truncate().text_small()),
            )
            .child(
                Button::new("stop-computer-use")
                    .dense()
                    .danger()
                    .icon(IconName::Square)
                    .label(tr("setup-computer-use-stop"))
                    .loading(stopping)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let task = this.task;
                        this.host.update(cx, |host, cx| host.stop(task, cx));
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    use concierge_client::{ComputerUseState, ConsentRequest};
    use gpui::{AppContext as _, Entity, Pixels, TestAppContext, VisualTestContext, px, size};
    use serde_json::json;
    use tokio::runtime::Runtime;

    use super::{
        ConsentPrompt, PROMPT_HEIGHT, PROMPT_MAX_HEIGHT, PROMPT_WIDTH, Windows, prompt_height,
        start,
    };
    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, ListFeed};
    use crate::state::computer_use::{ComputerUseHost, HostFeed};
    use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};

    const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

    /// The app hosting Computer use for a daemon with one consent question
    /// waiting.
    fn hosting(fake: &FakeDaemon, cx: &mut TestAppContext) -> (Entity<ComputerUseHost>, Runtime) {
        cx.update(gpui_component::init);
        let runtime = runtime::start().unwrap();
        let client = fake.client(&runtime, cx);
        let io = Io::new(runtime.handle().clone());
        let app = cx.new(|_| AppState::new(io));
        cx.update(|cx| start(&app, cx));
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Connected {
                    client,
                    tasks: Vec::new(),
                },
                cx,
            );
        });
        let host = cx.update(|cx| cx.global::<Windows>().host.clone());
        (host, runtime)
    }

    fn daemon() -> FakeDaemon {
        FakeDaemon::start(|request| match request["type"].as_str() {
            Some("subscribe_computer_use") => json!({"ok": {
                "type": "computer_use_subscribed",
                "state": {"consents": [{"task": TASK, "request": "c1"}], "overlays": []},
            }}),
            Some("answer_computer_use_consent" | "overlay_shown" | "stop_computer_use") => done(),
            _ => refused("unsupported", "not in this test"),
        })
    }

    fn windows(cx: &mut TestAppContext) -> usize {
        cx.update(|cx| cx.windows().len())
    }

    #[gpui::test]
    fn the_consent_prompt_opens_without_the_main_window_and_closes_once_answered(
        cx: &mut TestAppContext,
    ) {
        let fake = daemon();
        let (host, _runtime) = hosting(&fake, cx);
        wait_until(cx, |cx| windows(cx) == 1);

        host.update(cx, |host, cx| {
            host.answer(TASK.parse().unwrap(), "c1", false, cx);
        });

        wait_until(cx, |cx| windows(cx) == 0);
        assert_eq!(
            fake.requests("answer_computer_use_consent")[0]["allow"],
            json!(false)
        );
    }

    /// GPUI's test windows draw no frames, so the acknowledgement sent from
    /// the overlay's first frame is covered by the host's tests; this covers
    /// the window itself.
    #[gpui::test]
    fn the_overlay_opens_beside_the_prompt_and_closes_when_the_session_ends(
        cx: &mut TestAppContext,
    ) {
        let fake = daemon();
        let (_host, _runtime) = hosting(&fake, cx);
        wait_until(cx, |cx| windows(cx) == 1);
        let subscription = fake.id_of("subscribe_computer_use").unwrap();

        fake.push(
            subscription,
            &json!({"type": "computer_use_overlay", "task": TASK, "visible": true}),
        );
        wait_until(cx, |cx| windows(cx) == 2);

        fake.push(
            subscription,
            &json!({"type": "computer_use_overlay", "task": TASK, "visible": false}),
        );
        wait_until(cx, |cx| windows(cx) == 1);
    }

    /// A consent question for [`TASK`] as a freshly registered host has it,
    /// with no error.
    fn registered() -> HostFeed {
        HostFeed::Registered(ComputerUseState {
            consents: vec![ConsentRequest {
                task: TASK.parse().unwrap(),
                request: "c1".to_owned(),
            }],
            overlays: Vec::new(),
        })
    }

    /// The consent prompt of [`registered`]'s question, in a window of the
    /// size the app opens it with: the test context, the host and the prompt.
    fn prompt(
        cx: &mut TestAppContext,
    ) -> (
        &mut VisualTestContext,
        Entity<ComputerUseHost>,
        Entity<ConsentPrompt>,
    ) {
        cx.update(gpui_component::init);
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        let app = cx.new(|_| AppState::new(io));
        let host = cx.new(|cx| ComputerUseHost::new(app, cx));
        host.update(cx, |host, cx| host.receive(registered(), cx));
        let asked = host.clone();
        let window = cx.open_window(size(px(PROMPT_WIDTH), px(PROMPT_HEIGHT)), |_, cx| {
            ConsentPrompt::new(asked, TASK.parse().unwrap(), "c1".to_owned(), cx)
        });
        let prompt = window.root(cx).unwrap();
        let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
        (cx, host, prompt)
    }

    /// Draws until the prompt has settled, and returns how tall its window
    /// is. Each pass runs what the prompt asked of the next frame and then
    /// reports the window's new size, as the platform would, so only the
    /// prompt's own resize changes the height.
    fn settle(cx: &mut VisualTestContext) -> Pixels {
        for _ in 0..3 {
            cx.run_until_parked();
            let asked = cx.update(|window, cx| {
                let _drawn = window.draw(cx);
                window.simulate_next_frame(cx);
                window.bounds().size
            });
            cx.simulate_resize(asked);
        }
        cx.update(|window, _| window.viewport_size().height)
    }

    /// How tall the prompt's text is, and how much of it shows.
    fn text_and_shown(cx: &mut VisualTestContext, prompt: &Entity<ConsentPrompt>) -> (f32, f32) {
        prompt.read_with(cx, |prompt, _| {
            let text = prompt.scroll.bounds_for_item(0).unwrap().size.height;
            (
                f32::from(text),
                f32::from(prompt.scroll.bounds().size.height),
            )
        })
    }

    /// Fails unless both buttons are inside a window `height` tall.
    fn assert_buttons_show(cx: &mut VisualTestContext, height: Pixels) {
        let buttons = cx.debug_bounds("computer-use-buttons").unwrap();
        assert!(buttons.size.height > px(20.), "{buttons:?}");
        assert!(buttons.bottom() <= height, "{buttons:?} in {height:?}");
    }

    #[test]
    fn the_prompt_asks_for_what_its_text_needs_and_no_more_than_fits() {
        let height = |window, shown, text| prompt_height(px(window), px(shown), px(text), px(800.));

        assert_eq!(height(232., 130., 180.5), px(283.));
        assert_eq!(height(400., 300., 130.), px(230.));
        assert_eq!(height(232., 130., 5000.), px(800.));
    }

    #[gpui::test]
    fn the_prompt_grows_for_an_error_and_shrinks_when_it_goes(cx: &mut TestAppContext) {
        let (cx, host, prompt) = prompt(cx);
        let asking = settle(cx);
        assert_buttons_show(cx, asking);

        host.update(cx, |host, cx| {
            host.show_failure(TASK.parse().unwrap(), "the daemon went away", cx);
        });
        let failed = settle(cx);

        assert!(failed > asking + px(10.), "{asking:?}, then {failed:?}");
        let (text, shown) = text_and_shown(cx, &prompt);
        assert!(
            text <= shown + 1.,
            "all of the text shows: {text} in {shown}"
        );
        assert_buttons_show(cx, failed);

        host.update(cx, |host, cx| host.receive(registered(), cx));
        let cleared = settle(cx);

        assert_eq!(cleared, asking);
    }

    #[gpui::test]
    fn both_buttons_show_under_an_error_in_every_language(cx: &mut TestAppContext) {
        let _language = ensemblr_lang::serial();
        let (cx, host, prompt) = prompt(cx);

        for language in ensemblr_lang::Language::ALL {
            ensemblr_lang::set(language);
            host.update(cx, |host, cx| {
                host.show_failure(TASK.parse().unwrap(), "the daemon went away", cx);
            });

            let height = settle(cx);

            let (text, shown) = text_and_shown(cx, &prompt);
            assert!(text <= shown + 1., "{language:?}: {text} in {shown}");
            assert_buttons_show(cx, height);
            let title = cx.debug_bounds("computer-use-title").unwrap();
            assert!(
                title.right() <= px(PROMPT_WIDTH - 24.),
                "{language:?}: the title fits its row, {title:?}"
            );
        }
    }

    #[gpui::test]
    fn a_very_long_error_scrolls_above_the_buttons_on_the_display(cx: &mut TestAppContext) {
        let (cx, host, prompt) = prompt(cx);
        host.update(cx, |host, cx| {
            let reason = "the compositor said no. ".repeat(600);
            host.show_failure(TASK.parse().unwrap(), &reason, cx);
        });

        let height = settle(cx);

        let display = cx.update(|window, cx| window.display(cx).unwrap().bounds().size.height);
        assert!(display * 0.82 > px(PROMPT_MAX_HEIGHT), "{display:?}");
        assert_eq!(height, px(PROMPT_MAX_HEIGHT));
        let (text, shown) = text_and_shown(cx, &prompt);
        assert!(text > shown + 100., "the text scrolls: {text} in {shown}");
        assert_buttons_show(cx, height);
    }
}
