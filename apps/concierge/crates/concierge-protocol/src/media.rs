//! The pictures in a Task's answers (ADR 0132): what the UI asks the daemon
//! to resolve, and what it gets back. The UI never fetches anything: every
//! picture it draws is a file the daemon handed it.

use std::path::PathBuf;

use concierge_core::TaskId;
use serde::{Deserialize, Serialize};

use crate::wire;

/// A request about the pictures in Tasks' answers, sent as
/// [`Request::Media`](crate::Request::Media).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum MediaRequest {
    /// What `reference`, in an answer of `task`, shows as. Answered with
    /// [`Response::Media`](crate::Response::Media) once the daemon has it,
    /// which for a remote picture means after it is fetched.
    Resolve {
        /// The Task whose answer holds it.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// What the answer wrote: a path, absolute or relative to the
        /// Task's working directory, a `file://` URL, or a web address.
        reference: String,
        /// Whether `reference` is a link alone on its line rather than an
        /// image: it becomes a [`Media::LinkCard`] for a known video or
        /// page host and a [`Media::Link`] otherwise, and is never fetched
        /// as a picture.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        link: bool,
    },
    /// Fetches the picture at `url` once, whatever *Load images from the
    /// web* says and over `http` too: the user pressed *Load image* on its
    /// placeholder. Answered with [`Response::Media`](crate::Response::Media).
    LoadOnce {
        /// The Task whose answer holds it.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The picture's address.
        url: String,
    },
    /// What the picture a tool call of `task` read shows as: the image the
    /// call's result returned, which the daemon kept, or else the file at
    /// `path` under [`MediaRequest::Resolve`]'s rules for a path, at most
    /// 10 MB. Answered with [`Response::Media`](crate::Response::Media).
    ReadImage {
        /// The Task whose call read it.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The call's id.
        call: String,
        /// The file the call read, as its input names it.
        path: String,
    },
    /// The settings. Answered with
    /// [`Response::MediaSettings`](crate::Response::MediaSettings).
    Settings,
    /// Changes the settings. Answered with
    /// [`Response::MediaSettings`](crate::Response::MediaSettings).
    SetSettings(MediaSettings),
}

/// How the daemon treats pictures from the web.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaSettings {
    /// *Load images from the web*: whether a picture an answer links to
    /// over `https` is fetched without asking. On unless the user turned
    /// it off.
    pub load_from_web: bool,
}

/// What a reference in an answer shows as.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Media {
    /// A file on this Machine the UI may read and draw: a local file in the
    /// Task's reach, or a fetched picture in the Task's cache.
    File {
        /// Where it is, canonical.
        path: PathBuf,
    },
    /// Something the daemon didn't show. The placeholder names `name` and,
    /// for a web address, offers *Load image*
    /// ([`MediaRequest::LoadOnce`]).
    Blocked {
        /// The file's name for a path, the host for a web address.
        name: String,
        /// Why.
        reason: BlockReason,
    },
    /// The daemon is fetching it for another request now: ask again in a
    /// moment.
    Pending,
    /// A link to a known video or page host, as a card.
    LinkCard {
        /// The page's title.
        title: String,
        /// Its thumbnail in the Task's cache, when it has one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        thumbnail: Option<PathBuf>,
        /// The host, as the card names it.
        host: String,
        /// The address the card opens.
        url: String,
    },
    /// A link that gets no card: shown as the link it is.
    Link,
}

/// Why the daemon didn't show something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockReason {
    /// A local file outside the Task's Folders, its Project's and its
    /// Outputs.
    OutsideFolders,
    /// *Load images from the web* is off.
    WebOff,
    /// The address isn't `https`.
    NotHttps,
    /// The Task's Access level doesn't reach the web, so an answer's own
    /// picture isn't fetched for it: a fetch would carry what the Task
    /// wrote past its sandbox.
    OutsideReach,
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
    /// The server didn't send an image.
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

    use super::{BlockReason, Media, MediaProblem, MediaRequest, MediaSettings};
    use crate::request::Request;
    use crate::response::Response;

    #[test]
    fn media_requests_and_answers_are_written_as_words() {
        let task = "00000000-0000-7000-8000-000000000001";
        let resolve: Request = serde_json::from_value(json!({
            "type": "media", "action": "resolve", "task": task, "reference": "chart.png",
        }))
        .unwrap();
        assert!(matches!(
            resolve,
            Request::Media(MediaRequest::Resolve { link: false, .. })
        ));
        let read: Request = serde_json::from_value(json!({
            "type": "media", "action": "read_image", "task": task,
            "call": "toolu_1", "path": "/w/rewind.jpg",
        }))
        .unwrap();
        assert!(matches!(
            read,
            Request::Media(MediaRequest::ReadImage { ref call, .. }) if call == "toolu_1"
        ));
        assert_eq!(
            serde_json::to_value(Request::Media(MediaRequest::SetSettings(MediaSettings {
                load_from_web: false
            })))
            .unwrap(),
            json!({ "type": "media", "action": "set_settings", "load_from_web": false })
        );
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
        let card = Media::LinkCard {
            title: "A talk".to_owned(),
            thumbnail: None,
            host: "youtube.com".to_owned(),
            url: "https://youtube.com/watch?v=1".to_owned(),
        };
        let written = serde_json::to_string(&card).unwrap();
        assert_eq!(serde_json::from_str::<Media>(&written).unwrap(), card);
    }
}
