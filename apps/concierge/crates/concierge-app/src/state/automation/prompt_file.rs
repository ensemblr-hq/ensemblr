//! "Open in editor": the editor writes the draft's prompt to a file in the
//! user's cache directory, opens it in their own editor, and takes in what
//! they save there as an edit of the draft, which Save keeps (ADR 0062).
//! The file is looked at every [`POLL`] while the editor is open, so an
//! editor that saves by writing a new file and renaming it is followed as
//! well as one that writes in place. A change is taken in once two looks
//! in a row find the file the same, so a save caught halfway, as an editor
//! that empties the file and then writes it can leave it, isn't.

use ensemblr_host::files::write_private;
use ensemblr_lang::Msg;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use gpui::{App, AppContext as _, Context, Task};

use super::AutomationModel;
use crate::model::automations::prompt_file::{file_name, file_text, prompt_of};
use crate::state::app::failed;
use crate::words::msg;

/// How often the file is looked at for a save.
pub(super) const POLL: Duration = Duration::from_millis(500);

/// The directory under the user's cache directory the files go in.
const PROMPTS: &str = "concierge/prompts";

/// `$XDG_CACHE_HOME/concierge/prompts`, or `~/.cache/concierge/prompts`.
/// `None` when there is no cache directory to be found.
pub(crate) fn directory() -> Option<PathBuf> {
    Some(dirs::cache_dir()?.join(PROMPTS))
}

/// What the editor says when there is nowhere to write the file.
const NO_DIRECTORY: Msg = msg("app-concierge-cant-find-your-cache-directory-so");

/// How the editor's message starts when it couldn't write the file. A
/// later write that works takes the message away.
const NOT_OPENED: Msg = msg("app-couldnt-open-the-prompt-in-your-editor");

/// How the editor's message starts when it couldn't read what the user's
/// editor saved, as when it isn't UTF-8. A save that reads takes it away.
const NOT_READ: Msg = msg("app-couldnt-read-the-prompt-you-saved");

/// What the editor says once it took in a save from the user's editor.
const TAKEN: Msg = msg("app-took-in-the-prompt-you-saved-in");

/// When a file last changed and how long it was, to tell a save from a
/// file nobody touched without reading it.
type Stamp = (SystemTime, u64);

/// The prompt's file while the user's editor has it.
pub(super) struct PromptFile {
    path: PathBuf,
    /// The prompt the file held when it was last written or read.
    held: String,
    /// The file as it was then.
    stamp: Stamp,
    _watching: Task<()>,
}

impl AutomationModel {
    /// Opens the prompt in the user's own editor, the app the desktop opens
    /// Markdown with, as a Project's Instructions open.
    pub(crate) fn open_prompt_in_editor(&mut self, cx: &mut Context<'_, Self>) {
        self.write_prompt_file(|path, cx| cx.open_with_system(path), cx);
    }

    /// Where the prompt's file is while the user's editor has it.
    pub(crate) fn prompt_file(&self) -> Option<&Path> {
        self.prompt_file.as_ref().map(|file| file.path.as_path())
    }

    /// Writes the draft's prompt to its file, hands the file to `open` and
    /// watches it from then on. A file written before is written over, so
    /// it holds the prompt as the form has it now.
    pub(super) fn write_prompt_file(
        &mut self,
        open: impl FnOnce(&Path, &mut App) + 'static,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(directory) = self.app.read(cx).prompt_directory().map(Path::to_path_buf) else {
            self.error = Some(NO_DIRECTORY.to_string());
            cx.notify();
            return;
        };
        let slug = self
            .id
            .and_then(|id| self.app.read(cx).automations().get(id))
            .map(|info| info.slug.clone());
        let path = directory.join(file_name(slug.as_deref()));
        let prompt = self.draft.prompt.clone();
        let text = file_text(&prompt);
        let writing = cx.background_spawn({
            let path = path.clone();
            async move { write(&path, &text) }
        });
        cx.spawn(async move |this, cx| {
            let written = writing.await;
            let _gone = this.update(cx, |this, cx| {
                match written {
                    Ok(stamp) => {
                        open(&path, cx);
                        let watching = watch(path.clone(), cx);
                        this.prompt_file = Some(PromptFile {
                            path,
                            held: prompt,
                            stamp,
                            _watching: watching,
                        });
                        this.clear_prompt_failure();
                    }
                    Err(error) => {
                        tracing::warn!(path = %path.display(), %error, "couldn't write the prompt's file");
                        let failure = failed(&NOT_OPENED, &error);
                        this.prompt_failure = Some(failure.clone());
                        this.error = Some(failure);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The file changed, as `stamp` says, and reading it gave `read`: a prompt
    /// other than the one it held becomes the draft's, and a file that can't
    /// be read is said under the form until a save reads. While a save is on
    /// its way the form takes no edits, so the file is looked at again after
    /// it. `cx` redraws.
    ///
    /// The stamp is kept only once the file was read, or found not to be
    /// UTF-8, which only another save mends. Any other failure, such as a
    /// permission briefly denied, can clear without the stamp changing, so
    /// the file is read again at the next look, and the same failure isn't
    /// said twice.
    fn prompt_file_changed(
        &mut self,
        read: io::Result<String>,
        stamp: Stamp,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.is_editable(cx) {
            return;
        }
        let Some(file) = &mut self.prompt_file else {
            return;
        };
        if read
            .as_ref()
            .map_or_else(|error| error.kind() == io::ErrorKind::InvalidData, |_| true)
        {
            file.stamp = stamp;
        }
        let text = match read {
            Ok(text) => text,
            Err(error) => {
                let failure = failed(&NOT_READ, &error);
                if self.prompt_failure.as_ref() == Some(&failure) {
                    return;
                }
                tracing::warn!(path = %file.path.display(), %error, "couldn't read the prompt's file");
                self.prompt_failure = Some(failure.clone());
                self.error = Some(failure);
                cx.notify();
                return;
            }
        };
        let prompt = prompt_of(&text);
        let changed = prompt != file.held;
        if changed {
            file.held.clone_from(&prompt);
        }
        self.clear_prompt_failure();
        if changed {
            self.edit(|draft| draft.prompt = prompt, cx);
            self.note = Some(TAKEN.to_string());
        }
        cx.notify();
    }

    /// Takes the message about the prompt's file away, if it still shows.
    fn clear_prompt_failure(&mut self) {
        if self
            .prompt_failure
            .take()
            .is_some_and(|failure| self.error.as_deref() == Some(failure.as_str()))
        {
            self.error = None;
        }
    }
}

/// Looks at the file at `path` every [`POLL`] while the editor that watches
/// it is open, and hands it what reading the file gave each time it changed
/// and then stayed the same for a look. `cx` runs the loop, and the returned
/// task ends with the editor.
fn watch(path: PathBuf, cx: &mut Context<'_, AutomationModel>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        let mut changing: Option<Stamp> = None;
        loop {
            cx.background_executor().timer(POLL).await;
            let Ok(Some(taken)) = this.read_with(cx, |this, _| {
                this.prompt_file.as_ref().map(|file| file.stamp)
            }) else {
                return;
            };
            let looked = cx
                .background_spawn({
                    let path = path.clone();
                    async move { look(&path) }
                })
                .await;
            let Some(now) = looked.filter(|now| *now != taken) else {
                changing = None;
                continue;
            };
            if changing.replace(now) != Some(now) {
                continue;
            }
            let read = cx
                .background_spawn({
                    let path = path.clone();
                    async move { fs::read_to_string(&path) }
                })
                .await;
            let gone = read
                .as_ref()
                .is_err_and(|error| error.kind() == io::ErrorKind::NotFound);
            if !gone
                && this
                    .update(cx, |this, cx| this.prompt_file_changed(read, now, cx))
                    .is_err()
            {
                return;
            }
        }
    })
}

/// Writes `text` to `path`, readable by the user alone, in a directory of
/// theirs alone, and returns the file's stamp.
fn write(path: &Path, text: &str) -> io::Result<Stamp> {
    let file = write_private(path, text.as_bytes())?;
    stamp(&file.metadata()?)
}

/// The stamp of the file at `path`, or `None` while there is no file to
/// look at: one the user deleted, or one an editor is between writing and
/// renaming.
fn look(path: &Path) -> Option<Stamp> {
    stamp(&fs::metadata(path).ok()?).ok()
}

fn stamp(metadata: &fs::Metadata) -> io::Result<Stamp> {
    Ok((metadata.modified()?, metadata.len()))
}
