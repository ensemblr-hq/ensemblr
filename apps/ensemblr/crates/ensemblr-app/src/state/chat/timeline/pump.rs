//! A timeline's reads (phase 8, Builder A): its Session's subscription on
//! the runtime, each frame handed over in one update, and the one page in
//! flight. Dropping the subscription's task ends it at the daemon too
//! (the pump stops once nobody listens, which drops the subscription).

#[cfg(feature = "bench")]
use std::time::Instant;

use ensemblr_client::{Client, ClientError, SessionEvent};
use ensemblr_core::SessionId;
use ensemblr_core::timeline::TimelineSeq;
use gpui::{Context, px};
use tokio::sync::mpsc::UnboundedSender;

use super::{Asked, SessionTimeline, TimelineFeed};
use crate::model::chat::timeline::window::PAGE;
use crate::state::retry::{RETRY_FIRST, retried, route_failed};

impl SessionTimeline {
    /// Follows the Session through the client, unless it does or has none.
    pub(super) fn subscribe(&mut self, cx: &mut Context<'_, Self>) {
        let (Some(client), Some(io)) = (self.client.clone(), self.io.as_ref()) else {
            return;
        };
        let session = self.session;
        let mut feed = io.forward(move |sender| follow(client, session, sender));
        self.follow = Some(cx.spawn(async move |this, cx| {
            while let Some(first) = feed.recv().await {
                let mut frames = vec![first];
                while let Ok(more) = feed.try_recv() {
                    frames.push(more);
                }
                let taken = this.update(cx, |timeline, cx| {
                    for frame in frames {
                        timeline.receive(frame, cx);
                    }
                });
                if taken.is_err() {
                    return;
                }
            }
        }));
    }

    /// Asks for the page the view needs, if none is on its way. `cx` runs
    /// the read.
    pub(super) fn ask_for_pages(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(asked) = self.page_wanted() {
            self.read(asked, cx);
        }
    }

    /// The page the view needs and can ask for now: older near the top or
    /// while the window is short, newer coming back down. `None` while a
    /// page is on its way or the timeline can't read one.
    pub(super) fn page_wanted(&self) -> Option<Asked> {
        if !self.can_ask() {
            return None;
        }
        let visible = self.visible();
        if self.window.wants_older(&visible) {
            Some(Asked::Older)
        } else {
            self.window.wants_newer(&visible).map(|_| Asked::Newer)
        }
    }

    /// Whether it can ask for a page now: it reads its Session, and no page
    /// is on its way or failed since the view moved.
    fn can_ask(&self) -> bool {
        self.asked.is_none()
            && !self.stalled
            && !self.suspended
            && self.opened()
            && self.fixed.is_none()
    }

    /// Notes whether the rows the list just laid out leave the view short,
    /// and returns whether an older page would fill it, for
    /// [`Self::fill_view`] to ask for.
    ///
    /// Rows folded into their turn's work line draw nothing, so the fewest
    /// rows a window holds (`window::FILL`) may not fill a view, and a view
    /// they don't fill can't scroll to ask for more. Only heights say so,
    /// and the list counts a row it hasn't laid out as 0 px. Noted in place,
    /// as the rows in view are: the view calls this while it draws.
    pub(crate) fn notes_short_view(&self) -> bool {
        let list = &self.list;
        let short = self.shown.older
            && list.viewport_bounds().size.height > px(0.)
            && list.max_offset_for_scrollbar().y <= px(0.);
        if short {
            self.needs.set(usize::MAX);
        } else if self.is_short() {
            self.needs.set(self.window.rows().len());
        }
        short && self.can_ask()
    }

    /// Whether the rows, as last laid out, leave the view short.
    pub(super) fn is_short(&self) -> bool {
        self.needs.get() == usize::MAX
    }

    /// Asks for the older page a short view wants, after
    /// [`Self::notes_short_view`]. `cx` runs the read.
    pub(crate) fn fill_view(&mut self, cx: &mut Context<'_, Self>) {
        if self.is_short() && self.can_ask() {
            self.read(Asked::Older, cx);
        }
    }

    /// Whether the older page was asked for and hasn't arrived.
    #[cfg(test)]
    pub(crate) fn awaits_older_page(&self) -> bool {
        self.asked == Some(Asked::Older)
    }

    /// Reads the page `asked`; without a client (a test's timeline) it only
    /// notes it is waiting for one.
    pub(super) fn read(&mut self, asked: Asked, cx: &mut Context<'_, Self>) {
        self.asked = Some(asked);
        let (Some(client), Some(io)) = (self.client.clone(), self.io.as_ref()) else {
            return;
        };
        let session = self.session;
        let (start, end) = (self.window.start(), self.window.end());
        let read = io.run(async move {
            match (asked, end) {
                (Asked::Newer, Some(end)) => client.read_timeline_after(session, end, PAGE).await,
                (Asked::Older, _) => client.read_timeline(session, start, PAGE).await,
                (Asked::At(prompt), _) => {
                    let after = TimelineSeq(prompt.0.saturating_sub(1));
                    client.read_timeline_after(session, after, PAGE).await
                }
                (Asked::Latest | Asked::Newer, _) => {
                    client.read_timeline(session, None, PAGE).await
                }
            }
        });
        #[cfg(feature = "bench")]
        let started = Instant::now();
        self.reading = Some(cx.spawn(async move |this, cx| {
            let read = read.await;
            let _gone = this.update(cx, |timeline, cx| {
                timeline.reading = None;
                #[cfg(feature = "bench")]
                timeline.read_for(started);
                match read {
                    Some(Ok(page)) => timeline.receive(TimelineFeed::Page(page), cx),
                    Some(Err(error)) => timeline.receive(TimelineFeed::PageFailed(error), cx),
                    None => timeline.asked = None,
                }
            });
        }));
    }

    /// A page read since `started`, for the bench.
    #[cfg(feature = "bench")]
    fn read_for(&mut self, started: Instant) {
        self.paging.pages += 1;
        self.paging
            .page_ms
            .push(started.elapsed().as_secs_f64() * 1e3);
    }
}

/// Follows `session` until nobody listens; dropping the subscription when
/// that happens ends it at the daemon too.
async fn follow(client: Client, session: SessionId, sender: UnboundedSender<TimelineFeed>) {
    tokio::select! {
        () = sender.closed() => {}
        () = pump(&client, session, &sender) => {}
    }
}

/// Sends the Session's feed from `client` for `session` to `sender`. Returns
/// when the receiver closes or the daemon refused for good. A feed its route
/// ended opens again once `client` connects anew.
async fn pump(client: &Client, session: SessionId, sender: &UnboundedSender<TimelineFeed>) {
    let mut connections = client.connections();
    loop {
        connections.mark_unchanged();
        let Some(error) = followed(client, session, sender).await else {
            return;
        };
        let lost = route_failed(&error);
        if sender.send(TimelineFeed::Failed(error)).is_err()
            || !lost
            || connections.changed().await.is_err()
        {
            return;
        }
    }
}

/// Runs one subscription of `client` to `session`, sending its view and what
/// follows to `sender`. Returns the error that ended it, or `None` once nobody
/// listens.
async fn followed(
    client: &Client,
    session: SessionId,
    sender: &UnboundedSender<TimelineFeed>,
) -> Option<ClientError> {
    let mut subscription = match retried(
        || client.subscribe_session(session),
        RETRY_FIRST,
        |error| {
            tracing::debug!(%error, "the Session feed will try again");
        },
    )
    .await
    {
        Ok(subscription) => subscription,
        Err(error) => return Some(error),
    };
    let view = Box::new(subscription.view().clone());
    if sender.send(TimelineFeed::View(view)).is_err() {
        return None;
    }
    loop {
        let feed = match subscription.next().await {
            Ok(SessionEvent::Changes(changes)) => TimelineFeed::Changes(changes),
            Ok(SessionEvent::Resync(view) | SessionEvent::Resubscribed(view)) => {
                TimelineFeed::View(view)
            }
            Ok(SessionEvent::Disconnected) => continue,
            Err(error) => return Some(error),
        };
        if sender.send(feed).is_err() {
            return None;
        }
    }
}
