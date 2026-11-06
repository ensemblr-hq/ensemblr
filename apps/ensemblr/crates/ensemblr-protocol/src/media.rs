//! The pictures in a Session's answers (ADR 0132): what the app asks the
//! daemon to resolve, and what it gets back. The app never reads a file or
//! fetches an address itself: every picture it draws is a file the daemon
//! handed it. Rides [`crate::Request::Media`]
//! (`{"type":"media","media":"resolve",…}`) and [`crate::Response::Media`].

use std::path::PathBuf;

use ensemblr_core::SessionId;
use serde::{Deserialize, Serialize};

/// A request about the pictures in a Session's answers. Each is answered
/// with [`crate::Response::Media`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "media", rename_all = "snake_case")]
pub enum MediaRequest {
    /// What `reference`, in an answer of `session`, shows as, once the
    /// daemon has it: for a remote picture, after it is fetched.
    Resolve {
        /// The Session whose answer holds it.
        session: SessionId,
        /// What the answer wrote: a path, absolute or relative to the
        /// Workspace's worktree, a `file://` URL, or a web address.
        reference: String,
        /// Whether `reference` is a link alone on its line rather than an
        /// image: it is never fetched, and shows as the link it is.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        link: bool,
    },
    /// Fetches the picture at `url` once, whatever *Load images from the
    /// web* says and over `http` too, from a public address only: the user
    /// pressed *Load image* on its placeholder.
    LoadOnce {
        /// The Session whose answer holds it.
        session: SessionId,
        /// The picture's address.
        url: String,
    },
}

/// What a reference in an answer shows as.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Media {
    /// A file on this Machine the app may read and draw: a picture or a
    /// video in the worktree, or a fetched picture in the daemon's cache.
    File {
        /// Where it is, canonical.
        path: PathBuf,
    },
    /// Something the daemon didn't show. The placeholder names `name` and,
    /// for a web address, offers *Load image* ([`MediaRequest::LoadOnce`]).
    Blocked {
        /// The file's name for a path, the host for a web address.
        name: String,
        /// Why.
        reason: BlockReason,
    },
    /// The daemon is fetching it for another request now: ask again in a
    /// moment.
    Pending,
    /// A link alone on its line: shown as the link it is.
    Link,
}

/// Why the daemon didn't show something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockReason {
    /// A local file outside the Workspace's worktree.
    OutsideWorktree,
    /// *Load images from the web* is off.
    WebOff,
    /// The address isn't `https`.
    NotHttps,
    /// It was tried and didn't work.
    Failed(MediaProblem),
}

/// What went wrong with a picture the daemon tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaProblem {
    /// There is no such file, or the reference isn't a path or a web
    /// address.
    Missing,
    /// It is larger than 10 MB.
    TooLarge,
    /// The server didn't send an image, or the file isn't a picture or a
    /// video.
    NotAnImage,
    /// The host is this computer or its local network, which an answer
    /// mustn't make the daemon reach.
    LocalAddress,
    /// The server couldn't be reached, or refused.
    Unreachable,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{BlockReason, Media, MediaProblem, MediaRequest};
    use crate::{Request, Response};

    #[test]
    fn media_requests_and_answers_are_written_as_words() {
        let session = "00000000-0000-7000-8000-000000000001";
        let resolve: Request = serde_json::from_value(json!({
            "type": "media", "media": "resolve", "session": session, "reference": "chart.png",
        }))
        .unwrap();
        assert!(matches!(
            resolve,
            Request::Media(MediaRequest::Resolve { link: false, .. })
        ));
        assert_eq!(
            serde_json::to_value(Response::Media {
                media: Media::Blocked {
                    name: "example.com".to_owned(),
                    reason: BlockReason::Failed(MediaProblem::TooLarge),
                },
            })
            .unwrap(),
            json!({ "type": "media", "media": {
                "type": "blocked", "name": "example.com", "reason": { "failed": "too_large" },
            } })
        );
        let file = Response::Media {
            media: Media::File {
                path: "/w/a.png".into(),
            },
        };
        let written = serde_json::to_string(&file).unwrap();
        assert_eq!(serde_json::from_str::<Response>(&written).unwrap(), file);
    }
}
