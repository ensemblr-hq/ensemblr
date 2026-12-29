//! Delivers the automation notices (ADR 0317): a toast with Review while the
//! Main window is the one the user is in, else a desktop notification under
//! `desktopNotifications`. A click on either opens the repository's
//! Automations.

use std::time::Duration;

use gpui::{App, Global, Task};

use super::{Notice, Opens, main_in_front, post};
use crate::app::Ensemblr;
use crate::model::automations::notices;
use crate::state::automation_notices::{self as observer, Observer};

/// How long changes gather before the automations are looked at again, since
/// the app's state changes many times a second while agents work.
const SETTLE_MS: i64 = 500;

/// The observer, and the one timer that wakes it.
#[derive(Default)]
struct Watch {
    observer: Option<Observer>,
    /// When the timer fires, milliseconds since the Unix epoch.
    due: Option<(i64, Task<()>)>,
}

impl Global for Watch {}

/// Looks at the automations shortly after a change of the app's state.
pub(super) fn changed(cx: &mut App) {
    let at = now(cx) + SETTLE_MS;
    wake_at(at, cx);
}

/// Has the timer fire at `at`, unless it already fires sooner.
fn wake_at(at: i64, cx: &mut App) {
    let now = now(cx);
    if cx
        .default_global::<Watch>()
        .due
        .as_ref()
        .is_some_and(|(due, _)| *due <= at)
    {
        return;
    }
    let delay = Duration::from_millis(u64::try_from(at - now).unwrap_or(0));
    let task = cx.spawn(async move |cx| {
        cx.background_executor().timer(delay).await;
        cx.update(look);
    });
    cx.global_mut::<Watch>().due = Some((at, task));
}

/// Asks what no Machine said yet, shows the observer the app as it is,
/// delivers what it says and sets the timer for the wait that is under way.
/// The observer itself passes over an app that hasn't moved.
fn look(cx: &mut App) {
    let app = cx.global::<Ensemblr>().app.clone();
    app.update(cx, crate::state::app::AppState::read_undeclared);
    let now = now(cx);
    let kept = cx.default_global::<Watch>().observer.take();
    let state = app.read(cx);
    let mut observer = kept.unwrap_or_else(|| Observer::open(state));
    let notices = observer.observe(state, now);
    let wakes_at = observer.wakes_at();
    let watch = cx.global_mut::<Watch>();
    watch.observer = Some(observer);
    let fired = watch.due.take();
    if let Some(at) = wakes_at {
        wake_at(at, cx);
    }
    deliver(&notices, cx);
    if let Some((_, task)) = fired {
        task.detach();
    }
}

/// Says `notices`, in the window when the user is in it, else on the desktop.
fn deliver(notices: &[notices::Notice], cx: &mut App) {
    if notices.is_empty() {
        return;
    }
    let app = cx.global::<Ensemblr>().app.clone();
    if main_in_front(cx)
        && let Some(window) = crate::app::main_window(cx)
    {
        for notice in notices {
            crate::state::toast::push(window, observer::toast(&app, notice), cx);
        }
        return;
    }
    let preferences = app.read(cx).chat().preferences.notifications;
    if preferences.desktop {
        let private = cfg!(target_os = "macos");
        let notices = notices
            .iter()
            .map(|notice| desktop(notice, private))
            .collect();
        post(notices, preferences.sound, cx);
    }
}

/// `notice` as a desktop notification, with no names when `private`.
fn desktop(notice: &notices::Notice, private: bool) -> Notice {
    let (summary, body) = observer::text(notice, private);
    Notice {
        summary,
        body,
        opens: Some(Opens::Automations { at: notice.at }),
    }
}

/// Milliseconds since the Unix epoch.
fn now(cx: &App) -> i64 {
    i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX)
}
