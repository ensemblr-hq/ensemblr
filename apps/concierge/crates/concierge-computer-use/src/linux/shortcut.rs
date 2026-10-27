//! The kill switch over the `GlobalShortcuts` portal (ADR 0022).
//!
//! The daemon binds one shortcut on a connection of its own for each
//! session it arms, and closes that portal session when the session ends,
//! which unbinds it. A press fires the kill switch; the portal session
//! closing, or the portal going away, loses it, which stops Computer use
//! too.

use std::future::Future;

use ashpd::desktop::CreateSessionOptions;
use ashpd::desktop::global_shortcuts::{BindShortcutsOptions, GlobalShortcuts, NewShortcut};
use futures_util::{Stream, StreamExt as _};
use tokio::sync::oneshot;
use tokio::time::timeout;

use super::{PORTAL_PATIENCE, connection};
use crate::kill_switch::{Armed, KillSwitchError};

/// The id the portal reports presses by. The desktop remembers the keys
/// the user picked under it.
pub(crate) const SHORTCUT_ID: &str = "kill-switch";

/// What the desktop's shortcut settings call it.
const DESCRIPTION: &str = "Stop Computer use";

/// The keys suggested, in the XDG shortcuts notation. Plain
/// Ctrl+Alt+Escape kills a window on KDE Plasma.
pub(crate) const PREFERRED_TRIGGER: &str = "CTRL+ALT+SHIFT+Escape";

/// Binds the kill switch and returns it armed.
pub(crate) async fn arm() -> Result<Armed, KillSwitchError> {
    let refuse = |why: String| KillSwitchError(format!("The kill switch couldn't be bound: {why}"));
    let connection = connection().await.map_err(refuse)?;
    let portal = GlobalShortcuts::with_connection(connection)
        .await
        .map_err(|error| {
            refuse(format!(
                "your desktop has no Global Shortcuts portal ({error})."
            ))
        })?;
    let session = portal
        .create_session(CreateSessionOptions::default())
        .await
        .map_err(|error| refuse(format!("{error}.")))?;
    let shortcut =
        [NewShortcut::new(SHORTCUT_ID, DESCRIPTION).preferred_trigger(PREFERRED_TRIGGER)];
    let bind = async {
        // Listen before binding, so no press is lost in between.
        let presses = portal.receive_activated().await?;
        let bound = portal
            .bind_shortcuts(&session, &shortcut, None, BindShortcutsOptions::default())
            .await?
            .response()?;
        Ok::<_, ashpd::Error>((presses, bound))
    };
    let (presses, bound) = match timeout(PORTAL_PATIENCE, bind).await {
        Ok(Ok(bound)) => bound,
        Ok(Err(error)) => {
            let _closed = session.close().await;
            return Err(refuse(declined_or(&error)));
        }
        Err(_) => {
            let _closed = session.close().await;
            return Err(refuse(
                "the desktop's shortcut dialog wasn't answered.".to_owned(),
            ));
        }
    };
    let trigger = bound_trigger(
        bound
            .shortcuts()
            .iter()
            .map(|shortcut| (shortcut.id(), shortcut.trigger_description())),
    );
    let trigger = match trigger {
        Ok(trigger) => trigger,
        Err(why) => {
            let _closed = session.close().await;
            return Err(refuse(why.to_owned()));
        }
    };
    tracing::info!(%trigger, "bound the Computer use kill switch");

    let (fired, fired_rx) = oneshot::channel();
    let (cancel, cancelled) = oneshot::channel();
    tokio::spawn(async move {
        let closed = async {
            match session.receive_closed().await {
                Ok(mut closed) => {
                    closed.next().await;
                }
                // Without the signal the binding can't be watched, so it
                // counts as lost.
                Err(error) => {
                    tracing::warn!(%error, "can't watch the kill switch's portal session");
                }
            }
        };
        let presses = presses.map(|pressed| pressed.shortcut_id().to_owned());
        let ended = watch(presses, closed, cancelled, fired).await;
        tracing::debug!(?ended, "the kill switch is no longer bound");
        let _closed = session.close().await;
        drop(portal);
    });
    Ok(Armed::new(fired_rx, Binding { _cancel: cancel }).with_trigger(trigger))
}

/// The keys the desktop bound [`SHORTCUT_ID`] to, from what it reported
/// as `(id, trigger description)` pairs. A shortcut with no keys can't
/// stop anything, so it counts as not bound.
pub(crate) fn bound_trigger<'a>(
    shortcuts: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Result<String, &'static str> {
    let (_, trigger) = shortcuts
        .into_iter()
        .find(|(id, _)| *id == SHORTCUT_ID)
        .ok_or("the desktop bound no shortcut.")?;
    let trigger = trigger.trim();
    if trigger.is_empty() {
        return Err("the desktop bound the shortcut to no keys.");
    }
    Ok(trigger.to_owned())
}

/// What keeps the shortcut bound. Dropping it closes the portal session.
struct Binding {
    _cancel: oneshot::Sender<()>,
}

/// The user's cancel, or the error.
fn declined_or(error: &ashpd::Error) -> String {
    match error {
        ashpd::Error::Response(ashpd::desktop::ResponseError::Cancelled) => {
            "you declined the desktop's shortcut dialog.".to_owned()
        }
        error => format!("{error}."),
    }
}

/// Why watching the shortcut stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ended {
    /// It was pressed, and fired.
    Fired,
    /// The session it guarded ended.
    Cancelled,
    /// The portal stopped reporting presses or closed the session, so the
    /// shortcut can't stop anything any more.
    Lost,
}

/// Fires `fired` on the first press of [`SHORTCUT_ID`] among `presses`,
/// the ids of the shortcuts pressed. Ends without firing when `cancelled`
/// resolves, or, dropping `fired` so the [`Armed`] says the binding is
/// lost, when `presses` ends or `closed` resolves.
pub(crate) async fn watch<P, C>(
    mut presses: P,
    closed: C,
    mut cancelled: oneshot::Receiver<()>,
    fired: oneshot::Sender<()>,
) -> Ended
where
    P: Stream<Item = String> + Unpin,
    C: Future<Output = ()>,
{
    let mut closed = std::pin::pin!(closed);
    loop {
        tokio::select! {
            _ = &mut cancelled => return Ended::Cancelled,
            () = &mut closed => return Ended::Lost,
            next = presses.next() => match next {
                Some(id) if id == SHORTCUT_ID => {
                    let _gone = fired.send(());
                    return Ended::Fired;
                }
                Some(_) => {}
                None => return Ended::Lost,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::future::pending as never;

    use futures_util::{StreamExt as _, stream};
    use tokio::sync::{mpsc, oneshot};

    use super::{Ended, SHORTCUT_ID, bound_trigger, watch};
    use crate::kill_switch::Armed;

    fn presses(ids: &[&str]) -> stream::Iter<std::vec::IntoIter<String>> {
        stream::iter(ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>())
    }

    #[tokio::test]
    async fn a_press_of_the_kill_switch_fires_it() {
        let (fired, fired_rx) = oneshot::channel();
        let (_cancel, cancelled) = oneshot::channel();
        let mut armed = Armed::new(fired_rx, ());
        let pending = stream::pending();

        let ended = watch(
            presses(&["quick-panel", SHORTCUT_ID]).chain(pending),
            never(),
            cancelled,
            fired,
        )
        .await;

        assert_eq!(ended, Ended::Fired);
        assert!(armed.fired().await);
    }

    #[tokio::test]
    async fn other_shortcuts_never_fire_it() {
        let (fired, fired_rx) = oneshot::channel();
        let (cancel, cancelled) = oneshot::channel();
        let (sender, ids) = mpsc::unbounded_channel::<String>();
        let presses = stream::unfold(ids, |mut ids| async move {
            ids.recv().await.map(|id| (id, ids))
        });
        sender.send("quick-panel".to_owned()).unwrap();

        let watching = tokio::spawn(watch(Box::pin(presses), never(), cancelled, fired));
        tokio::task::yield_now().await;
        cancel.send(()).unwrap();

        assert_eq!(watching.await.unwrap(), Ended::Cancelled);
        assert!(!Armed::new(fired_rx, ()).fired().await);
    }

    #[tokio::test]
    async fn a_portal_that_stops_reporting_loses_the_binding() {
        let (fired, fired_rx) = oneshot::channel();
        let (_cancel, cancelled) = oneshot::channel();
        let mut armed = Armed::new(fired_rx, ());

        let ended = watch(presses(&[]), never(), cancelled, fired).await;

        assert_eq!(ended, Ended::Lost);
        assert!(!armed.fired().await);
    }

    #[tokio::test]
    async fn a_closed_portal_session_loses_the_binding() {
        let (fired, fired_rx) = oneshot::channel();
        let (_cancel, cancelled) = oneshot::channel();
        let mut armed = Armed::new(fired_rx, ());

        let ended = watch(stream::pending(), async {}, cancelled, fired).await;

        assert_eq!(ended, Ended::Lost);
        assert!(!armed.fired().await);
    }

    #[test]
    fn a_kill_switch_bound_to_no_keys_is_not_bound() {
        assert_eq!(
            bound_trigger([
                ("quick-panel", "Ctrl+Space"),
                (SHORTCUT_ID, "Ctrl+Alt+Shift+Esc")
            ]),
            Ok("Ctrl+Alt+Shift+Esc".to_owned())
        );
        assert!(bound_trigger([(SHORTCUT_ID, "")]).is_err());
        assert!(bound_trigger([(SHORTCUT_ID, "  ")]).is_err());
        assert!(bound_trigger([("quick-panel", "Ctrl+Space")]).is_err());
        assert!(bound_trigger([]).is_err());
    }
}
