//! Attaching (phase 8 departure 8; the plan's §3.6): each attachment goes
//! into the field as a token, or into the tray as stored text, the moment
//! it is asked for, marked as storing; the daemon's store answers with the
//! attachment, or the token goes and the strip says why. A pasted picture
//! goes to the daemon as a temporary file it removes, never in a frame.

use std::fs::{self, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::ops::Range;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

use ensemblr_client::{
    AttachmentSource, Client, ClientError, Failure, FileMatch, SavedSummary, UploadFailure,
};
use ensemblr_core::WorkspaceId;
use ensemblr_core::attachment::{self, Attachment, AttachmentKind};
use ensemblr_core::message::Message;
use ensemblr_host::files::create_private;
use ensemblr_ui::parts::file_name;
use gpui::{App, Context, Entity, Image, SharedString};
use gpui_component::input::InlineToken;

use super::{ComposerEvent, ComposerState, TrayItem};
use crate::model::agent::files::outside_folder;
use crate::model::chat::composer::token_text;
use crate::model::chat::{Storing, TabKey};
use crate::state::agent::files::offer_link;
use crate::state::agent::modes::composer_of;
use crate::state::app::AppState;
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

    /// Attaches the file or folder at `path` as a token at the caret, as the
    /// chats of this composer's Workspace name it: relative to its worktree,
    /// or absolute for one outside it on the Machine that holds the
    /// Workspace, which its daemon reads itself. `cx` stores it.
    pub(crate) fn attach_held(&mut self, path: PathBuf, cx: &mut Context<'_, Self>) {
        let id = self.token(None, &file_name(&path), cx);
        self.store_sourced(id, Goes::Field, Sourced::held(path), cx);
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

    /// Attaches `attachment` in place of `range`, the query: an issue or a
    /// pull request picked in the `#` popup, or a Session picked in the `@`
    /// one, which nothing stores, so its token is attached at once.
    pub(super) fn attach_ready(
        &mut self,
        attachment: Attachment,
        range: Range<usize>,
        cx: &mut Context<'_, Self>,
    ) {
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

    /// Attaches the pasted picture `image`: written to a temporary file off
    /// the UI thread, in the store's own task, which outlives this composer,
    /// and the daemon stores and removes it. For a Workspace on another
    /// computer there is no temporary file: the bytes go straight there. Its
    /// chip shows the file's name, the one the store keeps and its preview
    /// tab shows.
    pub(crate) fn attach_picture(&mut self, image: Image, cx: &mut Context<'_, Self>) {
        if self.is_remote(cx) {
            let name = format!("pasted.{}", image.format.extension());
            let id = self.token(None, &name, cx);
            let source = Sourced::Bytes {
                name,
                bytes: image.bytes.clone(),
            };
            self.store_sourced(id, Goes::Field, source, cx);
            return;
        }
        let file = std::env::temp_dir().join(format!(
            "ensemblr-paste-{}-{}.{}",
            std::process::id(),
            PASTED.fetch_add(1, Ordering::Relaxed),
            image.format.extension()
        ));
        let id = self.token(None, &file_name(&file), cx);
        let source = Sourced::Picture {
            path: file,
            bytes: image.bytes,
        };
        self.store_sourced(id, Goes::Field, source, cx);
    }

    /// Takes `sent`, what review's Add to chat sends (`ToChat`): documents into
    /// the tray, paths as tokens. `cx` stores them.
    pub(crate) fn attach_review(&mut self, sent: ToChat, cx: &mut Context<'_, Self>) {
        match sent {
            ToChat::Documents {
                workspace,
                documents,
            } if workspace == self.workspace => {
                for document in documents {
                    // shortcut: tells a diff from threads by the daemon's `diff-` file name; let `ToChat` say which.
                    let kind = if document.file_name.starts_with("diff-") {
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
        self.store_sourced(id, into, Sourced::Source(source), cx);
    }

    /// Whether this composer's Workspace is held by an Environment on
    /// another Machine, whose daemon can't read this one's disk.
    fn is_remote(&self, cx: &Context<'_, Self>) -> bool {
        let app = self.app.read(cx);
        app.client_of(app.key(self.workspace))
            .is_some_and(|client| client.socket().is_none())
    }

    /// Asks the daemon to store `source` for the token or tray item `id`, where
    /// `into` says it goes; refused while the Workspace moves to another
    /// Environment. When this composer is gone by then, what was stored,
    /// or why nothing was and the text pasted, goes on to the tab: the task is
    /// detached, as an attachment on its way outlives its composer (a tab switch
    /// builds a new one). Until the answer the tab counts it as unsent. The
    /// user asked, so an automatic draft tab is theirs from now, whatever
    /// becomes of it. `cx` runs it.
    fn store_sourced(
        &mut self,
        id: SharedString,
        into: Goes,
        source: Sourced,
        cx: &mut Context<'_, Self>,
    ) {
        self.claim(cx);
        let pasted = source.pasted();
        let app = self.app.read(cx);
        let client = app.client_of(app.key(self.workspace)).cloned();
        let (Some(client), Some(io)) = (client, app.io().cloned()) else {
            self.failed(&id, into, pasted, words::NOT_CONNECTED.into(), cx);
            return;
        };
        let workspace = self.workspace;
        let state = self.app.clone();
        if !state.update(cx, |app, cx| app.admit_store(workspace, cx)) {
            self.failed(&id, into, pasted, words::SWITCHING.into(), cx);
            return;
        }
        let (tab, unwanted) = (self.tab, Rc::clone(&self.unwanted));
        let asked = state.read(cx).chat().discards(tab);
        let storing = Storing {
            tab,
            asked,
            id: id.clone(),
            unwanted: Rc::clone(&unwanted),
        };
        state.update(cx, |app, _| app.chat_mut().storing.push(storing));
        let stored = io.run(async move { send(&client, workspace, source).await });
        cx.spawn(async move |this, cx| {
            let stored = stored.await;
            let kept = match &stored {
                Some(Ok(attachment)) => Ok(attachment.clone()),
                Some(Err(error)) => Err(why_unsent(error)),
                None => Err(words::NOT_CONNECTED.into()),
            };
            let settled = this.update(cx, |this, cx| {
                this.settle(id.clone(), into, stored, pasted.clone(), cx);
            });
            if settled.is_err() && !unwanted.borrow().contains(&id) {
                cx.update(|cx| deliver(&state, (tab, asked), kept, pasted, cx));
            }
            cx.update(|cx| {
                state.update(cx, |app, cx| {
                    app.chat_mut().store_answered(&id, &unwanted);
                    app.store_ended(workspace, cx);
                });
            });
        })
        .detach();
    }

    /// Takes back `message`, which a composer since gone couldn't store for
    /// `why`, or which it asked for to edit: into the field, unless it is
    /// blank, and the strip says why, if there is something to say. A send of
    /// this composer's own stays on its way. `cx` is the composer's.
    pub(crate) fn restore_unstored(
        &mut self,
        message: Message,
        why: String,
        cx: &mut Context<'_, Self>,
    ) {
        if !message.is_blank() {
            cx.emit(ComposerEvent::GiveBack(message));
        }
        self.refusal = None;
        self.problem = (!why.is_empty()).then(|| why.into());
        cx.notify();
    }

    /// Takes the daemon's answer `stored` for the token or tray item `id`,
    /// which went `into` its place: the stored attachment, or why there is none
    /// and `pasted`, the text it was to store.
    /// The offer to link an outside folder is deferred past this update, which
    /// it re-enters.
    /// `cx` is the composer's.
    fn settle(
        &mut self,
        id: SharedString,
        into: Goes,
        stored: Option<Result<Attachment, Unsent>>,
        pasted: Option<String>,
        cx: &mut Context<'_, Self>,
    ) {
        match stored {
            Some(Ok(attachment)) => {
                match into {
                    Goes::Field => {
                        self.summaries_storing.remove(&id);
                        self.attached.insert(id, Some(attachment));
                    }
                    Goes::Tray => {
                        if let Some(item) = self.tray.iter_mut().find(|item| item.id == id) {
                            item.name = attachment.name.clone().into();
                            item.preview = attachment.preview.clone().unwrap_or_default().into();
                            item.attachment = Some(attachment);
                        }
                        self.save_tray(cx);
                    }
                }
                cx.emit(ComposerEvent::Stored);
                cx.notify();
            }
            Some(Err(error)) => {
                if let Unsent::Client(client) = &error
                    && let Some(folder) = outside_folder(client).map(Path::to_path_buf)
                {
                    let composer = cx.entity();
                    cx.defer(move |cx| offer_link(&composer, folder, cx));
                }
                self.failed(&id, into, pasted, why_unsent(&error), cx);
            }
            None => self.failed(&id, into, pasted, words::NOT_CONNECTED.into(), cx),
        }
    }

    /// The token or tray item `id`, which went `into` its place, couldn't be
    /// stored: it goes, and the strip says `why`. `pasted`, the text it was to
    /// store, goes into the field instead, unless the user took the item out.
    /// `cx` is the composer's.
    fn failed(
        &mut self,
        id: &SharedString,
        into: Goes,
        pasted: Option<String>,
        why: SharedString,
        cx: &mut Context<'_, Self>,
    ) {
        match into {
            Goes::Field => {
                self.attached.remove(id);
                self.summaries_storing.remove(id);
                cx.emit(ComposerEvent::Untoken(id.clone()));
            }
            Goes::Tray => {
                let shown = self.tray.len();
                self.tray.retain(|item| item.id != *id);
                if let Some(text) = pasted.filter(|_| self.tray.len() < shown) {
                    cx.emit(ComposerEvent::GiveBack(Message::text(text)));
                }
            }
        }
        self.say(why, cx);
    }
}

/// Takes a store's answer, `kept`, to `tab` once the composer that asked is
/// gone: the stored attachment, or why there is none, which keeps `pasted`,
/// the text it was to store, for the tab's next composer. Nothing when the tab
/// was discarded since `asked`, its count at the time. `cx` updates `app`.
fn deliver(
    app: &Entity<AppState>,
    (tab, asked): (TabKey, u32),
    kept: Result<Attachment, SharedString>,
    pasted: Option<String>,
    cx: &mut App,
) {
    if app.read(cx).chat().discards(tab) != asked {
        return;
    }
    match kept {
        Ok(attachment) => hand_over(app, tab, attachment, cx),
        Err(why) => {
            let typed = Message::text(pasted.unwrap_or_default());
            app.update(cx, |app, cx| {
                app.chat_mut().keep_unstored(tab, typed, why.into());
                cx.notify();
            });
        }
    }
}

/// Gives the stored `attachment` of a composer that is gone to the current
/// composer of `tab`'s holder, or to its draft's tray, made when the tab has
/// none yet. Nothing when the tab itself is gone. `cx` updates `app`.
fn hand_over(app: &Entity<AppState>, tab: TabKey, attachment: Attachment, cx: &mut App) {
    let holder = app.read(cx).chat().holder(tab);
    if let Some(composer) = composer_of(holder, cx) {
        composer.update(cx, |composer, cx| composer.adopt_stored(attachment, cx));
        return;
    }
    app.update(cx, |app, _| {
        let open = match holder {
            TabKey::Draft(number) => app
                .chat()
                .workspaces
                .values()
                .any(|tabs| tabs.drafts.contains(&number)),
            TabKey::Session(session) => app.store().sessions.contains_key(&session),
        };
        let drafts = &mut app.chat_mut().drafts;
        if open || holder != tab || drafts.contains_key(&holder) {
            let tray = &mut drafts.entry(holder).or_default().message.tray;
            if !tray.contains(&attachment) {
                tray.push(attachment);
            }
        }
    });
}

/// What a composer has to store: a source for the daemon, or bytes the
/// app holds that an Environment on another Machine gets by upload.
enum Sourced {
    Source(AttachmentSource),
    /// A file outside the worktree on the Machine that holds the Workspace,
    /// absolute: never read here, even when that is another Machine.
    Held(PathBuf),
    Bytes {
        name: String,
        bytes: Vec<u8>,
    },
    /// A pasted picture, written to `path` first for the daemon to store
    /// and remove.
    Picture {
        path: PathBuf,
        bytes: Vec<u8>,
    },
}

impl Sourced {
    /// The file at `path` as the Workspace's Machine holds it: one of the
    /// worktree when relative, else one outside it.
    fn held(path: PathBuf) -> Self {
        if path.is_absolute() {
            Self::Held(path)
        } else {
            Self::Source(AttachmentSource::Workspace { path })
        }
    }

    /// The text the user pasted or took from a terminal, when that is what is
    /// stored: what the field gets back when it can't be. Review's documents
    /// stay in review.
    fn pasted(&self) -> Option<String> {
        match self {
            Self::Source(AttachmentSource::Text {
                text,
                kind: AttachmentKind::Text | AttachmentKind::TerminalSelection,
                ..
            }) => Some(text.clone()),
            _ => None,
        }
    }
}

/// Why nothing was stored.
#[derive(Debug)]
enum Unsent {
    /// The daemon refused or couldn't be reached.
    Client(ClientError),
    /// A file of this computer couldn't be read; `true` when it is a folder.
    Unreadable(bool),
    /// A pasted picture couldn't be written for the daemon.
    Unkept,
}

impl From<ClientError> for Unsent {
    fn from(error: ClientError) -> Self {
        Self::Client(error)
    }
}

/// What the strip says of `error`, why nothing was stored.
fn why_unsent(error: &Unsent) -> SharedString {
    match error {
        Unsent::Unkept => words::PICTURE_UNKEPT.into(),
        Unsent::Unreadable(true) => words::FOLDER_REMOTE.into(),
        Unsent::Unreadable(false) => words::UNREADABLE.into(),
        Unsent::Client(error) => failures::of(error).into(),
    }
}

/// Stores `source` for `workspace`'s composer through `client`. On an
/// Environment on another Machine a file of this computer is read here and
/// uploaded, and attached as `Uploaded`; on the own one `External` goes as it
/// is, and so does a file the Workspace's Machine holds on either. Returns the
/// attachment.
///
/// # Errors
///
/// `Unreadable` for a file of this computer that can't be read, `Unkept` for a
/// pasted picture that can't be written, `Client` when the daemon refuses it or
/// can't be reached.
async fn send(
    client: &Client,
    workspace: WorkspaceId,
    source: Sourced,
) -> Result<Attachment, Unsent> {
    let remote = client.socket().is_none();
    let source = match source {
        Sourced::Source(AttachmentSource::External { path, remove_after }) if remote => {
            let bytes = read_file(&path, remove_after)?;
            let name = file_name(&path);
            let upload = client.upload(workspace, &name, &bytes).await?;
            AttachmentSource::Uploaded { upload, name }
        }
        Sourced::Source(source) => source,
        Sourced::Held(path) => AttachmentSource::External {
            path,
            remove_after: false,
        },
        Sourced::Bytes { name, bytes } => {
            let upload = client.upload(workspace, &name, &bytes).await?;
            AttachmentSource::Uploaded { upload, name }
        }
        Sourced::Picture { path, bytes } => {
            write_private(&path, &bytes).map_err(|error| {
                tracing::warn!(%error, "couldn't keep a pasted picture");
                Unsent::Unkept
            })?;
            AttachmentSource::External {
                path,
                remove_after: true,
            }
        }
    };
    Ok(client.store_attachment(workspace, source).await?)
}

/// A file's bytes, removing it after when `remove`; a folder is refused.
fn read_file(path: &Path, remove: bool) -> Result<Vec<u8>, Unsent> {
    read_capped(path, remove, attachment::STORE_MAX)
}

/// [`read_file`] refusing a file over `max` bytes, as the daemon's store
/// would, before the rest of it is read.
fn read_capped(path: &Path, remove: bool, max: u64) -> Result<Vec<u8>, Unsent> {
    let read = read_within(path, max);
    if remove {
        let _gone = fs::remove_file(path);
    }
    read
}

/// The platform's `O_NONBLOCK`, which std doesn't name: a regular file
/// reads as ever under it.
#[cfg(target_os = "linux")]
const NONBLOCK: i32 = 0o4000;
#[cfg(target_os = "macos")]
const NONBLOCK: i32 = 0x0004;

/// Reads at most `max` bytes of the regular file at `path`.
fn read_within(path: &Path, max: u64) -> Result<Vec<u8>, Unsent> {
    let unreadable = |error: io::Error| {
        tracing::warn!(%error, "couldn't read a file to upload");
        Unsent::Unreadable(false)
    };
    // Non-blocking, so a FIFO with no writer can't hang the open, and judged
    // by the descriptor, which can't be swapped after the check, as the
    // daemon's store does.
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(NONBLOCK)
        .open(path)
        .map_err(unreadable)?;
    let kind = file.metadata().map_err(unreadable)?;
    if kind.is_dir() {
        return Err(Unsent::Unreadable(true));
    }
    if !kind.is_file() {
        return Err(Unsent::Unreadable(false));
    }
    let mut bytes = Vec::new();
    file.take(max.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    if bytes.len() as u64 > max {
        return Err(Unsent::Client(ClientError::Daemon(Failure::Upload(
            UploadFailure::TooLarge { max },
        ))));
    }
    Ok(bytes)
}

/// Writes a pasted picture's `bytes` to `path` as a new file only its user
/// can read. The temporary directory may be shared with other users, so a
/// file or a link already at `path` is refused rather than followed.
fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = create_private(path)?;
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

    #[test]
    fn a_file_to_upload_is_read_and_a_folder_is_refused() {
        let directory = scratch("upload");
        let file = directory.join("a.txt");
        fs::write(&file, b"hi").unwrap();
        assert_eq!(read_file(&file, false).unwrap(), b"hi");
        assert!(matches!(
            read_file(&directory, false),
            Err(Unsent::Unreadable(true))
        ));
        assert!(matches!(
            read_file(&directory.join("gone"), false),
            Err(Unsent::Unreadable(false))
        ));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_fifo_with_no_writer_is_refused_without_hanging() {
        let directory = scratch("fifo");
        let fifo = directory.join("pipe");
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap();
        assert!(made.success());
        assert!(matches!(
            read_file(&fifo, false),
            Err(Unsent::Unreadable(false))
        ));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_file_over_the_cap_is_refused_as_too_large() {
        let directory = scratch("cap");
        let file = directory.join("big.bin");
        fs::write(&file, b"12345").unwrap();
        assert_eq!(read_capped(&file, false, 5).unwrap(), b"12345");
        assert!(matches!(
            read_capped(&file, false, 4),
            Err(Unsent::Client(ClientError::Daemon(Failure::Upload(
                UploadFailure::TooLarge { max: 4 }
            ))))
        ));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_pasted_temp_file_is_removed_once_read() {
        let directory = scratch("temp");
        let file = directory.join("p.png");
        fs::write(&file, b"png").unwrap();
        assert_eq!(read_file(&file, true).unwrap(), b"png");
        assert!(!file.exists());
        fs::remove_dir_all(directory).unwrap();
    }

    /// A route that isn't a socket: the client takes it for another Machine.
    struct Elsewhere(ensemblr_client::SocketDial);

    impl ensemblr_client::Dial for Elsewhere {
        fn dial(&self) -> ensemblr_client::Dialing<'_> {
            self.0.dial()
        }

        fn describe(&self) -> String {
            "ssh://elsewhere".to_owned()
        }
    }

    fn answer(request: &serde_json::Value) -> serde_json::Value {
        use serde_json::json;
        match (request["type"].as_str(), request["op"].as_str()) {
            (Some("upload"), Some("start")) => json!({"ok": {
                "type": "upload_started",
                "upload": "0192f0aa-0000-7000-8000-000000000001",
                "chunk": 1024,
            }}),
            (Some("upload"), _) => crate::state::fake_daemon::done(),
            _ => json!({"err": {"code": "unsupported"}}),
        }
    }

    fn run(socket: &Path, source: Sourced) -> Result<Attachment, Unsent> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let route = std::sync::Arc::new(Elsewhere(ensemblr_client::SocketDial {
                socket: socket.to_path_buf(),
            }));
            let client = Client::dial(route, "test").await.unwrap();
            assert!(client.socket().is_none());
            send(
                &client,
                WorkspaceId::from_uuid(uuid::Uuid::from_u128(1)),
                source,
            )
            .await
        })
    }

    #[test]
    fn on_another_machine_a_dropped_file_is_uploaded_and_attached_as_uploaded() {
        use crate::state::fake_daemon::FakeDaemon;
        let directory = scratch("remote");
        let file = directory.join("spec.pdf");
        fs::write(&file, b"pdf bytes").unwrap();
        let fake = FakeDaemon::start(answer);
        let source = Sourced::Source(AttachmentSource::External {
            path: file,
            remove_after: false,
        });
        // The fake can't store it, which doesn't matter: what it was asked does.
        let _stored = run(fake.socket(), source);
        let uploads = fake.requests("upload");
        let ops: Vec<&str> = uploads.iter().filter_map(|r| r["op"].as_str()).collect();
        assert_eq!(ops, ["start", "chunk", "finish"]);
        assert_eq!(uploads[0]["name"], "spec.pdf");
        assert_eq!(uploads[0]["size"], 9);
        let stored = fake.requests("chat_tab");
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0]["source"]["from"], "uploaded");
        assert_eq!(stored[0]["source"]["name"], "spec.pdf");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn on_another_machine_a_file_it_holds_is_named_and_never_uploaded() {
        use crate::state::fake_daemon::FakeDaemon;
        let fake = FakeDaemon::start(answer);
        for path in ["/data/trace.bin", "src/a.rs"] {
            let _stored = run(fake.socket(), Sourced::held(path.into()));
        }
        assert_eq!(fake.requests("upload"), [] as [serde_json::Value; 0]);
        let sources: Vec<_> = fake
            .requests("chat_tab")
            .iter()
            .map(|asked| {
                (
                    asked["source"]["from"].clone(),
                    asked["source"]["path"].clone(),
                )
            })
            .collect();
        assert_eq!(
            sources,
            [
                ("external".into(), "/data/trace.bin".into()),
                ("workspace".into(), "src/a.rs".into()),
            ]
        );
    }

    #[test]
    fn on_another_machine_a_pasted_picture_uploads_its_bytes_with_no_file() {
        use crate::state::fake_daemon::FakeDaemon;
        let fake = FakeDaemon::start(answer);
        let source = Sourced::Bytes {
            name: "pasted.png".to_owned(),
            bytes: b"png".to_vec(),
        };
        let _stored = run(fake.socket(), source);
        assert_eq!(fake.requests("upload").len(), 3);
        assert_eq!(fake.requests("chat_tab")[0]["source"]["from"], "uploaded");
    }
}

#[cfg(test)]
mod recovery_tests;
