//! The windows Computer use needs (ADR 0008): the consent prompt, asked
//! each time a Task starts using it, and the overlay that stays on screen
//! the whole time it runs, with Stop. Both float over the desktop like the
//! Quick panel, so they show whether or not the Main window is open, and
//! neither takes the keyboard from the app Claude is driving.
//!
//! [`start`] registers the app as Computer use's host for as long as it
//! runs, then opens and closes the windows to match what the daemon says.

use concierge_core::TaskId;
use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer};
use gpui::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, FontWeight, Global,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, Styled as _,
    Subscription, Window, WindowBackgroundAppearance, div, px, size,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use crate::model::computer_use::KILL_SWITCH;
use crate::state::app::AppState;
use crate::state::computer_use::ComputerUseHost;
use crate::ui::overlay::{self, Overlay};
use crate::ui::parts::{brand, muted};

/// The consent prompt's size.
pub(crate) const PROMPT_WIDTH: f32 = 500.;
pub(crate) const PROMPT_HEIGHT: f32 = 232.;

/// The overlay's size: a bar across the top of the screen.
pub(crate) const OVERLAY_WIDTH: f32 = 640.;
pub(crate) const OVERLAY_HEIGHT: f32 = 56.;

/// How far below the top of the screen the first overlay sits, and the gap
/// between two when two Tasks use the computer at once.
const OVERLAY_TOP: f32 = 12.;
const OVERLAY_GAP: f32 = 8.;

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
    /// One overlay per Task using the computer.
    overlays: Vec<(TaskId, AnyWindowHandle)>,
}

impl Global for Windows {}

/// Registers as Computer use's host for the app's lifetime and keeps its
/// windows in step with what the daemon asks for.
pub(crate) fn start(app: &Entity<AppState>, cx: &mut App) {
    let host = cx.new(|cx| ComputerUseHost::new(app.clone(), cx));
    cx.set_global(Windows {
        host: host.clone(),
        prompts: Vec::new(),
        overlays: Vec::new(),
    });
    cx.observe(&host, |_, cx| show(cx)).detach();
}

/// Opens a window for every question and overlay the host holds, and closes
/// the ones it no longer does.
fn show(cx: &mut App) {
    let host = cx.global::<Windows>().host.clone();
    let model = host.read(cx).model();
    let consents = model.consents().to_vec();
    let overlays = model.overlays().to_vec();
    let windows = cx.global_mut::<Windows>();
    let (prompts, closed_prompts): (Vec<_>, Vec<_>) = windows
        .prompts
        .drain(..)
        .partition(|(request, _)| consents.iter().any(|asked| &asked.request == request));
    let (shown, closed_overlays): (Vec<_>, Vec<_>) = windows
        .overlays
        .drain(..)
        .partition(|(task, _)| overlays.contains(task));
    windows.prompts = prompts;
    windows.overlays = shown;
    let closed = closed_prompts
        .into_iter()
        .map(|(_, window)| window)
        .chain(closed_overlays.into_iter().map(|(_, window)| window));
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
    for (index, task) in overlays.into_iter().enumerate() {
        let open = cx
            .global::<Windows>()
            .overlays
            .iter()
            .any(|(shown, _)| *shown == task);
        if !open && let Some(window) = open_overlay(&host, task, index, cx) {
            cx.global_mut::<Windows>().overlays.push((task, window));
        }
    }
}

fn open_prompt(
    host: &Entity<ComputerUseHost>,
    task: TaskId,
    request: &str,
    cx: &mut App,
) -> Option<AnyWindowHandle> {
    let options = Overlay {
        namespace: PROMPT_NAMESPACE,
        layer: Layer::Overlay,
        anchor: Anchor::TOP,
        top: overlay::below_top(cx, PROMPT_TOP_FRACTION, px(PROMPT_TOP_FALLBACK)),
        size: size(px(PROMPT_WIDTH), px(PROMPT_HEIGHT)),
        keyboard: KeyboardInteractivity::OnDemand,
        background: WindowBackgroundAppearance::Transparent,
    };
    let opened = overlay::open(&options, cx, |window, cx| {
        // Closing the prompt, where the desktop gives it a close button,
        // is a no.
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

fn open_overlay(
    host: &Entity<ComputerUseHost>,
    task: TaskId,
    index: usize,
    cx: &mut App,
) -> Option<AnyWindowHandle> {
    let below = f32::from(u16::try_from(index).unwrap_or(u16::MAX));
    let options = Overlay {
        namespace: OVERLAY_NAMESPACE,
        layer: Layer::Overlay,
        anchor: Anchor::TOP,
        top: px(OVERLAY_TOP + below * (OVERLAY_HEIGHT + OVERLAY_GAP)),
        size: size(px(OVERLAY_WIDTH), px(OVERLAY_HEIGHT)),
        keyboard: KeyboardInteractivity::None,
        background: WindowBackgroundAppearance::Transparent,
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
    _watching: Subscription,
}

impl ConsentPrompt {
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
            _watching: watching,
        }
    }

    fn answer(&self, allow: bool, cx: &mut Context<'_, Self>) {
        let (task, request) = (self.task, self.request.clone());
        self.host
            .update(cx, |host, cx| host.answer(task, &request, allow, cx));
    }
}

impl Render for ConsentPrompt {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let host = self.host.read(cx);
        let title = host.task_title(self.task, cx);
        let answering = host.model().is_answering(&self.request);
        let error = host.model().error(self.task).map(str::to_owned);
        v_flex()
            .id("computer-use-consent")
            .size_full()
            .p_5()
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
            .child(
                h_flex()
                    .gap_2()
                    .child(Icon::new(IconName::Eye).text_color(brand()))
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Let Claude use your computer?"),
                    ),
            )
            .child(div().text_sm().child(format!(
                "“{title}” wants Computer use. Until this turn ends, Claude sees your screen \
                 and moves the pointer, clicks and types in your apps."
            )))
            .child(muted(
                format!(
                    "A bar stays at the top of the screen the whole time. Its Stop button, or \
                     {KILL_SWITCH}, ends it."
                ),
                cx,
            ))
            .children(error.map(|error| {
                h_flex()
                    .gap_2()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(Icon::new(IconName::CircleAlert).small())
                    .child(error)
            }))
            .child(div().flex_1())
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("computer-use-deny")
                            .small()
                            .outline()
                            .label("Don't allow")
                            .disabled(answering)
                            .on_click(cx.listener(|this, _, _, cx| this.answer(false, cx))),
                    )
                    .child(
                        Button::new("computer-use-allow")
                            .small()
                            .primary()
                            .label("Allow for this turn")
                            .loading(answering)
                            .on_click(cx.listener(|this, _, _, cx| this.answer(true, cx))),
                    ),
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
        let stopping = host.model().is_stopping(self.task);
        let error = host.model().error(self.task).map(str::to_owned);
        let hint = match &error {
            Some(error) => div().text_color(cx.theme().danger).child(error.clone()),
            None => div().text_color(cx.theme().muted_foreground).child(format!(
                "Stop ends it. So does {KILL_SWITCH}, from anywhere."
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
            .border_color(brand())
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(div().size(px(10.)).flex_none().rounded_full().bg(brand()))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("Claude is using your computer for “{title}”")),
                    )
                    .child(hint.truncate().text_xs()),
            )
            .child(
                Button::new("stop-computer-use")
                    .small()
                    .danger()
                    .icon(IconName::Square)
                    .label("Stop")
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
    use gpui::{AppContext as _, Entity, TestAppContext};
    use serde_json::json;
    use tokio::runtime::Runtime;

    use super::{Windows, start};
    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, ListFeed};
    use crate::state::computer_use::ComputerUseHost;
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
}
