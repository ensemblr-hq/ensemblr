//! The Attachments a composer holds for its next message, as plain data:
//! which files it keeps and which it turns away, and what Ctrl+V (⌘V on
//! macOS) should ask of the clipboard before the text field pastes.
//!
//! The Main window's composer and the Quick panel both keep theirs here.

use std::path::PathBuf;

use ensemblr_lang::Msg;

use crate::words::{msg, tr_with};

/// The most Attachments one message takes; the daemon refuses more.
pub(crate) const MAX_ATTACHMENTS: usize = 20;

/// What the user hears when they drop a directory on the composer.
pub(crate) const NO_FOLDERS: Msg = msg("composer-attachments-no-folders");

/// The same for the Quick panel, which has no button that attaches a Folder.
pub(crate) const NO_FOLDERS_QUICK: Msg = msg("composer-attachments-no-folders-quick");

/// The files waiting to go with the next message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Attachments {
    files: Vec<PathBuf>,
    /// The Attachments of the message on its way, which leave the composer
    /// once it is in the history. Ones added meanwhile stay for the next.
    in_flight: Vec<PathBuf>,
    /// Why an Attachment was turned away, until the next change to them.
    problem: Option<String>,
}

impl Attachments {
    pub(crate) fn files(&self) -> &[PathBuf] {
        &self.files
    }

    pub(crate) fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// Adds the files of `paths`, each with whether it is a directory: each
    /// once, no directories, and no more than the daemon takes. A file
    /// already attached is passed over, so it never counts against the limit.
    /// A directory is turned away with `no_folders`, which names what that
    /// surface offers instead.
    pub(crate) fn add(&mut self, paths: Vec<(bool, PathBuf)>, no_folders: Msg) {
        self.problem = None;
        for (is_dir, path) in paths {
            if is_dir {
                self.problem = Some(no_folders.get().to_owned());
            } else if !self.files.contains(&path) {
                if self.files.len() >= MAX_ATTACHMENTS {
                    self.problem = Some(tr_with(
                        "composer-attachments-too-many",
                        &[("max", MAX_ATTACHMENTS.into())],
                    ));
                    break;
                }
                self.files.push(path);
            }
        }
    }

    /// Says why something the user tried to attach didn't make it.
    pub(crate) fn refuse(&mut self, problem: String) {
        self.problem = Some(problem);
    }

    /// Takes Attachment `index` off the next message. One the message on
    /// its way carries no longer leaves with it, so the same file added
    /// again stays for the next. Returns whether there was one to take.
    pub(crate) fn remove(&mut self, index: usize) -> bool {
        if index >= self.files.len() {
            return false;
        }
        let removed = self.files.remove(index);
        self.in_flight.retain(|path| *path != removed);
        self.problem = None;
        true
    }

    /// The message carrying `sent` went to the daemon.
    pub(crate) fn on_its_way(&mut self, sent: Vec<PathBuf>) {
        self.in_flight = sent;
    }

    /// The Attachments that stay once the message on its way is in the
    /// history: the ones added since it went.
    pub(crate) fn staying(&self) -> Vec<PathBuf> {
        self.files
            .iter()
            .filter(|path| !self.in_flight.contains(path))
            .cloned()
            .collect()
    }

    /// The message on its way is in the history: its Attachments leave,
    /// and ones added since stay for the next.
    pub(crate) fn sent(&mut self) {
        let sent = std::mem::take(&mut self.in_flight);
        self.files.retain(|path| !sent.contains(path));
        self.problem = None;
    }
}

/// Whether Ctrl+V (⌘V on macOS) should ask the clipboard for copied files
/// before the text field pastes `text`, the clipboard's text as GPUI reads it.
///
/// A file manager puts the files it copies on the clipboard as a list of
/// URIs, which GPUI doesn't read, and as their paths or URIs in plain text,
/// which it does. So only text made of nothing but absolute paths and
/// `file:` URIs can stand for copied files, and no text at all can too: a
/// clipboard may hold the list alone. Any other text pastes at once.
pub(crate) fn may_hold_files(text: Option<&str>) -> bool {
    let Some(text) = text else {
        return true;
    };
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .peekable();
    lines.peek().is_some() && lines.all(|line| line.starts_with('/') || line.starts_with("file:"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns `names` as the files a composer is handed, none a directory.
    fn files(names: &[&str]) -> Vec<(bool, PathBuf)> {
        names
            .iter()
            .map(|name| (false, PathBuf::from(name)))
            .collect()
    }

    #[test]
    fn past_the_daemons_limit_the_rest_are_turned_away() {
        let mut attachments = Attachments::default();
        let names: Vec<String> = (0..=MAX_ATTACHMENTS)
            .map(|n| format!("/home/me/{n}.txt"))
            .collect();

        attachments.add(
            names
                .iter()
                .map(|name| (false, PathBuf::from(name)))
                .collect(),
            NO_FOLDERS,
        );

        assert_eq!(attachments.files().len(), MAX_ATTACHMENTS);
        assert_eq!(
            attachments.problem(),
            Some("A message takes at most 20 Attachments.")
        );
    }

    #[test]
    fn an_attached_file_added_again_at_the_limit_turns_nothing_away() {
        let mut attachments = Attachments::default();
        let names: Vec<String> = (0..MAX_ATTACHMENTS)
            .map(|n| format!("/home/me/{n}.txt"))
            .collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        attachments.add(files(&names), NO_FOLDERS);

        attachments.add(files(&["/home/me/0.txt"]), NO_FOLDERS);

        assert_eq!(attachments.files().len(), MAX_ATTACHMENTS);
        assert_eq!(attachments.problem(), None);
    }

    #[test]
    fn a_change_to_them_clears_the_last_problem() {
        let mut attachments = Attachments::default();
        attachments.refuse("Couldn't keep the pasted picture.".to_owned());

        attachments.add(files(&["/home/me/a.txt"]), NO_FOLDERS);

        assert_eq!(attachments.problem(), None);
    }

    #[test]
    fn only_the_attachments_that_went_leave_once_the_message_is_sent() {
        let mut attachments = Attachments::default();
        attachments.add(files(&["/home/me/a.txt"]), NO_FOLDERS);
        attachments.on_its_way(attachments.files().to_vec());
        attachments.add(files(&["/home/me/b.txt"]), NO_FOLDERS);
        assert_eq!(attachments.staying(), [PathBuf::from("/home/me/b.txt")]);

        attachments.sent();

        assert_eq!(attachments.files(), [PathBuf::from("/home/me/b.txt")]);
    }

    #[test]
    fn one_taken_off_and_added_again_while_its_message_goes_stays() {
        let mut attachments = Attachments::default();
        attachments.add(files(&["/home/me/a.txt"]), NO_FOLDERS);
        attachments.on_its_way(attachments.files().to_vec());

        assert!(attachments.remove(0));
        attachments.add(files(&["/home/me/a.txt"]), NO_FOLDERS);
        attachments.sent();

        assert_eq!(attachments.files(), [PathBuf::from("/home/me/a.txt")]);
        assert!(!attachments.remove(5));
    }

    #[test]
    fn only_paths_and_file_uris_or_nothing_may_be_copied_files() {
        let cases = [
            (None, true),
            (Some("/home/me/report.pdf"), true),
            (Some("/home/me/report.pdf\r\n/home/me/notes.md\n"), true),
            (Some("file:///home/me/My%20Notes.md"), true),
            (Some(""), false),
            (Some("  \n"), false),
            (Some("see /home/me/report.pdf"), false),
            (Some("/home/me/report.pdf\nand this"), false),
            (Some("https://example.com/a.pdf"), false),
        ];
        for (contents, expected) in cases {
            assert_eq!(may_hold_files(contents), expected, "{contents:?}");
        }
    }
}
