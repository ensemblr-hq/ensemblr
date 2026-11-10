//! Phase 15's bench steps (Builder C; the plan's §3.7): Settings opened
//! cold, from the command to the first frame that shows the pane (budget
//! p99 under 100 ms), and keys into the command palette, each to the frame
//! that shows its results (budget p99 at most 16 ms), the palette being
//! Builder B's.

use std::time::{Duration, Instant};

use ensemblr_core::WorkspaceId;
use ensemblr_core::setup::SettingsPane;
use gpui::base::Root;
use gpui::{App, AppContext as _, AsyncApp, Entity, Keystroke, WindowHandle};
use gpui_component::WindowExt as _;

use super::report::{Phase, Stats, Step};
use super::{Frames, count, monotonic_ns, ms_of, ns_ms, until};
use crate::command::Dismiss;
use crate::command::settings::{OpenSettingsPane, ShowPalette};
use crate::state::app::AppState;

/// How long one open may take before the step fails.
const PATIENCE: Duration = Duration::from_secs(5);

/// The rest after leaving Settings, so the next open starts from a still
/// window.
const REST: Duration = Duration::from_millis(200);

/// What the palette is typed: a file's name, then back to empty.
const QUERY: [&str; 12] = [
    "m",
    "a",
    "i",
    "n",
    "r",
    "s",
    "backspace",
    "backspace",
    "backspace",
    "backspace",
    "backspace",
    "backspace",
];

/// Plays `step`, an `OpenSettings` or a `PaletteTyping`.
pub(super) async fn play(
    step: &Step,
    app: &Entity<AppState>,
    main: WindowHandle<Root>,
    frames: &mut Frames,
    cx: &mut AsyncApp,
) -> Result<Phase, String> {
    let played = match step {
        Step::OpenSettings { count, panes } => open(*count, panes, app, frames, cx).await,
        Step::PaletteTyping {
            keys,
            keys_per_s,
            workspace,
        } => palette(*keys, *keys_per_s, *workspace, app, main, cx).await,
        _ => Err("not a Settings step".to_owned()),
    };
    // As after the other typing steps: no caret blinks in the idle window.
    cx.update_window(main.into(), |_, window, cx| window.blur(cx))
        .map_err(|error| error.to_string())?;
    played
}

/// `made` opens of Settings round `panes`, each left before the next.
async fn open(
    made: u32,
    panes: &[SettingsPane],
    app: &Entity<AppState>,
    frames: &mut Frames,
    cx: &mut AsyncApp,
) -> Result<Phase, String> {
    let from = Instant::now();
    let mut opens = Vec::new();
    let made = usize::try_from(made).unwrap_or(usize::MAX);
    for (index, pane) in panes.iter().cycle().take(made).enumerate() {
        frames.drain();
        frames.take();
        let at = Instant::now();
        let action = OpenSettingsPane { pane: *pane };
        cx.update(|cx| cx.dispatch_action(&action));
        let shown = frames
            .first_after(at, PATIENCE, cx)
            .await
            .map_err(|_| format!("no frame showed open {index} ({pane:?})"))?;
        opens.push(ms_of(shown.present.present_end.duration_since(at)));
        // Leaving drops the view, so the next open builds its pane again.
        cx.update(|cx| app.update(cx, AppState::back));
        cx.background_executor().timer(REST).await;
    }
    let to = Instant::now();
    Ok(Phase::OpenSettings {
        from_ns: monotonic_ns(from),
        to_ns: monotonic_ns(to),
        opens: count(opens.len()),
        open_ms: Stats::of(opens).ok_or("no open was made")?,
    })
}

/// `keys` keys into the palette, `keys_per_s` a second, on `workspace`.
async fn palette(
    keys: u32,
    keys_per_s: u32,
    workspace: Option<WorkspaceId>,
    app: &Entity<AppState>,
    main: WindowHandle<Root>,
    cx: &mut AsyncApp,
) -> Result<Phase, String> {
    let query = QUERY
        .iter()
        .map(|key| Keystroke::parse(key).map_err(|error| error.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    let in_window = |cx: &mut AsyncApp, act: &dyn Fn(&mut gpui::Window, &mut App)| {
        cx.update_window(main.into(), |_, window, cx| act(window, cx))
            .map_err(|error| error.to_string())
    };
    if let Some(workspace) = workspace {
        cx.update(|cx| app.update(cx, |app, cx| app.select(workspace, cx)));
    }
    // The step before blurred the window, which takes the keyboard back as
    // it next draws; until then a window action reaches no handler.
    let live = |window: &mut gpui::Window, cx: &mut App| {
        window.is_action_available(&ShowPalette, cx).then_some(())
    };
    until(main, PATIENCE, cx, live)
        .await?
        .ok_or("the palette's command never came live in the Main window")?;
    in_window(cx, &|window, cx| {
        window.dispatch_action(Box::new(ShowPalette), cx);
    })?;
    until(main, PATIENCE, cx, |window, cx| {
        window.has_active_dialog(cx).then_some(())
    })
    .await?
    .ok_or("the palette didn't open")?;
    cx.background_executor()
        .timer(Duration::from_millis(200))
        .await;
    let before = cx
        .update(|cx| main.update(cx, |_, window, _| window.input_latency_snapshot()))
        .map_err(|error| error.to_string())?;
    let every = Duration::from_secs_f64(1.0 / f64::from(keys_per_s.max(1)));
    let from = Instant::now();
    let total = usize::try_from(keys).unwrap_or(usize::MAX);
    for sent in 0..total {
        let key = query[sent % query.len()].clone();
        in_window(cx, &move |window, cx| {
            let _handled = window.dispatch_keystroke(key.clone(), cx);
        })?;
        cx.background_executor().timer(every).await;
    }
    let to = Instant::now();
    in_window(cx, &|window, cx| {
        window.dispatch_action(Box::new(Dismiss), cx);
    })?;
    let mut latency = cx
        .update(|cx| main.update(cx, |_, window, _| window.input_latency_snapshot()))
        .map_err(|error| error.to_string())?
        .latency_histogram;
    latency
        .subtract(&before.latency_histogram)
        .map_err(|error| error.to_string())?;
    if latency.is_empty() {
        return Err("no key reached a frame: is the palette there?".to_owned());
    }
    Ok(Phase::PaletteTyping {
        from_ns: monotonic_ns(from),
        to_ns: monotonic_ns(to),
        keys: count(total),
        input_ms: Stats {
            p50: ns_ms(latency.value_at_quantile(0.5)),
            p99: ns_ms(latency.value_at_quantile(0.99)),
            max: ns_ms(latency.max()),
        },
    })
}
