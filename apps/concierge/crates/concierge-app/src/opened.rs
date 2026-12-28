//! What macOS has the app open (ADR 0292): files and `concierge://share`
//! links, from the Share extension, from Finder's Open With and from web
//! pages. Each becomes a Share for the picker.
//!
//! macOS brings the first ones while the app is still starting, before there
//! is an [`App`](gpui::App) to act on them, so they wait in a channel.

use std::path::Path;

use concierge_core::{Share, ShareArgumentError};
use tokio::sync::mpsc::{self, UnboundedReceiver};

use crate::command::{Received, ShareRequest, ShareTarget, Source, UiCommand};

/// The Shares macOS had the app open and nobody took yet.
pub(crate) struct Opened(UnboundedReceiver<Received>);

/// What GPUI calls with the addresses macOS has the app open, and where the
/// Shares in them arrive. The callback may run before the app has started.
pub(crate) fn channel() -> (impl FnMut(Vec<String>) + 'static, Opened) {
    let (sender, shares) = mpsc::unbounded_channel();
    let open = move |addresses: Vec<String>| {
        if let Some(request) = share(&addresses) {
            let command = UiCommand::Share(Box::new(request));
            let _app_is_quitting = sender.send(Received::now(command, Source::Opened));
        }
    };
    (open, Opened(shares))
}

impl Opened {
    /// The Shares that have arrived, without waiting for more.
    pub(crate) fn waiting(&mut self) -> Vec<Received> {
        std::iter::from_fn(|| self.0.try_recv().ok()).collect()
    }

    /// The next Share, once it arrives. `None` when no more can.
    pub(crate) async fn next(&mut self) -> Option<Received> {
        self.0.recv().await
    }
}

/// The Share that `addresses` make up, for the picker: any program can have
/// the app open something, so none of them chooses a Task. An address that
/// can't be shared is left out, and the log says only of what kind it was: it
/// may name anything. `None` when nothing is left.
fn share(addresses: &[String]) -> Option<ShareRequest> {
    let share = addresses.iter().fold(Share::new(), |share, address| {
        match Share::from_argument(address, Path::new("")) {
            Ok(opened) => share.merged(opened),
            Err(ShareArgumentError::NotAShare(_)) => {
                tracing::warn!("a concierge:// link that isn't concierge://share was opened");
                share
            }
            Err(ShareArgumentError::UnusableFile(_)) => {
                tracing::warn!("a file that isn't on this machine was opened");
                share
            }
        }
    });
    (!share.is_empty()).then_some(ShareRequest {
        share,
        target: ShareTarget::Picker,
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use concierge_core::MAX_SHARED_FILES;

    use super::*;

    /// The Share that opening `addresses` makes.
    fn opened(addresses: &[&str]) -> Option<Share> {
        let addresses: Vec<String> = addresses
            .iter()
            .map(|&address| address.to_owned())
            .collect();
        share(&addresses).map(|request| {
            assert_eq!(request.target, ShareTarget::Picker);
            request.share
        })
    }

    #[test]
    fn opened_files_are_shared_by_their_paths() {
        let share = opened(&["file:///tmp/note%20e%CC%81%201.txt", "file:///tmp/folder/"]).unwrap();

        assert_eq!(
            share.files(),
            [
                PathBuf::from("/tmp/note e\u{301} 1.txt"),
                PathBuf::from("/tmp/folder/")
            ]
        );
        assert_eq!(share.text(), "");
    }

    #[test]
    fn past_the_limit_opened_files_are_counted_as_left_out() {
        let files: Vec<String> = (0..MAX_SHARED_FILES + 5)
            .map(|number| format!("file:///tmp/{number}.txt"))
            .collect();

        let share = share(&files).unwrap().share;

        assert_eq!(share.files().len(), MAX_SHARED_FILES);
        assert_eq!(share.left_out().files, 5);
    }

    #[test]
    fn a_share_link_brings_its_text_link_and_title_but_no_file_and_no_task() {
        let share = opened(&[concat!(
            "concierge://share?text=a%2Bb+c&url=https%3A%2F%2Fexample.com&title=T",
            "&file=%2Fetc%2Fhosts&task=0190f0e2-6c1e-7b1a-9f00-000000000001",
        )])
        .unwrap();

        assert_eq!(share.text(), "a+b c");
        assert_eq!(share.links(), ["https://example.com"]);
        assert_eq!(share.title(), Some("T"));
        assert_eq!(share.files(), Vec::<PathBuf>::new());
    }

    #[test]
    fn files_and_a_share_link_opened_together_are_one_share() {
        let share = opened(&["file:///tmp/a.png", "concierge://share?text=caption"]).unwrap();

        assert_eq!(share.files(), [PathBuf::from("/tmp/a.png")]);
        assert_eq!(share.text(), "caption");
    }

    #[test]
    fn what_cant_be_shared_shares_nothing_and_keeps_the_rest() {
        for address in [
            "concierge://settings",
            "concierge://share",
            "file://elsewhere/tmp/a.txt",
            "tmp/a.txt",
            "",
        ] {
            assert_eq!(opened(&[address]), None, "{address}");
        }
        let share = opened(&["concierge://settings", "file:///tmp/a.txt"]).unwrap();
        assert_eq!(share.files(), [PathBuf::from("/tmp/a.txt")]);
    }

    #[tokio::test]
    async fn what_is_opened_before_the_app_has_started_waits_for_it() {
        let (mut open, mut opened) = channel();
        open(vec!["concierge://settings".to_owned()]);
        open(vec!["file:///tmp/first.txt".to_owned()]);
        open(vec!["concierge://share?text=second".to_owned()]);

        let waiting = opened.waiting();
        assert_eq!(waiting.len(), 2);
        assert!(waiting.iter().all(|share| share.source == Source::Opened));
        assert_eq!(opened.waiting(), Vec::new());

        open(vec!["concierge://share?text=later".to_owned()]);
        let UiCommand::Share(later) = opened.next().await.unwrap().command else {
            panic!("a Share arrives");
        };
        assert_eq!(later.share.text(), "later");
    }
}
