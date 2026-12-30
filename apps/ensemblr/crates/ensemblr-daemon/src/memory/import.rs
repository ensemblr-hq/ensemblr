//! The import of Claude Code's memories: what
//! `~/.claude/projects/*/memory/` holds, filed by the repository each folder
//! belongs to. It only reads, and follows no link below `projects`.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_base::front_matter_value;
use ensemblr_core::memory::{MemoryDraft, MemoryKind, MemoryPlace};
use ensemblr_sandbox::claude_projects_name;
use sha2::{Digest as _, Sha256};

use super::Found;
use crate::shared::Shared;

/// The longest file the import takes: an imported memory's text limit.
const FILE_MAX_BYTES: u64 = 16_384;

/// The longest name the import keeps, in characters.
const NAME_MAX_CHARS: usize = 255;

/// The longest description the import keeps, in characters.
const DESCRIPTION_MAX_CHARS: usize = 1_000;

/// The folders one walk lists before it gives up and matches nothing.
const WALK_MAX_FOLDERS: usize = 1_000;

/// The file Claude Code keeps its own index in. It is a memory only where it
/// is a folder's one file and holds notes of its own.
const INDEX: &str = "MEMORY.md";

/// What a read of Claude Code's folders gives.
#[derive(Debug, Default)]
struct Scan {
    /// The memories, filed.
    found: Vec<Found>,
    /// The folders that hold at least one.
    folders: usize,
    /// The folders among them filed under a repository.
    matched: usize,
    /// The files and links left out.
    skipped: usize,
    /// The files left out for being over [`FILE_MAX_BYTES`].
    oversized: usize,
}

/// Imports in the background when Shared memory is on, on a daemon that
/// imports. Safe to run again: a file is taken in once.
///
/// Takes the daemon's `shared` state. Has to be called inside its runtime.
pub(crate) fn start(shared: &Arc<Shared>) {
    if !shared.config.import_memories || !matches!(super::on(shared), Ok(true)) {
        return;
    }
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(run(shared));
}

/// One import: reads Claude Code's folders off the async threads, stores what
/// is new and lets the launches that wait go on, also after a failure.
///
/// Takes the daemon's `shared` state.
async fn run(shared: Arc<Shared>) {
    let login = shared.config.login.read().await;
    let claude = claude_home(&login, &shared.config.harness_homes.home);
    let blocking = Arc::clone(&shared);
    if let Err(error) = tokio::task::spawn_blocking(move || take_in(&blocking, &claude)).await {
        tracing::warn!(%error, "the memory import failed");
    }
    shared.memory_imported.send_replace(true);
}

/// Claude Code's own directory: the `CLAUDE_CONFIG_DIR` of the `login`
/// shell's environment, which is what its sessions get, or `.claude` under
/// `home`. Returns it.
fn claude_home(login: &[(OsString, OsString)], home: &Path) -> PathBuf {
    login
        .iter()
        .find_map(|(name, value)| (name == "CLAUDE_CONFIG_DIR").then(|| PathBuf::from(value)))
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".claude"))
}

/// Reads `claude`'s memories and stores the new ones in `shared`.
fn take_in(shared: &Arc<Shared>, claude: &Path) {
    let first = match super::imported(shared) {
        Ok(imported) => !imported,
        Err(error) => {
            tracing::warn!(%error, "couldn't read the memory store");
            return;
        }
    };
    let projects: Vec<PathBuf> = shared
        .state
        .records()
        .projects
        .values()
        .map(|entry| entry.place.path.clone())
        .collect();
    let scan = match scan(claude, &projects, first) {
        Ok(scan) => scan,
        Err(error) => {
            tracing::warn!(%error, "couldn't read Claude Code's memories");
            return;
        }
    };
    tracing::info!(
        folders = scan.folders,
        matched = scan.matched,
        memories = scan.found.len(),
        skipped = scan.skipped,
        "read Claude Code's memories"
    );
    if scan.oversized > 0 {
        tracing::warn!(
            files = scan.oversized,
            limit = FILE_MAX_BYTES,
            "left out Claude Code memory files over the limit"
        );
    }
    if let Err(error) = super::import(shared, scan.found) {
        tracing::warn!(%error, "couldn't store the imported memories");
    }
}

/// Reads and files every memory under `claude`, matching folders against
/// `projects` and the disk. In the `first` run a `user` memory is filed for
/// all repositories.
///
/// # Errors
///
/// The `projects` folder can't be listed. One that isn't there is empty.
fn scan(claude: &Path, projects: &[PathBuf], first: bool) -> io::Result<Scan> {
    let mut scan = Scan::default();
    let top = claude.join("projects");
    let folders = match names(&top) {
        Ok(folders) => folders,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(scan),
        Err(error) => return Err(error),
    };
    for folder in folders {
        let memories = read_folder(&top.join(&folder), &mut scan);
        if memories.is_empty() {
            continue;
        }
        let place = place_of(&folder, projects);
        scan.folders += 1;
        scan.matched += usize::from(matches!(place, MemoryPlace::Repository { .. }));
        scan.found
            .extend(memories.into_iter().map(|(file, hash, draft)| Found {
                source: format!("{folder}/{file}"),
                hash,
                place: if first && draft.kind == MemoryKind::User {
                    MemoryPlace::All
                } else {
                    place.clone()
                },
                draft,
            }));
    }
    Ok(scan)
}

/// The names in `directory` that are text, sorted.
///
/// # Errors
///
/// It can't be listed.
fn names(directory: &Path) -> io::Result<BTreeSet<String>> {
    Ok(fs::read_dir(directory)?
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect())
}

/// Whether `path` is a real folder, not a link to one.
fn is_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir())
}

/// The memories of one entry of `projects`: each file's name, the hash of its
/// bytes and its content. Counts what it leaves out into `scan`.
fn read_folder(entry: &Path, scan: &mut Scan) -> Vec<(String, String, MemoryDraft)> {
    let memory = entry.join("memory");
    if !is_folder(entry) || !is_folder(&memory) {
        scan.skipped += usize::from(fs::symlink_metadata(&memory).is_ok());
        return Vec::new();
    }
    let Ok(mut files) = names(&memory) else {
        scan.skipped += 1;
        return Vec::new();
    };
    files.retain(|file| file.strip_suffix(".md").is_some());
    let alone = files.len() == 1;
    files
        .into_iter()
        .filter(|file| alone || file != INDEX)
        .filter_map(|file| {
            let path = memory.join(&file);
            if fs::symlink_metadata(&path)
                .is_ok_and(|metadata| metadata.is_file() && metadata.len() > FILE_MAX_BYTES)
            {
                scan.oversized += 1;
                return None;
            }
            let read = read_memory(&path, file.strip_suffix(".md")?);
            scan.skipped += usize::from(read.is_none());
            let (hash, draft) = read?;
            (file != INDEX || holds_notes(&draft.text)).then_some((file, hash, draft))
        })
        .collect()
}

/// Whether the index `text` says something itself: a line that is neither a
/// heading nor an item linking a file.
fn holds_notes(text: &str) -> bool {
    text.lines().map(str::trim).any(|line| {
        let link = line.starts_with("- [") && line.contains("](");
        !(line.is_empty() || line.starts_with('#') || link)
    })
}

/// The hash and content of the memory file at `path`, whose name without the
/// extension is `stem`. `None` for a link, anything but a file, one over
/// [`FILE_MAX_BYTES`], one that isn't UTF-8 and one with no text.
fn read_memory(path: &Path, stem: &str) -> Option<(String, MemoryDraft)> {
    if !fs::symlink_metadata(path).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(FILE_MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > FILE_MAX_BYTES {
        return None;
    }
    let hash = ensemblr_base::hex::encode(&Sha256::digest(&bytes));
    let draft = draft_of(&String::from_utf8(bytes).ok()?, stem)?;
    Some((hash, draft))
}

/// The memory a file of `text` holds, or `None` when nothing follows its front
/// matter. The front matter's `type` may be nested under `metadata:`. What it
/// doesn't say comes from the file's `stem`, the first line of the text and
/// [`MemoryKind::Project`].
fn draft_of(text: &str, stem: &str) -> Option<MemoryDraft> {
    let body = body_of(text).trim();
    if body.is_empty() {
        return None;
    }
    let name = front_matter_value(text, "name").unwrap_or_else(|| stem.to_owned());
    let description = front_matter_value(text, "description").unwrap_or_else(|| {
        let first = body.lines().next().unwrap_or_default();
        first.trim_start_matches('#').trim().to_owned()
    });
    let kind = ["type", "  type"]
        .iter()
        .find_map(|key| front_matter_value(text, key)?.parse().ok())
        .unwrap_or(MemoryKind::Project);
    Some(MemoryDraft {
        name: one_line(&name, NAME_MAX_CHARS),
        kind,
        description: one_line(&description, DESCRIPTION_MAX_CHARS),
        text: body.to_owned(),
    })
}

/// `text` without its front matter; all of it when it has none, or one that
/// is never closed.
fn body_of(text: &str) -> &str {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.split_inclusive('\n');
    let fence = |line: &str| line.trim_end() == "---";
    let Some(opening) = lines.next().filter(|line| fence(line)) else {
        return text;
    };
    let mut end = opening.len();
    for line in lines {
        end += line.len();
        if fence(line) {
            return text.get(end..).unwrap_or_default();
        }
    }
    text
}

/// The first `max` characters of `value`, with control characters as spaces.
fn one_line(value: &str, max: usize) -> String {
    value
        .chars()
        .take(max)
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect()
}

/// Where the memories of the folder named `folder` belong: the repository of
/// the one path on this Machine that spells that name, is a repository's top
/// folder and has an `origin`, else `Unfiled`. The paths are `projects` and
/// what a walk of the disk finds.
fn place_of(folder: &str, projects: &[PathBuf]) -> MemoryPlace {
    let spells = |path: &&PathBuf| claude_projects_name(&canonical(path)) == folder;
    let paths: BTreeSet<PathBuf> = projects
        .iter()
        .filter(spells)
        .map(|path| canonical(path))
        .chain(walked(folder))
        .collect();
    let mut origins = paths.iter().filter_map(|path| origin_of(path));
    match (origins.next(), origins.next()) {
        (Some(origin), None) => MemoryPlace::Repository { origin },
        _ => MemoryPlace::Unfiled {
            folder: folder.to_owned(),
        },
    }
}

/// `path` with its links resolved, or as it is when it isn't there.
fn canonical(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

/// The `origin` of the repository whose top folder is `path`.
fn origin_of(path: &Path) -> Option<String> {
    fs::symlink_metadata(path.join(".git")).ok()?;
    crate::projects::automation_origin_of(path).ok().flatten()
}

/// The folders on disk whose path Claude Code would name `name`. It enters
/// only a folder whose spelled path `name` continues, follows no link and
/// passes over what it can't read. Empty when more than [`WALK_MAX_FOLDERS`]
/// would have to be listed, since a match could then not be told to be the
/// only one.
fn walked(name: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut open = vec![(PathBuf::from("/"), String::new())];
    let mut listed = 0;
    while let Some((directory, spelled)) = open.pop() {
        listed += 1;
        if listed > WALK_MAX_FOLDERS {
            return Vec::new();
        }
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                continue;
            }
            let child = claude_projects_name(Path::new(&entry.file_name()));
            let spelled = format!("{spelled}-{child}");
            if spelled == name {
                found.push(entry.path());
            } else if name
                .strip_prefix(&spelled)
                .is_some_and(|rest| rest.starts_with('-'))
            {
                open.push((entry.path(), spelled));
            }
        }
    }
    found
}
