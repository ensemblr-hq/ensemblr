//! Typing into the composer (phase 8, Builder C; the plan's §4): the
//! visible Workspace's open tab streams on screen while synthetic keys go
//! into its composer at `keys_per_s`, after `prefill_chars` in the draft,
//! each timed from dispatch to the present of the frame that shows it,
//! from the window's input latency histogram, as the sidebar filter's
//! typing step is.

use std::time::{Duration, Instant};

use gpui::base::Root;
use gpui::{App, AppContext as _, AsyncApp, Entity, Keystroke, WindowHandle};

use super::report::{Phase, Stats, Step};
use super::{Frames, KEYS, count, monotonic_ns, ns_ms, until};
use crate::ui::chat::composer::ComposerView;
use crate::ui::main_window::MainWindow;

/// The prose a long draft is filled with, again and again.
const PROSE: &str = "Read the failing test first, then the code it calls, and change only what the failure points at. ";

/// How long a line of the prefilled draft runs before it breaks.
const LINE: usize = 80;

/// Long prefill can resize the field over two frames. It is fixture setup,
/// so it must be on screen before the first measured key is dispatched.
const PREFILL_SETTLE: Duration = Duration::from_millis(50);

/// How long the chat tabs get to draw the open tab's composer.
const COMPOSER_PATIENCE: Duration = Duration::from_secs(2);

/// Plays `step`, a `ComposerTyping`.
pub(super) async fn play(
    step: &Step,
    main: WindowHandle<Root>,
    frames: &mut Frames,
    cx: &mut AsyncApp,
) -> Result<Phase, String> {
    let Step::ComposerTyping {
        label,
        ms,
        keys_per_s,
        prefill_chars,
    } = step
    else {
        return Err("not a composer typing step".to_owned());
    };
    let keys = KEYS
        .iter()
        .map(|key| Keystroke::parse(key).map_err(|error| error.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    let in_window = |cx: &mut AsyncApp, act: &dyn Fn(&mut gpui::Window, &mut App)| {
        cx.update_window(main.into(), |_, window, cx| act(window, cx))
            .map_err(|error| error.to_string())
    };
    let composer = composer(main, cx).await?;
    let draft = prefill(usize::try_from(*prefill_chars).unwrap_or(usize::MAX));
    let filled = Instant::now();
    in_window(cx, &|window, cx| {
        composer.update(cx, |composer, cx| {
            composer.fill(&draft, window, cx);
            composer.focus(window, cx);
        });
    })?;
    frames
        .first_after(filled, Duration::from_secs(1), cx)
        .await
        .map_err(|_| "the composer's prefill drew no frame".to_owned())?;
    cx.background_executor().timer(PREFILL_SETTLE).await;
    frames.drain();
    frames.take();
    let before = cx
        .update(|cx| main.update(cx, |_, window, _| window.input_latency_snapshot()))
        .map_err(|error| error.to_string())?;
    let every = Duration::from_secs_f64(1.0 / f64::from((*keys_per_s).max(1)));
    let from = Instant::now();
    let end = from + Duration::from_millis(*ms);
    let mut sent = 0_usize;
    while Instant::now() < end {
        let key = keys[sent % keys.len()].clone();
        in_window(cx, &move |window, cx| {
            let _handled = window.dispatch_keystroke(key.clone(), cx);
        })?;
        sent += 1;
        cx.background_executor().timer(every).await;
    }
    let to = Instant::now();
    // The field empties and loses the keyboard, so the idle window that
    // follows has no draft and no caret blinking.
    in_window(cx, &|window, cx| {
        composer.update(cx, |composer, cx| composer.fill("", window, cx));
        window.blur(cx);
    })?;
    let mut latency = cx
        .update(|cx| main.update(cx, |_, window, _| window.input_latency_snapshot()))
        .map_err(|error| error.to_string())?
        .latency_histogram;
    latency
        .subtract(&before.latency_histogram)
        .map_err(|error| error.to_string())?;
    if latency.is_empty() {
        return Err("no key reached a frame".to_owned());
    }
    Ok(Phase::ComposerTyping {
        label: label.clone(),
        from_ns: monotonic_ns(from),
        to_ns: monotonic_ns(to),
        keys: count(sent),
        input_ms: Stats {
            p50: ns_ms(latency.value_at_quantile(0.5)),
            p99: ns_ms(latency.value_at_quantile(0.99)),
            max: ns_ms(latency.max()),
        },
    })
}

/// The composer of the tab on screen, once the chat tabs drew it: they
/// make it as they render, so a tab opened since their last frame has none.
async fn composer(
    main: WindowHandle<Root>,
    cx: &mut AsyncApp,
) -> Result<Entity<ComposerView>, String> {
    until(main, COMPOSER_PATIENCE, cx, |window, cx| {
        let root = window.root::<Root>().flatten()?;
        let view = root.read(cx).view().clone().downcast::<MainWindow>().ok()?;
        let chat = view.read(cx).chat().clone();
        chat.read(cx).composer().cloned()
    })
    .await?
    .ok_or_else(|| "no composer is on screen".to_owned())
}

/// A draft of `chars` characters of prose, a line break every [`LINE`].
fn prefill(chars: usize) -> String {
    let mut draft = String::with_capacity(chars);
    let mut line = 0;
    for character in PROSE.chars().cycle().take(chars) {
        if line >= LINE && character == ' ' {
            draft.push('\n');
            line = 0;
        } else {
            draft.push(character);
            line += 1;
        }
    }
    draft
}

#[cfg(test)]
mod tests {
    use super::prefill;

    #[test]
    fn a_long_draft_is_prose_of_the_length_asked_in_lines() {
        let draft = prefill(4_000);
        assert_eq!(draft.chars().count(), 4_000);
        assert!(draft.lines().count() > 40, "{}", draft.lines().count());
        assert!(draft.lines().all(|line| line.chars().count() <= 120));
        assert_eq!(prefill(0), "");
    }
}
