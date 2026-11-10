//! What each reference shows as, once the resolver said, per window's app:
//! asked once, drawn as pending until the answer comes, asked again a
//! moment after a pending one, and redrawn where it shows.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use gpui::{App, EntityId, Global, SharedString};

use super::media::{Media, Resolver, Resolving};

/// How long a pending answer waits before it is asked again.
pub(crate) const RETRY: Duration = Duration::from_millis(500);

/// Who a reference is: the resolver's scope, the reference as written, and
/// whether it is a link alone on its line.
type Key = (SharedString, SharedString, bool);

/// Where one reference is.
enum Slot {
    /// Asked; the answer hasn't come.
    Asking,
    /// Pending: asked again after [`RETRY`].
    Waiting,
    /// Answered.
    Known(Media),
}

/// Every reference asked about in this app, and the views to redraw when
/// one is answered.
#[derive(Default)]
struct Store {
    slots: HashMap<Key, Slot>,
    shown_in: HashMap<Key, Vec<EntityId>>,
}

impl Global for Store {}

/// Forgets every answer, so each picture on screen is asked about again:
/// after something that changes the answers, such as the setting that
/// lets pictures load from the web.
pub fn forget_answers(cx: &mut App) {
    if cx.has_global::<Store>() {
        cx.global_mut::<Store>().slots.clear();
    }
    cx.refresh_windows();
}

/// What `reference` shows as through `resolver`, asking it the first time;
/// `view` is redrawn when the answer comes. [`Media::Pending`] until then.
pub(crate) fn media(
    resolver: &Arc<dyn Resolver>,
    reference: &str,
    link: bool,
    view: Option<EntityId>,
    cx: &mut App,
) -> Media {
    if let Some(media) = resolver.known(reference, link) {
        return media;
    }
    let key: Key = (resolver.scope(), reference.to_owned().into(), link);
    // Read first: this runs as views draw, and gpui-fast draws every view
    // that read a global again after a write, whatever was written. So the
    // store is written only for a view or a reference it hasn't seen.
    let store = cx.try_global::<Store>();
    let answer = store
        .and_then(|store| store.slots.get(&key))
        .map(|slot| match slot {
            Slot::Known(media) => media.clone(),
            Slot::Asking | Slot::Waiting => Media::Pending,
        });
    let unseen = view.filter(|view| {
        !store
            .and_then(|store| store.shown_in.get(&key))
            .is_some_and(|views| views.contains(view))
    });
    if let Some(view) = unseen {
        cx.default_global::<Store>()
            .shown_in
            .entry(key.clone())
            .or_default()
            .push(view);
    }
    if let Some(answer) = answer {
        return answer;
    }
    let asked = resolver.resolve(reference, link, cx);
    ask(key, asked, cx);
    Media::Pending
}

/// Fetches the picture at `url` once through `resolver`: *Load image*.
pub(crate) fn load_once(resolver: &Arc<dyn Resolver>, url: &str, cx: &mut App) {
    let key: Key = (resolver.scope(), url.to_owned().into(), false);
    let asked = resolver.load_once(url, cx);
    ask(key.clone(), asked, cx);
    redraw(&key, cx);
}

/// Waits for `asked`, and keeps what it answers under `key`.
fn ask(key: Key, asked: Resolving, cx: &mut App) {
    cx.default_global::<Store>()
        .slots
        .insert(key.clone(), Slot::Asking);
    cx.spawn(async move |cx| {
        let media = asked.await;
        cx.update(|cx| settle(key, media, cx));
    })
    .detach();
}

/// Keeps `media` under `key` and redraws where it shows. A pending answer
/// is forgotten after [`RETRY`], so the next frame asks again.
fn settle(key: Key, media: Media, cx: &mut App) {
    let pending = media == Media::Pending;
    let slot = if pending {
        Slot::Waiting
    } else {
        Slot::Known(media)
    };
    cx.default_global::<Store>().slots.insert(key.clone(), slot);
    if pending {
        cx.spawn(async move |cx| {
            cx.background_executor().timer(RETRY).await;
            cx.update(|cx| {
                cx.default_global::<Store>().slots.remove(&key);
                redraw(&key, cx);
            });
        })
        .detach();
    } else {
        redraw(&key, cx);
    }
}

/// Redraws the views `key` shows in.
fn redraw(key: &Key, cx: &mut App) {
    let views = cx
        .default_global::<Store>()
        .shown_in
        .get(key)
        .cloned()
        .unwrap_or_default();
    for view in views {
        cx.notify(view);
    }
    cx.refresh_windows();
}
