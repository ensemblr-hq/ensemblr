//! Attaching (phase 8 departure 8; the plan's §3.6): each attachment goes
//! into the field as a token, or into the tray as stored text, the moment
//! it is asked for, marked as storing; the daemon's store answers with the
//! attachment, or the token goes and the strip says why. A pasted picture
//! goes to the daemon as a temporary file it removes, never in a frame.

use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::ops::Range;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use ensemblr_client::{AttachmentSource, FileMatch, SavedSummary};
use ensemblr_core::attachment::{self, AttachmentKind};
use ensemblr_ui::parts::{extension, file_name};
use gpui::{Context, Image, SharedString};
use gpui_component::input::InlineToken;

use super::{ComposerEvent, ComposerState, TrayItem};
use crate::model::agent::files::outside_folder;
use crate::model::chat::composer::{Reference, token_text};
use crate::state::agent::files::offer_link;
use crate::state::review::ToChat;
use crate::strings::chat::composer as words;
use crate::strings::failures;

/// Numbers the pictures pasted in this run, for their temporary files.
static PASTED: AtomicU32 = AtomicU32::new(0);

/// Where an attachment on its way goes once stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Goes {
    /// A token in the field.
    Field,
    /// The tray.
    Tray,
}

impl ComposerState {
    /// Attaches `paths`, dropped or picked, each a token at the caret. The
    /// daemon references a path of the worktree and copies one from outside.
    pub(crate) fn attach_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<'_, Self>) {
        for path in paths {
            let name = file_name(&path);
            let id = self.token(None, &name, cx);
            let source = AttachmentSource::External {
                path,
                remove_after: false,
            };
            self.store(id, Goes::Field, source, cx);
        }
    }

    /// Attaches `found`, picked in the `@` popup, in place of `range`, the
    /// query.
    pub(super) fn attach_found(
        &mut self,
        found: FileMatch,
        range: Range<usize>,
        cx: &mut Context<'_, Self>,
    ) {
        let name = file_name(&found.path);
        let id = self.token(Some(range), &name, cx);
        let source = AttachmentSource::Workspace { path: found.path };
        self.store(id, Goes::Field, source, cx);
    }

    /// Attaches `reference`, picked in the `#` popup, in place of `range`,
    /// the query: a link to its page, which nothing stores, so its token is
    /// attached at once.
    pub(super) fn attach_reference(
        &mut self,
        reference: &Reference,
        range: Range<usize>,
        cx: &mut Context<'_, Self>,
    ) {
        let attachment = reference.attachment();
        let id = self.next_id();
        let token = InlineToken::new(id.clone(), token_text(&attachment.name));
        self.attached.insert(id, Some(attachment));
        cx.emit(ComposerEvent::Token {
            range: Some(range),
            token,
        });
    }

    /// Attaches a saved Session summary, a file of the Workspace's under
    /// `.context/summaries/`, as a token at the caret named after its
    /// title; nothing while it is in the field or on its way there, so a
    /// double click attaches it once.
    pub(crate) fn attach_summary(&mut self, summary: &SavedSummary, cx: &mut Context<'_, Self>) {
        if self.attached_paths(cx).contains(&summary.path) {
            return;
        }
        let id = self.token(None, &summary.title, cx);
        self.summaries_storing
            .insert(id.clone(), summary.path.clone());
        let source = AttachmentSource::Workspace {
            path: summary.path.clone(),
        };
        self.store(id, Goes::Field, source, cx);
    }

    /// Puts `text` in the tray as stored text of `kind` named `name`: a long
    /// paste, or a document review sends.
    pub(crate) fn attach_text(
        &mut self,
        text: String,
        kind: AttachmentKind,
        name: String,
        cx: &mut Context<'_, Self>,
    ) {
        let id = self.next_id();
        self.tray.push(TrayItem {
            id: id.clone(),
            name: name.clone().into(),
            preview: attachment::preview(&text).into(),
            attachment: None,
        });
        cx.notify();
        let source = AttachmentSource::Text { text, kind, name };
        self.store(id, Goes::Tray, source, cx);
    }

    /// Attaches a pasted picture: written to a temporary file off the UI
    /// thread, which the daemon stores and removes. Its chip shows the
    /// file's name, the one the store keeps and its preview tab shows.
    pub(crate) fn attach_picture(&mut self, image: Image, cx: &mut Context<'_, Self>) {
        let file = std::env::temp_dir().join(format!(
            "ensemblr-paste-{}-{}.{}",
            std::process::id(),
            PASTED.fetch_add(1, Ordering::Relaxed),
            extension(image.format)
        ));
        let id = self.token(None, &file_name(&file), cx);
        let written = cx
            .background_executor()
            .spawn(async move { write_private(&file, &image.bytes).map(|()| file) });
        let task = cx.spawn(async move |this, cx| {
            let written = written.await;
            let _closed = this.update(cx, |this, cx| match written {
                Ok(path) => {
                    let source = AttachmentSource::External {
                        path,
                        remove_after: true,
                    };
                    this.store(id, Goes::Field, source, cx);
                }
                Err(error) => {
                    tracing::warn!(%error, "couldn't keep a pasted picture");
                    this.failed(&id, Goes::Field, words::PICTURE_UNKEPT.into(), cx);
                }
            });
        });
        self.storing.push(task);
    }

    /// Takes what review's Add to chat sends (`ToChat`): documents into
    /// the tray, paths as tokens.
    pub(crate) fn attach_review(&mut self, sent: ToChat, cx: &mut Context<'_, Self>) {
        match sent {
            ToChat::Documents {
                workspace,
                documents,
            } if workspace == self.workspace => {
                for document in documents {
                    // shortcut: tells a diff from threads by its file name;
                    // let `ToChat` say which once phase 10 settles it.
                    let kind = if document.file_name.contains("diff") {
                        AttachmentKind::Diff
                    } else {
                        AttachmentKind::ReviewThreads
                    };
                    self.attach_text(document.markdown, kind, document.file_name, cx);
                }
            }
            ToChat::Paths { workspace, paths } if workspace == self.workspace => {
                for path in paths {
                    let path = PathBuf::from(path.as_str());
                    let id = self.token(None, &file_name(&path), cx);
                    self.store(id, Goes::Field, AttachmentSource::Workspace { path }, cx);
                }
            }
            ToChat::Documents { .. } | ToChat::Paths { .. } => {}
        }
    }

    /// A token named `name` over `range`, or at the caret, marked as
    /// storing; its id.
    fn token(
        &mut self,
        range: Option<Range<usize>>,
        name: &str,
        cx: &mut Context<'_, Self>,
    ) -> SharedString {
        let id = self.next_id();
        self.attached.insert(id.clone(), None);
        let token = InlineToken::new(id.clone(), token_text(name));
        cx.emit(ComposerEvent::Token { range, token });
        id
    }

    /// Asks the daemon to store `source` for the token or tray item `id`.
    fn store(
        &mut self,
        id: SharedString,
        into: Goes,
        source: AttachmentSource,
        cx: &mut Context<'_, Self>,
    ) {
        let app = self.app.read(cx);
        let (Some(client), Some(io)) = (app.client().cloned(), app.io().cloned()) else {
            self.failed(&id, into, words::NOT_CONNECTED.into(), cx);
            return;
        };
        let workspace = self.workspace;
        let stored = io.run(async move { client.store_attachment(workspace, source).await });
        let task = cx.spawn(async move |this, cx| {
            let stored = stored.await;
            let _closed = this.update(cx, |this, cx| match stored {
                Some(Ok(attachment)) => {
                    match into {
                        Goes::Field => {
                            this.summaries_storing.remove(&id);
                            this.attached.insert(id, Some(attachment));
                        }
                        Goes::Tray => {
                            if let Some(item) = this.tray.iter_mut().find(|item| item.id == id) {
                                item.name = attachment.name.clone().into();
                                item.preview =
                                    attachment.preview.clone().unwrap_or_default().into();
                                item.attachment = Some(attachment);
                            }
                            this.save_tray(cx);
                        }
                    }
                    cx.emit(ComposerEvent::Stored);
                    cx.notify();
                }
                Some(Err(error)) => {
                    if let Some(folder) = outside_folder(&error).map(Path::to_path_buf) {
                        // Deferred: offering re-enters this composer's update.
                        let composer = cx.entity();
                        cx.defer(move |cx| offer_link(&composer, folder, cx));
                    }
                    this.failed(&id, into, failures::of(&error).into(), cx);
                }
                None => this.failed(&id, into, words::NOT_CONNECTED.into(), cx),
            });
        });
        self.storing.retain(|task| !task.is_ready());
        self.storing.push(task);
    }

    /// The token or tray item `id` couldn't be stored: it goes, and the
    /// strip says `why`.
    fn failed(
        &mut self,
        id: &SharedString,
        into: Goes,
        why: SharedString,
        cx: &mut Context<'_, Self>,
    ) {
        match into {
            Goes::Field => {
                self.attached.remove(id);
                self.summaries_storing.remove(id);
                cx.emit(ComposerEvent::Untoken(id.clone()));
            }
            Goes::Tray => self.tray.retain(|item| item.id != *id),
        }
        self.say(why, cx);
    }
}

/// Writes a pasted picture's `bytes` to `path` as a new file only its user
/// can read. The temporary directory may be shared with other users, so a
/// file or a link already at `path` is refused rather than followed.
fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes).inspect_err(|_| {
        let _gone = fs::remove_file(path);
    })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "ensemblr-attach-test-{}-{name}",
            std::process::id()
        ));
        let _fresh = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        directory
    }

    #[test]
    fn a_pasted_picture_is_written_readable_by_its_user_alone() {
        let directory = scratch("mode");
        let path = directory.join("pasted.png");
        write_private(&path, b"png bytes").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"png bytes");
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_pasted_picture_never_overwrites_or_follows_what_is_there() {
        let directory = scratch("existing");
        let target = directory.join("target");
        fs::write(&target, b"theirs").unwrap();
        let link = directory.join("pasted.png");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let refused = write_private(&link, b"png bytes").unwrap_err();
        assert_eq!(refused.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&target).unwrap(), b"theirs");
        fs::remove_dir_all(directory).unwrap();
    }
}
