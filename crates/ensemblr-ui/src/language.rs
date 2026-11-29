//! What both apps do when the language on screen changes (ADR 0212): one
//! global they bump, which views read to fold the language into a cache key
//! and observe to rebuild words they kept, and a field placeholder that
//! follows it.
//!
//! GPUI redraws every window on `refresh_windows`, but a view that keeps
//! words it built (a cached timeline, an input's placeholder, a list's
//! measured rows) keeps them in the old language until it hears of the
//! change. An app calls [`changed`] right after
//! [`ensemblr_lang::set`] returned `true`.
use gpui::base::input::InputBaseState;
use gpui::{App, Context, Global, SharedString, Subscription, Window};
use gpui_component::input::InputModeKind;

/// How many times the language on screen changed since the app started.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Epoch(u64);

impl Global for Epoch {}

/// The number of language changes so far; a view that reads it is built
/// again when it moves, and a cache keyed by it is stale after a change.
///
/// `cx` is any app context; the value is 0 until the first [`changed`].
#[must_use]
pub fn epoch(cx: &App) -> u64 {
    cx.try_global::<Epoch>().map_or(0, |epoch| epoch.0)
}

/// Says the language on screen changed: bumps [`epoch`], which wakes every
/// observer of it ([`App::observe_global`]).
///
/// `cx` is the app; call it after `ensemblr_lang::set` returned `true` and
/// before the windows are refreshed.
pub fn changed(cx: &mut App) {
    cx.set_global(Epoch(epoch(cx) + 1));
}

/// Calls `f` on `view` after each language change, with the window it is
/// drawn in: the place to read again words the view kept.
///
/// `window` and `cx` are the view's; keep the [`Subscription`] as long as
/// the view cares.
pub fn observe_in<T: 'static>(
    window: &Window,
    cx: &mut Context<'_, T>,
    f: impl FnMut(&mut T, &mut Window, &mut Context<'_, T>) + 'static,
) -> Subscription {
    cx.observe_global_in::<Epoch>(window, f)
}

/// [`observe_in`] for a view that has no window at hand when it is built.
///
/// `cx` is the view's; `f` runs on it after each language change.
pub fn observe<T: 'static>(
    cx: &mut Context<'_, T>,
    f: impl FnMut(&mut T, &mut Context<'_, T>) + 'static,
) -> Subscription {
    cx.observe_global::<Epoch>(f)
}

/// An input whose placeholder is words in the language on screen.
pub trait FollowsLanguage: Sized {
    /// Gives the input the placeholder `text` reads now, and again after
    /// each language change.
    ///
    /// `window` and `cx` are the ones the input is built with; `text` is
    /// called for every reading, so it must read its words then (a `Msg`, or a
    /// catalogue lookup made inside it), never hold a string read earlier. The input returned
    /// is the one given, so it chains like `InputState::placeholder`.
    ///
    /// The observer is not kept by the input: GPUI drops it at the first
    /// language change after the input is released, so a closed picker
    /// costs one idle closure until then.
    #[must_use]
    fn placeholder_following<T: Into<SharedString>>(
        self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
        text: impl Fn() -> T + 'static,
    ) -> Self;
}

impl<M: InputModeKind> FollowsLanguage for InputBaseState<M> {
    /// See [`FollowsLanguage::placeholder_following`].
    fn placeholder_following<T: Into<SharedString>>(
        self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
        text: impl Fn() -> T + 'static,
    ) -> Self {
        let state = self.placeholder(text());
        cx.observe_global_in::<Epoch>(window, move |input, window, cx| {
            input.set_placeholder(text(), window, cx);
        })
        .detach();
        state
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::TestAppContext;
    use gpui_component::input::InputState;

    use super::{FollowsLanguage as _, changed, epoch};

    #[gpui::test]
    fn the_epoch_counts_each_change(cx: &mut TestAppContext) {
        cx.update(|cx| {
            assert_eq!(epoch(cx), 0);
            changed(cx);
            changed(cx);
            assert_eq!(epoch(cx), 2);
        });
    }

    #[gpui::test]
    fn a_following_placeholder_is_read_again_after_a_change(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let reads = Rc::new(Cell::new(0_u32));
        let counted = Rc::clone(&reads);
        let (_input, cx) = cx.add_window_view(|window, cx| {
            InputState::new(window, cx).placeholder_following(window, cx, move || {
                counted.set(counted.get() + 1);
                format!("read {}", counted.get())
            })
        });
        cx.run_until_parked();
        let before = reads.get();
        cx.update(|_, cx| changed(cx));
        cx.run_until_parked();
        assert!(reads.get() > before);
    }
}
