//! The pictures in a Task's answers, as the daemon resolves them (ADR
//! 0132): [`TaskPictures`] is the shared renderer's resolver for one Task.
//! It asks the daemon what each reference shows as, through the client, and
//! puts what the daemon refused in plain words. The UI never fetches.

use ensemblr_lang::Msg;
use std::sync::Arc;

use concierge_client::{BlockReason, Client, MediaProblem};
use concierge_core::TaskId;
use ensemblr_ui::markdown::{Media, Resolver, Resolving, is_web, name_of};
use gpui::{App, Entity, SharedString};

use crate::runtime::Io;
use crate::state::app::AppState;
use crate::words::{msg, tr};

/// What a placeholder says when the daemon couldn't be asked.
const UNASKED: Msg = msg("app-couldnt-ask-for-it-it-shows-once");

/// Resolves the pictures in the answers of one Task through the daemon.
pub(crate) struct TaskPictures {
    task: TaskId,
    client: Option<Client>,
    io: Io,
}

/// The resolver of `task`'s answers, on `app`'s connection to the daemon.
pub(crate) fn resolver(app: &Entity<AppState>, task: TaskId, cx: &App) -> Arc<dyn Resolver> {
    let app = app.read(cx);
    #[cfg(any(test, feature = "ui-snapshots"))]
    if let Some(fixed) = app.pictures_override() {
        return fixed.clone();
    }
    Arc::new(TaskPictures {
        task,
        client: app.client().cloned(),
        io: app.io().clone(),
    })
}

impl TaskPictures {
    /// What `asked`, a request to the daemon about `reference`, shows as.
    fn answer<F>(&self, reference: &str, asked: impl FnOnce(Client) -> F) -> Resolving
    where
        F: Future<Output = Result<concierge_client::Media, concierge_client::ClientError>>
            + Send
            + 'static,
    {
        let Some(client) = self.client.clone() else {
            return Box::pin(std::future::ready(Media::Pending));
        };
        let reference = reference.to_owned();
        let answered = self.io.run(asked(client));
        Box::pin(async move {
            match answered.await {
                Some(Ok(media)) => shown(media, &reference),
                Some(Err(error)) => {
                    tracing::warn!(%error, "couldn't resolve a picture in an answer");
                    unasked(&reference)
                }
                None => unasked(&reference),
            }
        })
    }
}

impl Resolver for TaskPictures {
    fn scope(&self) -> SharedString {
        self.task.to_string().into()
    }

    fn resolve(&self, reference: &str, link: bool, _: &mut App) -> Resolving {
        let (task, owned) = (self.task, reference.to_owned());
        self.answer(reference, move |client| async move {
            client.resolve_media(task, owned, link).await
        })
    }

    fn resolve_read(&self, call: &str, path: &str, _: &mut App) -> Resolving {
        let (task, call, owned) = (self.task, call.to_owned(), path.to_owned());
        self.answer(path, move |client| async move {
            client.read_image(task, call, owned).await
        })
    }

    fn load_once(&self, url: &str, _: &mut App) -> Resolving {
        let (task, owned) = (self.task, url.to_owned());
        self.answer(url, move |client| async move {
            client.load_media_once(task, owned).await
        })
    }
}

/// What the daemon's `media` for `reference` shows as.
pub(crate) fn shown(media: concierge_client::Media, reference: &str) -> Media {
    match media {
        concierge_client::Media::File { path } => Media::file(path),
        concierge_client::Media::Blocked { name, reason } => Media::Blocked {
            name: name.into(),
            reason: SharedString::new_static(why(reason)),
            load: is_web(reference) && reason != BlockReason::Failed(MediaProblem::LocalAddress),
        },
        concierge_client::Media::Pending => Media::Pending,
        concierge_client::Media::LinkCard {
            title,
            thumbnail,
            host,
            url,
        } => Media::LinkCard {
            title: title.into(),
            thumbnail,
            host: host.into(),
            url: url.into(),
        },
        concierge_client::Media::Link => Media::Link,
    }
}

/// Why the daemon didn't show a picture, in plain words.
pub(crate) fn why(reason: BlockReason) -> &'static str {
    match reason {
        BlockReason::OutsideFolders => tr("app-picture-its-outside-this-tasks-folders"),
        BlockReason::WebOff => tr("app-picture-pictures-from-the-web-are-off-in"),
        BlockReason::NotHttps => tr("app-picture-its-address-isnt-secure-so-it-wasnt"),
        BlockReason::OutsideReach => tr("app-picture-this-tasks-access-level-doesnt-reach-the"),
        BlockReason::Failed(MediaProblem::Missing) => tr("app-picture-theres-no-such-file"),
        BlockReason::Failed(MediaProblem::TooLarge) => tr("app-picture-its-larger-than-10-mb"),
        BlockReason::Failed(MediaProblem::NotAnImage) => tr("app-picture-it-isnt-a-picture"),
        BlockReason::Failed(MediaProblem::LocalAddress) => tr("app-picture-local-address"),
        BlockReason::Failed(MediaProblem::Unreachable) => tr("app-picture-couldnt-reach-it"),
    }
}

/// The placeholder of a picture the daemon couldn't be asked about.
fn unasked(reference: &str) -> Media {
    Media::Blocked {
        name: name_of(reference).into(),
        reason: UNASKED.into(),
        load: false,
    }
}

#[cfg(test)]
mod tests {
    use concierge_client::{BlockReason, MediaProblem};
    use ensemblr_ui::markdown::Media;

    use super::shown;

    #[test]
    fn a_web_picture_the_daemon_refused_offers_load_image_and_a_file_does_not() {
        let blocked = |reason| concierge_client::Media::Blocked {
            name: "x.test".to_owned(),
            reason,
        };
        let Media::Blocked { load, reason, .. } =
            shown(blocked(BlockReason::WebOff), "https://x.test/a.png")
        else {
            panic!("not blocked");
        };
        assert!(load);
        assert_eq!(
            reason.as_ref(),
            "Pictures from the web are off in Settings."
        );
        let Media::Blocked { load, .. } = shown(blocked(BlockReason::OutsideFolders), "/etc/a.png")
        else {
            panic!("not blocked");
        };
        assert!(!load);
        let Media::Blocked { load, .. } = shown(
            blocked(BlockReason::Failed(MediaProblem::LocalAddress)),
            "https://router.lan/a.png",
        ) else {
            panic!("not blocked");
        };
        assert!(!load);
    }

    #[test]
    fn a_file_and_a_card_carry_over() {
        assert_eq!(
            shown(
                concierge_client::Media::File {
                    path: "/t/a.png".into()
                },
                "a.png"
            ),
            Media::file("/t/a.png")
        );
        assert_eq!(
            shown(concierge_client::Media::Link, "https://x.test"),
            Media::Link
        );
    }
}
