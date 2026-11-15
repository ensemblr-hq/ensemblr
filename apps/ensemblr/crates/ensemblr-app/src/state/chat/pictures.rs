//! The pictures in a Session's answers, as the daemon resolves them (ADR
//! 0132): [`SessionPictures`] is the shared renderer's resolver for one
//! Session. It asks the daemon what each reference shows as, through the
//! client, and puts what the daemon refused in plain words. The app never
//! reads a file or fetches an address itself.

use std::sync::Arc;

use ensemblr_client::{BlobPlace, BlockReason, Client, ClientError, MediaProblem};
use ensemblr_core::SessionId;
use ensemblr_ui::markdown::{Media, Resolver, Resolving, is_web, name_of};
use gpui::{App, SharedString};

use crate::runtime::Io;
use crate::state::blobs::Blobs;
use crate::strings::chat::pictures::{UNASKED, why};

/// Resolves the pictures in one Session's answers through the daemon.
struct SessionPictures {
    session: SessionId,
    client: Client,
    io: Io,
    blobs: Blobs,
}

/// The resolver of `session`'s answers, on `client`. A picture of an
/// Environment on another Machine is read into `blobs` and drawn from
/// there (ADR 0193).
pub(crate) fn resolver(
    session: SessionId,
    client: Client,
    io: Io,
    blobs: Blobs,
) -> Arc<dyn Resolver> {
    Arc::new(SessionPictures {
        session,
        client,
        io,
        blobs,
    })
}

impl SessionPictures {
    /// What `asked`, a request to the daemon about `reference`, shows as.
    fn answer<F>(&self, reference: &str, asked: impl FnOnce(Client) -> F) -> Resolving
    where
        F: Future<Output = Result<ensemblr_client::Media, ClientError>> + Send + 'static,
    {
        let reference = reference.to_owned();
        let answered = self.io.run(asked(self.client.clone()));
        let (session, client, io, blobs) = (
            self.session,
            self.client.clone(),
            self.io.clone(),
            self.blobs.clone(),
        );
        Box::pin(async move {
            match answered.await {
                Some(Ok(ensemblr_client::Media::File { path })) => {
                    let place = BlobPlace::Media {
                        session,
                        path: path.clone(),
                    };
                    let local = io
                        .run(async move { blobs.local(&client, path, place).await })
                        .await;
                    match local {
                        Some(Ok(path)) => Media::file(path),
                        Some(Err(error)) => {
                            tracing::warn!(%error, "couldn't fetch a picture in an answer");
                            unasked(&reference)
                        }
                        None => unasked(&reference),
                    }
                }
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

impl Resolver for SessionPictures {
    fn scope(&self) -> SharedString {
        self.session.to_string().into()
    }

    fn resolve(&self, reference: &str, link: bool, _: &mut App) -> Resolving {
        let (session, owned) = (self.session, reference.to_owned());
        self.answer(reference, move |client| async move {
            client.resolve_media(session, owned, link).await
        })
    }

    fn load_once(&self, url: &str, _: &mut App) -> Resolving {
        let (session, owned) = (self.session, url.to_owned());
        self.answer(url, move |client| async move {
            client.load_media_once(session, owned).await
        })
    }
}

/// What the daemon's `media` for `reference` shows as.
pub(crate) fn shown(media: ensemblr_client::Media, reference: &str) -> Media {
    match media {
        ensemblr_client::Media::File { path } => Media::file(path),
        ensemblr_client::Media::Blocked { name, reason } => Media::Blocked {
            name: name.into(),
            reason: SharedString::new_static(why(reason)),
            load: is_web(reference) && reason != BlockReason::Failed(MediaProblem::LocalAddress),
        },
        ensemblr_client::Media::Pending => Media::Pending,
        ensemblr_client::Media::Link => Media::Link,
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
    use ensemblr_client::{BlockReason, MediaProblem};
    use ensemblr_ui::markdown::Media;

    use super::shown;

    fn blocked(reason: BlockReason) -> ensemblr_client::Media {
        ensemblr_client::Media::Blocked {
            name: "x.test".to_owned(),
            reason,
        }
    }

    #[test]
    fn a_web_picture_the_daemon_refused_offers_load_image_and_a_file_does_not() {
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
        let Media::Blocked { load, .. } =
            shown(blocked(BlockReason::OutsideWorktree), "/etc/a.png")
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
        assert!(!load, "a local address never loads, even once");
    }

    #[test]
    fn a_file_and_a_link_carry_over() {
        assert_eq!(
            shown(
                ensemblr_client::Media::File {
                    path: "/w/a.png".into()
                },
                "a.png"
            ),
            Media::file("/w/a.png")
        );
        assert_eq!(
            shown(ensemblr_client::Media::Link, "https://x.test"),
            Media::Link
        );
    }
}
