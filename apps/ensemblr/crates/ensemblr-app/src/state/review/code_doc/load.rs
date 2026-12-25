//! How a document comes to show something: what the preview names is read
//! (its texts held by content, so one the app holds isn't asked for), a
//! conflict's markers too, and each side is coloured.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_client::{
    BlobPlace, ClientError, ConflictKind, FileDiff, FileRef, TextAnswer, TextMeta, TextRef,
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
use crate::state::blobs::Blobs;
use crate::state::review::Preview;
use crate::state::review::highlight::{self, HighlightCache, Key, Look};
use crate::state::review::text_cache::TextCache;
use crate::strings::failures;

impl CodeDoc {
    /// Reads what the preview names.
    pub(super) fn load(&mut self, cx: &mut Context<'_, Self>) {
        let workspace = Some(self.workspace());
        let preview = self.preview.clone();
        let have = match self.path() {
            Some(path) if !self.retried => self.held(path, cx),
            _ => Vec::new(),
        };
        let blobs = Blobs::get(cx);
        let worktree = preview.worktree();
        // A read again that fails keeps what shows.
        let again = matches!(self.content, Content::Diff { .. } | Content::File { .. });
        let read = self.review.update(cx, |review, cx| {
            review.call_in(
                workspace,
                move |client, workspace| read(client, workspace, worktree, preview, have, blobs),
                cx,
            )
        });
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
    /// come from there.
    fn take(&mut self, read: Read, cx: &mut Context<'_, Self>) {
        let picture = match &read {
            Read::Diff { picture, .. } | Read::File { picture, .. } => picture.clone(),
        };
        if let Picture::Drawn(path) = &picture {
            // GPUI keeps a path's first picture for good: drop it, so a
            // file the agent drew again shows as it is now.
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
                let mut content = diff_content(diff, conflict, markers);
                let mut gone = false;
                if let Content::Diff { old, new, .. } = &mut content {
                    for side in [old, new] {
                        side.lines = side
                            .meta
                            .hash
                            .and_then(|hash| TextCache::get(hash, cx))
                            .map(Lines::new);
                        gone |=
                            side.lines.is_none() && side.meta.hash.is_some() && !side.meta.binary;
                    }
                }
                if gone && !self.retried {
                    // A text the app said it held left its cache meanwhile.
                    self.retried = true;
                    self.load(cx);
                    return;
                }
                content
            }
            Read::File { answer, root, .. } => {
                // A Markdown image drawn again under its name: drop its
                // first decode too, as for the diff's picture above.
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

    /// Reads a conflict's worktree file with its markers, for File mode.
    fn read_markers(&mut self, hash: ContentHash, cx: &mut Context<'_, Self>) {
        if let Some(text) = TextCache::get(hash, cx) {
            self.markers = Some(Lines::new(text));
            return;
        }
        let workspace = Some(self.workspace());
        let read = self.review.update(cx, |review, cx| {
            review.call_in(
                workspace,
                move |client, workspace| async move {
                    client.read_text(workspace, TextRef::Blob { hash }).await
                },
                cx,
            )
        });
        self.tasks.push(cx.spawn(async move |this, cx| {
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

    /// Shows `content`: its colours start, its rows lay out.
    pub(crate) fn receive(&mut self, content: Content, cx: &mut Context<'_, Self>) {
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
        // The last content's colourings would style this text with its runs.
        self.colouring = [None, None];
        self.words = [HashMap::new(), HashMap::new()];
        self.asked.clear();
        self.colour(cx);
        // New content lays its rows out again, whatever else held still.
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
/// leaving out the texts in `have`.
async fn read(
    client: ensemblr_client::Client,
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
/// Only the worktree's side is a file to draw; a commit's is a blob.
async fn read_diff(
    client: &ensemblr_client::Client,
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
        match resolved(client, workspace, worktree, &path).await {
            Some(own) => localised(blobs, client, workspace, worktree, file, own).await,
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
/// outside one.
async fn read_file(
    client: &ensemblr_client::Client,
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
        Some(own) => localised(blobs, client, workspace, worktree, pictured, own).await,
        None if image => Picture::Unfetched,
        None => Picture::None,
    };
    let root = match markdown {
        Some(path) if client.socket().is_none() => {
            let body = answer.text.as_deref().unwrap_or_default();
            Some(mirrored(blobs, client, workspace, worktree, &path, body).await)
        }
        Some(path) => root_of(client, workspace, worktree, &path).await,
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
/// the bytes read through `BlobPlace`.
async fn localised(
    blobs: &Blobs,
    client: &ensemblr_client::Client,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    file: FileRef,
    own: PathBuf,
) -> Picture {
    let place = BlobPlace::WorkspaceFile {
        workspace,
        worktree,
        file,
    };
    match blobs.local(client, own, place).await {
        Ok(path) => Picture::Drawn(path),
        Err(error) => {
            tracing::warn!(%error, "couldn't fetch a picture of the worktree");
            Picture::Unfetched
        }
    }
}

/// For a document of `worktree` on another Machine: fetches the images its
/// `body` names and lays them out under a folder here, one per worktree, as
/// they are there, so the preview, which draws a path under a root, draws
/// them. Returns that folder.
async fn mirrored(
    blobs: &Blobs,
    client: &ensemblr_client::Client,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    document: &RepoPath,
    body: &str,
) -> PathBuf {
    let tree = worktree.map_or_else(
        || workspace.to_string(),
        |child| format!("{workspace}-{child}"),
    );
    let root = blobs.tree_root(&tree);
    // shortcut: fetched one after another, at most `images_of`'s cap, before the text shows; fetch them concurrently, text first, when Fleet previews of image-heavy documents feel slow
    let mut fetched: u64 = 0;
    for image in markdown_doc::images_of(body, document) {
        // Past the allowance the text shows; the images left stay undrawn.
        if fetched >= MOST_MIRRORED_BYTES {
            break;
        }
        let file = FileRef::Workspace {
            path: image.clone(),
        };
        let Picture::Drawn(local) =
            localised(blobs, client, workspace, worktree, file, PathBuf::new()).await
        else {
            // A deleted image keeps no link to its last copy.
            let _gone = std::fs::remove_file(root.join(image.as_str()));
            continue;
        };
        fetched = fetched.saturating_add(std::fs::metadata(&local).map_or(0, |meta| meta.len()));
        if let Err(error) = Blobs::link_in_tree(&root, image.as_str(), &local) {
            tracing::warn!(%error, "couldn't lay out a Markdown image");
        }
    }
    root
}

/// What one Fleet preview fetches of its images before it shows its text:
/// 64 large screenshots would otherwise move gigabytes first.
const MOST_MIRRORED_BYTES: u64 = 256 * 1024 * 1024;

/// Where `path` of `worktree` (`None`: the root worktree) is on this
/// Machine, asked as a path the daemon resolves.
async fn resolved(
    client: &ensemblr_client::Client,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    path: &RepoPath,
) -> Option<PathBuf> {
    let file = FileRef::External {
        path: PathBuf::from(path.as_str()),
    };
    let answer = client
        .read_text_in(workspace, worktree, TextRef::File { file })
        .await
        .ok()?;
    answer.resolved
}

/// Where `worktree` (`None`: the root) is on this Machine: the document's
/// own path less its repository path.
async fn root_of(
    client: &ensemblr_client::Client,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    path: &RepoPath,
) -> Option<PathBuf> {
    let resolved = resolved(client, workspace, worktree, path).await?;
    let mut root = resolved.as_path();
    for _ in path.as_str().split('/') {
        root = root.parent()?;
    }
    Some(root.to_path_buf())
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

/// A diff's content, its texts not yet taken in.
fn diff_content(
    diff: Box<FileDiff>,
    conflict: Option<ConflictKind>,
    markers: Option<ContentHash>,
) -> Content {
    let (old, new) = (diff.old, diff.new);
    Content::Diff {
        diff,
        old: SideDoc {
            meta: old,
            lines: None,
        },
        new: SideDoc {
            meta: new,
            lines: None,
        },
        conflict,
        markers,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use ensemblr_client::{FileRef, TextAnswer, TextMeta};
    use ensemblr_core::review::ContentHash;
    use ensemblr_core::{RepoPath, WorkspaceId, WorktreeId};
    use serde_json::json;
    use sha2::Digest as _;

    use super::{moved, pictured, read_file, retries};
    use crate::state::blobs::Blobs;
    use crate::state::fake_daemon::FakeDaemon;

    #[test]
    fn a_childs_pictures_are_asked_of_a_remote_daemon_in_the_child() {
        let child = WorktreeId::from_uuid(uuid::Uuid::from_u128(7));
        let fake = FakeDaemon::start(|request| {
            let response = match request["blob"].as_str() {
                Some("stat") => json!({"type": "blob_stat",
                    "hash": format!("{:x}", sha2::Sha256::digest(b"png")),
                    "size": 3, "media_type": "image/png"}),
                Some(_) => json!({"type": "blob_chunk", "offset": 0,
                    "bytes": ensemblr_client::BlobChunk::new(0, b"png").bytes}),
                None => json!({"type": "review", "review": "text", "text": TextAnswer {
                    hash: ContentHash::from_bytes([1; 20]),
                    text: Some("![a](inline.png)".to_owned()),
                    bytes: 14,
                    lines: 1,
                    truncated: false,
                    outside: false,
                    resolved: Some("/far/away/file.png".into()),
                }}),
            };
            json!({ "ok": response })
        });
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let blobs = Blobs::new(cache.path().to_owned());
        runtime.block_on(async {
            let dial = ensemblr_client::SocketDial {
                socket: fake.socket().to_owned(),
            };
            let client = ensemblr_client::Client::dial(Arc::new(dial), "picture test")
                .await
                .unwrap();
            for path in ["shot.png", "notes.md"] {
                let file = FileRef::Workspace {
                    path: RepoPath::parse(path).unwrap(),
                };
                let workspace = WorkspaceId::from_uuid(uuid::Uuid::from_u128(1));
                read_file(&client, workspace, Some(child), file, &blobs)
                    .await
                    .unwrap();
            }
        });

        let asked: BTreeSet<_> = fake
            .requests("blob")
            .iter()
            .map(|request| {
                let place = &request["place"];
                assert_eq!(place["worktree"], json!(child), "{place}");
                place["file"]["path"].to_string()
            })
            .collect();
        assert_eq!(
            asked,
            BTreeSet::from([r#""inline.png""#.to_owned(), r#""shot.png""#.to_owned()]),
            "the picture and the Markdown file's image"
        );
    }

    #[test]
    fn a_failed_read_again_goes_again_only_after_the_daemon_next_spoke() {
        assert!(!retries(None, 7));
        assert!(!retries(Some(7), 7), "a relayout alone doesn't ask again");
        assert!(retries(Some(7), 8));
    }

    fn side(binary: bool, exists: bool) -> TextMeta {
        TextMeta {
            hash: exists.then(|| ContentHash::from_bytes([1; 20])),
            binary,
            ..TextMeta::default()
        }
    }

    #[test]
    fn a_binary_pictures_diff_shows_the_picture_while_it_exists() {
        let png = RepoPath::parse("assets/shot.png").unwrap();
        assert!(pictured(&png, &side(true, true)));
        assert!(!pictured(&png, &side(true, false)), "a deleted picture");
        let svg = RepoPath::parse("assets/logo.svg").unwrap();
        assert!(!pictured(&svg, &side(false, true)), "an SVG's diff is text");
        let blob = RepoPath::parse("assets/data.bin").unwrap();
        assert!(!pictured(&blob, &side(true, true)));
    }

    #[test]
    fn a_diff_is_read_again_once_for_each_change_the_list_shows() {
        let (a, b) = (
            ContentHash::from_bytes([1; 20]),
            ContentHash::from_bytes([2; 20]),
        );
        assert!(!moved((None, Some(a)), (None, Some(a)), None));
        assert!(moved((None, Some(b)), (None, Some(a)), None));
        assert!(!moved(
            (None, Some(b)),
            (None, Some(a)),
            Some((None, Some(b)))
        ));
        assert!(moved(
            (None, Some(a)),
            (None, Some(b)),
            Some((None, Some(b)))
        ));
    }

    #[test]
    fn a_diff_whose_file_left_the_list_is_read_again_once() {
        use ensemblr_core::review::{ChangeStatus, ChangedFile};

        use super::listed;

        let (a, b) = (
            ContentHash::from_bytes([1; 20]),
            ContentHash::from_bytes([2; 20]),
        );
        let path = RepoPath::parse("src/x.rs").unwrap();
        let files = vec![ChangedFile {
            path: path.clone(),
            status: ChangeStatus::Modified,
            lines: None,
            binary: false,
            old: Some(a),
            new: Some(b),
        }];
        assert_eq!(listed(&files, &path), (Some(a), Some(b)));
        // Its edit undone: the row goes, the diff showing it reads again.
        let gone = listed(&[], &path);
        assert!(moved(gone, (Some(a), Some(b)), None));
        // Read again, it shows the file unchanged: no read after that.
        assert!(!moved(gone, (Some(a), Some(a)), Some(gone)));
    }

    #[test]
    fn a_worktree_diff_follows_the_other_worktree_sources_list() {
        use ensemblr_core::review::{CommitId, DiffSource};

        use super::seen;

        let (a, b, c) = (
            ContentHash::from_bytes([1; 20]),
            ContentHash::from_bytes([2; 20]),
            ContentHash::from_bytes([3; 20]),
        );
        let (all, uncommitted) = (DiffSource::AllChanges, DiffSource::Uncommitted);
        let commit = DiffSource::Commit {
            commit: CommitId::from_bytes([7; 20]),
        };
        // Same source: the list's own texts.
        assert_eq!(
            seen((Some(a), Some(b)), &all, &all, Some(c)),
            Some((Some(a), Some(b)))
        );
        // An agent edit listed under Uncommitted reaches an All changes diff.
        let listed = seen((Some(a), Some(c)), &uncommitted, &all, Some(b));
        assert_eq!(listed, Some((Some(b), Some(c))));
        assert!(moved(listed.unwrap(), (Some(b), Some(a)), None));
        // A commit's diff never moves, and a commit's list says nothing of
        // the worktree.
        assert_eq!(seen((Some(a), Some(b)), &all, &commit, Some(c)), None);
        assert_eq!(seen((Some(a), Some(b)), &commit, &all, Some(c)), None);
    }
}
