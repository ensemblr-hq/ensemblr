//! How a document comes to show something: what the preview names is read
//! (its texts held by content, so one the app holds isn't asked for), a
//! conflict's markers too, and each side is coloured.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_client::{
    BlobPlace, Client, ClientError, ConflictKind, FileDiff, FileRef, TextAnswer, TextMeta, TextRef,
};
use ensemblr_core::review::anchor::Side;
use ensemblr_core::review::{ChangedFile, ContentHash, DiffSource};
use ensemblr_core::{RepoPath, WorkspaceId, WorktreeId};
use gpui::{AppContext as _, Context};

use super::{CodeDoc, Content, Picture, SideDoc, slot_mut};
use crate::model::review::diff_rows;
use crate::model::review::language;
use crate::model::review::markdown_doc;
use crate::model::review::text::Lines;
use crate::state::blobs::{BlobError, Blobs};
use crate::state::retry::{RETRY_FIRST, retried};
use crate::state::review::Preview;
use crate::state::review::highlight::{self, HighlightCache, Key, Look};
use crate::state::review::text_cache::TextCache;
use crate::strings::failures;

impl CodeDoc {
    /// Reads what the preview names, in place of a read on its way, through
    /// the client `cx`, the document's context, reaches. Returns nothing: the
    /// answer lands in the document. A first read that fails for good shows
    /// the failure; a read again that does keeps what shows.
    pub(super) fn load(&mut self, cx: &mut Context<'_, Self>) {
        self.marking = None;
        let preview = self.preview.clone();
        let have = match self.path() {
            Some(path) if !self.retried => self.held(path, cx),
            _ => Vec::new(),
        };
        let blobs = Blobs::get(cx);
        let worktree = preview.worktree();
        let again = matches!(self.content, Content::Diff { .. } | Content::File { .. });
        let read = self.read_through_drops(
            move |client, workspace| {
                read(
                    client,
                    workspace,
                    worktree,
                    preview.clone(),
                    have.clone(),
                    blobs.clone(),
                )
            },
            cx,
        );
        self.reading = Some(cx.spawn(async move |this, cx| {
            let read = read.await;
            let _gone = this.update(cx, |doc, cx| match read {
                Ok(content) => doc.take(content, cx),
                Err(error) if again => {
                    tracing::warn!(%error, "couldn't read a diff again");
                    doc.reread_failed = Some(doc.review.read(cx).shown().revision);
                }
                Err(error) => doc.receive(Content::Failed(failures::of(&error).into()), cx),
            });
        }));
    }

    /// Reads the diff again when the Changes list, for its source, says
    /// the file's texts moved on from the ones shown: an agent edited it.
    pub(super) fn reread_if_moved(&mut self, cx: &mut Context<'_, Self>) {
        // An offline document, the snapshots', has nothing to read again.
        let (Preview::Diff { source, path, .. }, Content::Diff { old, new, .. }, false) =
            (&self.preview, &self.content, self.sync)
        else {
            return;
        };
        let review = self.review.read(cx);
        // The list shown is of the picked worktree: it says nothing of a tab
        // opened in another.
        if review.view().worktree != self.preview.worktree() {
            return;
        }
        let shown = review.shown();
        // A read again that failed (a dropped connection) tries once more
        // when the daemon next says anything, the same texts listed or not.
        if retries(self.reread_failed, shown.revision) {
            self.reread = None;
            self.reread_failed = None;
        }
        let listed = shown
            .changes
            .as_ref()
            .filter(|_| shown.workspace == Some(self.workspace()))
            .and_then(|list| {
                seen(
                    listed(&list.files, path),
                    &list.source,
                    source,
                    old.meta.hash,
                )
            });
        if let Some(listed) = listed
            && moved(listed, (old.meta.hash, new.meta.hash), self.reread)
        {
            self.reread = Some(listed);
            self.load(cx);
        }
    }

    /// The sides of `path` whose texts the app holds already, so the
    /// answer leaves them out.
    fn held(&self, path: &RepoPath, cx: &mut Context<'_, Self>) -> Vec<ContentHash> {
        let hashes: Vec<ContentHash> = self
            .review
            .read(cx)
            .shown()
            .changes
            .as_ref()
            .and_then(|list| list.files.iter().find(|file| &file.path == path))
            .map(|file| file.old.into_iter().chain(file.new).collect())
            .unwrap_or_default();
        hashes
            .into_iter()
            .filter(|hash| TextCache::has(*hash, cx))
            .collect()
    }

    /// Takes in what was read: its texts go to the cache, and its sides
    /// come from there; a text the app said it held that left the cache
    /// meanwhile is read once more. GPUI keeps a path's first picture for
    /// good, so a picture's and a Markdown document's images are dropped from
    /// its cache: a file the agent drew again shows as it is now.
    fn take(&mut self, read: Read, cx: &mut Context<'_, Self>) {
        let picture = match &read {
            Read::Diff { picture, .. } | Read::File { picture, .. } => picture.clone(),
        };
        if let Picture::Drawn(path) = &picture {
            cx.remove_asset::<ensemblr_ui::bounded_image::Bounded>(&Arc::from(path.as_path()));
        }
        self.picture = picture;
        let content = match read {
            Read::Diff {
                diff,
                conflict,
                markers,
                ..
            } => {
                for side in &diff.texts {
                    TextCache::put(side.hash, Arc::from(side.text.as_str()), cx);
                }
                let mut side = |meta: TextMeta| SideDoc {
                    lines: meta
                        .hash
                        .and_then(|hash| TextCache::get(hash, cx))
                        .map(Lines::new),
                    meta,
                };
                let (old, new) = (side(diff.old), side(diff.new));
                let gone = [&old, &new].into_iter().any(|side| {
                    side.lines.is_none() && side.meta.hash.is_some() && !side.meta.binary
                });
                if gone && !self.retried {
                    self.retried = true;
                    self.load(cx);
                    return;
                }
                Content::Diff {
                    diff,
                    old,
                    new,
                    conflict,
                    markers,
                }
            }
            Read::File { answer, root, .. } => {
                if let (Some(root), Some(text), Some(document)) =
                    (&root, answer.text.as_deref(), self.path())
                {
                    for image in markdown_doc::images_of(text, document) {
                        let at = root.join(image.as_str());
                        cx.remove_asset::<ensemblr_ui::bounded_image::Bounded>(&Arc::from(
                            at.as_path(),
                        ));
                    }
                }
                let lines = answer
                    .text
                    .as_deref()
                    .map(|text| Lines::new(Arc::from(text)));
                Content::File {
                    answer,
                    lines,
                    root,
                }
            }
        };
        self.receive(content, cx);
    }

    /// Runs `work`, a read of the document's Workspace, again while it fails
    /// in a way waiting can fix. It takes the review's client from `cx`.
    /// Returns the answer; dropping the returned future ends the tries.
    ///
    /// # Errors
    ///
    /// The first failure waiting won't fix, or [`ClientError::Disconnected`]
    /// when the Workspace has no client.
    fn read_through_drops<T, F, W>(
        &self,
        work: W,
        cx: &Context<'_, Self>,
    ) -> impl Future<Output = Result<T, ClientError>> + use<T, F, W>
    where
        W: Fn(Client, WorkspaceId) -> F + Send + Sync + 'static,
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let workspace = self.workspace();
        let app = self.review.read(cx).app.read(cx);
        let answers = app
            .client_of_workspace(workspace)
            .cloned()
            .zip(app.io())
            .map(|(client, io)| {
                io.forward(move |sender| async move {
                    let open = || work(client.clone(), workspace);
                    let answer = retried(open, RETRY_FIRST, |error| {
                        tracing::debug!(%error, "a document didn't read; trying again");
                    })
                    .await;
                    let _gone = sender.send(answer);
                })
            });
        async move {
            match answers {
                Some(mut answers) => answers.recv().await,
                None => None,
            }
            .unwrap_or(Err(ClientError::Disconnected))
        }
    }

    /// Reads a conflict's worktree file with its markers, for File mode:
    /// `hash` is its content and `cx` the document's context. Returns nothing:
    /// the text lands in the document while it still shows that conflict.
    fn read_markers(&mut self, hash: ContentHash, cx: &mut Context<'_, Self>) {
        if let Some(text) = TextCache::get(hash, cx) {
            self.markers = Some(Lines::new(text));
            return;
        }
        let read = self.read_through_drops(
            move |client, workspace| async move {
                client.read_text(workspace, TextRef::Blob { hash }).await
            },
            cx,
        );
        self.marking = Some(cx.spawn(async move |this, cx| {
            let Ok(answer) = read.await else { return };
            let _gone = this.update(cx, |doc, cx| {
                if let Some(text) = answer.text {
                    let text: Arc<str> = Arc::from(text);
                    TextCache::put(hash, Arc::clone(&text), cx);
                    doc.markers = Some(Lines::new(text));
                    doc.relayout(cx);
                }
            });
        }));
    }

    /// Shows `content`: its colours start, its rows lay out. The last
    /// content's colourings are dropped, as they would style this text with
    /// its runs, as are its conflict markers, and the rows lay out again
    /// whatever else held still. `cx` is the document's context.
    pub(crate) fn receive(&mut self, content: Content, cx: &mut Context<'_, Self>) {
        self.preview_body.take();
        self.markers = None;
        if let Content::Diff {
            markers: Some(hash),
            ..
        } = &content
        {
            let hash = *hash;
            self.content = content;
            self.read_markers(hash, cx);
        } else {
            self.content = content;
        }
        self.widest_side = [Side::Old, Side::New].map(|side| {
            self.lines(side)
                .map_or(0, diff_rows::widest)
                .min(crate::model::review::text::MAX_COLUMNS)
        });
        self.widest = self.widest_side[0].max(self.widest_side[1]);
        self.colours = [None, None];
        self.colouring = [None, None];
        self.words = [HashMap::new(), HashMap::new()];
        self.asked.clear();
        self.colour(cx);
        self.laid = None;
        self.relayout(cx);
        cx.notify();
    }

    /// Colours the sides again when the mode or the code theme changed: a
    /// Theme edit that changed neither re-colours nothing.
    pub(super) fn restyle(&mut self, cx: &mut Context<'_, Self>) {
        let look = Look::now(cx);
        if look != self.look {
            self.look = look;
            self.colour(cx);
            cx.notify();
        }
    }

    /// Colours each side that has a grammar and isn't over the display
    /// cap: from the cache, or on the background executor.
    fn colour(&mut self, cx: &mut Context<'_, Self>) {
        let language = language::of(&self.title());
        for side in [Side::Old, Side::New] {
            let Some((hash, lines)) = self.colourable(side) else {
                continue;
            };
            let key = Key::of(hash, language, cx);
            if !key.worth_it() {
                return;
            }
            if let Some(kept) = HighlightCache::get(&key, cx) {
                *slot_mut(&mut self.colours, side) = Some(kept);
                continue;
            }
            let (theme, surface) = (highlight::theme(cx), highlight::surface(cx));
            if self.sync {
                let coloured = Arc::new(highlight::highlight(&lines, language, &theme, surface));
                HighlightCache::put(key, Arc::clone(&coloured), cx);
                *slot_mut(&mut self.colours, side) = Some(coloured);
                continue;
            }
            let work = cx.background_spawn(highlight::highlight_in_turn(
                lines, language, theme, surface,
            ));
            *slot_mut(&mut self.colouring, side) = Some(cx.spawn(async move |this, cx| {
                let coloured = Arc::new(work.await);
                let _gone = this.update(cx, |doc, cx| {
                    let current = key.look() == doc.look;
                    HighlightCache::put(key, Arc::clone(&coloured), cx);
                    if current {
                        *slot_mut(&mut doc.colours, side) = Some(coloured);
                    }
                    cx.notify();
                });
            }));
        }
    }

    /// `side`'s content and text, when it may be coloured.
    fn colourable(&self, side: Side) -> Option<(ContentHash, Lines)> {
        match (&self.content, side) {
            (Content::Diff { old, .. }, Side::Old) => coloured_side(old),
            (Content::Diff { new, .. }, Side::New) => coloured_side(new),
            (Content::File { answer, lines, .. }, Side::New) if !answer.truncated => {
                Some((answer.hash, lines.clone()?))
            }
            _ => None,
        }
    }
}

/// A diff side's content and text, when it may be coloured.
fn coloured_side(side: &SideDoc) -> Option<(ContentHash, Lines)> {
    if side.meta.truncated || side.meta.binary {
        return None;
    }
    Some((side.meta.hash?, side.lines.clone()?))
}

/// What a read brought back.
enum Read {
    Diff {
        diff: Box<FileDiff>,
        conflict: Option<ConflictKind>,
        markers: Option<ContentHash>,
        picture: Picture,
    },
    File {
        answer: Box<TextAnswer>,
        root: Option<PathBuf>,
        picture: Picture,
    },
}

/// Reads `preview` in `workspace`, or in its Child worktree `worktree`,
/// leaving out the texts in `have`. Asks through `client` and keeps what a
/// picture needs in `blobs`. Returns what was read.
///
/// # Errors
///
/// The daemon refused the read, or it couldn't be reached.
async fn read(
    client: Client,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    preview: Preview,
    have: Vec<ContentHash>,
    blobs: Blobs,
) -> Result<Read, ClientError> {
    match preview {
        Preview::Diff { source, path, .. } => {
            read_diff(&client, workspace, worktree, source, path, have, &blobs).await
        }
        Preview::Conflict { path, .. } => {
            let conflict = client.read_conflict(workspace, path, have).await?;
            Ok(Read::Diff {
                markers: conflict.worktree,
                conflict: Some(conflict.kind),
                diff: Box::new(conflict.diff),
                picture: Picture::None,
            })
        }
        Preview::File { file, .. } => read_file(&client, workspace, worktree, file, &blobs).await,
    }
}

/// A file's diff, with the picture to draw for a changed image.
///
/// Only the worktree's side is a file to draw; a commit's is a blob. The diff
/// is `source`'s of `path` in `worktree` of `workspace`, read through `client`
/// without the texts in `have`; `blobs` keeps the picture. Returns the read.
///
/// # Errors
///
/// A [`ClientError`] when the diff can't be read, or its picture's fetch was
/// lost.
async fn read_diff(
    client: &Client,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    source: DiffSource,
    path: RepoPath,
    have: Vec<ContentHash>,
    blobs: &Blobs,
) -> Result<Read, ClientError> {
    let commit = matches!(source, DiffSource::Commit { .. });
    let diff = client
        .read_file_diff_in(workspace, worktree, source, path.clone(), have)
        .await?;
    let drawable = !commit && pictured(&path, &diff.new);
    let picture = if drawable {
        let file = FileRef::Workspace { path: path.clone() };
        match resolved(client, workspace, worktree, &path).await? {
            Some(own) => localised(blobs, client, workspace, worktree, file, own).await?,
            None => Picture::Unfetched,
        }
    } else {
        Picture::None
    };
    Ok(Read::Diff {
        diff,
        conflict: None,
        markers: None,
        picture,
    })
}

/// The workspace path of `file` when `test` accepts it.
fn workspace_path_where(file: &FileRef, test: fn(&str) -> bool) -> Option<RepoPath> {
    match file {
        FileRef::Workspace { path } if test(path.as_str()) => Some(path.clone()),
        _ => None,
    }
}

/// A file's text in `worktree`, a Child worktree of `workspace`, or in its
/// root worktree for `None`, with its picture and the folder its Markdown
/// reads from: the worktree's own on the daemon's Machine, or a copy of the
/// images it names on this one.
///
/// A picture is drawn from where it is on this Machine: asked as a path the
/// daemon resolves, it answers with that too. Its bytes come from the
/// daemon's Machine, as the file it asked about: the worktree's, or the
/// outside one. `client` reaches the daemon, `file` is what to read and
/// `blobs` keeps the pictures. Returns the read.
///
/// # Errors
///
/// A [`ClientError`] when the text can't be read, or a picture's fetch was
/// lost.
async fn read_file(
    client: &Client,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    file: FileRef,
    blobs: &Blobs,
) -> Result<Read, ClientError> {
    let markdown = workspace_path_where(&file, language::is_markdown);
    let image_path = workspace_path_where(&file, language::is_image);
    let file = match (&image_path, file) {
        (Some(path), _) => FileRef::External {
            path: PathBuf::from(path.as_str()),
        },
        (None, file) => file,
    };
    let image = match &file {
        FileRef::Workspace { path } => language::is_image(path.as_str()),
        FileRef::External { path } => language::is_image(&path.to_string_lossy()),
    };
    let pictured = match &image_path {
        Some(path) => FileRef::Workspace { path: path.clone() },
        None => file.clone(),
    };
    let answer = client
        .read_text_in(workspace, worktree, TextRef::File { file })
        .await?;
    let picture = match answer.resolved.clone().filter(|_| image) {
        Some(own) => localised(blobs, client, workspace, worktree, pictured, own).await?,
        None if image => Picture::Unfetched,
        None => Picture::None,
    };
    let root = match markdown {
        Some(path) if client.socket().is_none() => {
            let body = answer.text.as_deref().unwrap_or_default();
            Some(mirrored(blobs, client, workspace, worktree, &path, body).await?)
        }
        Some(path) => root_of(client, workspace, worktree, &path).await?,
        None => None,
    };
    Ok(Read::File {
        answer,
        root,
        picture,
    })
}

/// Whether a diff of `path` whose new side is `new` shows as a picture: a
/// picture format, binary, that still exists. An SVG's text diff stays one.
fn pictured(path: &RepoPath, new: &TextMeta) -> bool {
    language::is_image(path.as_str()) && new.binary && new.hash.is_some()
}

/// The picture `file` of `worktree`, as the daemon reads it, as a file on
/// this Machine: the daemon's own path `own` when it shares this disk, else
/// the bytes read through `BlobPlace`. `blobs` keeps them and `client` reaches
/// the daemon that holds `workspace`. Returns the picture, unfetched when it
/// can't be had.
///
/// # Errors
///
/// [`ClientError::Disconnected`] when the fetch was lost and may go again.
async fn localised(
    blobs: &Blobs,
    client: &Client,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    file: FileRef,
    own: PathBuf,
) -> Result<Picture, ClientError> {
    let place = BlobPlace::WorkspaceFile {
        workspace,
        worktree,
        file,
    };
    match blobs.local(client, own, place).await {
        Ok(path) => Ok(Picture::Drawn(path)),
        Err(BlobError::Dropped(_)) => Err(ClientError::Disconnected),
        Err(error) => {
            tracing::warn!(%error, "couldn't fetch a picture of the worktree");
            Ok(Picture::Unfetched)
        }
    }
}

/// For a document of `worktree` on another Machine: fetches the images its
/// `body` names and lays them out under a folder here, one per worktree, as
/// they are there, so the preview, which draws a path under a root, draws
/// them. `blobs` keeps the bytes, `client` reaches the daemon that holds
/// `workspace`, and `document` is where `body` is. Returns that folder.
///
/// Past [`MOST_MIRRORED_BYTES`] the text shows and the images left stay
/// undrawn. An image that can't be had, a deleted one say, keeps no link to its
/// last copy.
///
/// # Errors
///
/// [`ClientError::Disconnected`] when a fetch was lost and may go again.
async fn mirrored(
    blobs: &Blobs,
    client: &Client,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    document: &RepoPath,
    body: &str,
) -> Result<PathBuf, ClientError> {
    let tree = worktree.map_or_else(
        || workspace.to_string(),
        |child| format!("{workspace}-{child}"),
    );
    let root = blobs.tree_root(&tree);
    // shortcut: fetched one after another, at most `images_of`'s cap, before the text shows; fetch them concurrently, text first, when Fleet previews of image-heavy documents feel slow
    let mut fetched: u64 = 0;
    for image in markdown_doc::images_of(body, document) {
        if fetched >= MOST_MIRRORED_BYTES {
            break;
        }
        let file = FileRef::Workspace {
            path: image.clone(),
        };
        let Picture::Drawn(local) =
            localised(blobs, client, workspace, worktree, file, PathBuf::new()).await?
        else {
            let _gone = std::fs::remove_file(root.join(image.as_str()));
            continue;
        };
        fetched = fetched.saturating_add(std::fs::metadata(&local).map_or(0, |meta| meta.len()));
        if let Err(error) = Blobs::link_in_tree(&root, image.as_str(), &local) {
            tracing::warn!(%error, "couldn't lay out a Markdown image");
        }
    }
    Ok(root)
}

/// What one Fleet preview fetches of its images before it shows its text:
/// 64 large screenshots would otherwise move gigabytes first.
const MOST_MIRRORED_BYTES: u64 = 256 * 1024 * 1024;

/// Where `path` of `worktree` (`None`: the root worktree) is on this
/// Machine, asked through `client` of `workspace` as a path the daemon
/// resolves. Returns it, or `None` when the daemon can't say.
///
/// # Errors
///
/// A [`ClientError`] waiting can fix.
async fn resolved(
    client: &Client,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    path: &RepoPath,
) -> Result<Option<PathBuf>, ClientError> {
    let file = FileRef::External {
        path: PathBuf::from(path.as_str()),
    };
    match client
        .read_text_in(workspace, worktree, TextRef::File { file })
        .await
    {
        Ok(answer) => Ok(answer.resolved),
        Err(error) if error.is_transient() => Err(error),
        Err(_) => Ok(None),
    }
}

/// Where `worktree` (`None`: the root) is on this Machine: the document's
/// own path less its repository path `path`, asked through `client` of
/// `workspace`. Returns it, or `None` when the daemon can't say.
///
/// # Errors
///
/// A [`ClientError`] waiting can fix.
async fn root_of(
    client: &Client,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    path: &RepoPath,
) -> Result<Option<PathBuf>, ClientError> {
    let resolved = resolved(client, workspace, worktree, path).await?;
    Ok(resolved.and_then(|resolved| {
        let mut root = resolved.as_path();
        for _ in path.as_str().split('/') {
            root = root.parent()?;
        }
        Some(root.to_path_buf())
    }))
}

/// Whether the texts `listed` for a file differ from the ones `shown`,
/// and weren't read again for already (`reread`), which a side the read
/// can't hash would otherwise repeat for good.
fn moved(listed: Hashes, shown: Hashes, reread: Option<Hashes>) -> bool {
    listed != shown && reread != Some(listed)
}

/// Whether a read again that failed at revision `failed` may go again at
/// `revision`: not before the daemon delivered something since.
fn retries(failed: Option<u64>, revision: u64) -> bool {
    failed.is_some_and(|failed| failed != revision)
}

/// What a list of source `from`, its texts `listed`, says of a diff from
/// `source`: the list's texts when the sources match; when both read the
/// worktree, which All changes and Uncommitted share as their new side,
/// that side with the shown `old` kept; nothing for a commit's diff under
/// another list.
fn seen(
    listed: Hashes,
    from: &DiffSource,
    source: &DiffSource,
    old: Option<ContentHash>,
) -> Option<Hashes> {
    let worktree = |source: &DiffSource| !matches!(source, DiffSource::Commit { .. });
    if from == source {
        Some(listed)
    } else if worktree(from) && worktree(source) {
        Some((old, listed.1))
    } else {
        None
    }
}

/// The texts `files` list for `path`; none for a path that left the list,
/// its change undone, so a diff still showing one is read again.
fn listed(files: &[ChangedFile], path: &RepoPath) -> Hashes {
    files
        .iter()
        .find(|file| &file.path == path)
        .map_or((None, None), |file| (file.old, file.new))
}

/// A file's old and new texts, by content.
pub(super) type Hashes = (Option<ContentHash>, Option<ContentHash>);

#[cfg(test)]
mod tests;
