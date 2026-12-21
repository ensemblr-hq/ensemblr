//! Which folder names under `workspaces/` a Project being registered may not
//! take (ADR 0258).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use ensemblr_core::naming::Taken;

use crate::git::read;
use crate::shared::Shared;

/// The names the Project whose checkout is at `repository`, wanting the
/// folder `slug`, may not take.
///
/// Returns every registered Project's folder, every folder a Workspace record
/// returns to, and every entry of `workspaces/` that [`reusable`] refuses.
///
/// # Remarks
///
/// Reads the disk before it takes the records lock, and never holds the lock
/// across I/O.
pub(super) fn taken(shared: &Shared, slug: &str, repository: &Path) -> Taken {
    let mut slugs = blocked(&crate::root::places(shared).workspaces(), slug, repository);
    let records = shared.state.records();
    slugs.extend(
        records
            .projects
            .values()
            .map(|entry| entry.place.slug.clone()),
    );
    slugs.extend(
        records
            .workspaces
            .values()
            .filter_map(|entry| returns_to(&entry.place.path)),
    );
    drop(records);
    Taken {
        slugs,
        ..Taken::default()
    }
}

/// The folder under `workspaces/` that holds the worktree at `path`.
///
/// Returns its name, or `None` when `path` isn't directly inside a folder of
/// a `workspaces/` folder.
fn returns_to(path: &Path) -> Option<String> {
    let folder = path.parent()?;
    let held = folder.parent()?.file_name()? == "workspaces";
    let name = folder.file_name()?.to_str()?;
    held.then(|| name.to_owned())
}

/// The entries of `workspaces` that keep the name from a Project wanting
/// `slug` for the checkout at `repository`.
///
/// Returns their names, looking only at those `slug` or `slug-N` could clash
/// with, so no other Project's worktrees are opened. An unreadable
/// `workspaces` returns none.
fn blocked(workspaces: &Path, slug: &str, repository: &Path) -> BTreeSet<String> {
    let Ok(entries) = fs::read_dir(workspaces) else {
        return BTreeSet::new();
    };
    let ours = common_dir(repository);
    let suffixed = format!("{slug}-");
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let lower = name.to_ascii_lowercase();
            if lower != slug && !lower.starts_with(&suffixed) {
                return None;
            }
            let free = name == lower && reusable(&entry, ours.as_deref());
            (!free).then_some(name)
        })
        .collect()
}

/// Whether the Project whose repository keeps its data at `ours` may use the
/// folder `entry`.
///
/// Returns `false` for anything that isn't a readable real directory, for one
/// that is itself a repository, and for one with a direct child that is a
/// checkout of another repository.
fn reusable(entry: &fs::DirEntry, ours: Option<&Path>) -> bool {
    if !entry.file_type().is_ok_and(|kind| kind.is_dir()) || common_dir(&entry.path()).is_some() {
        return false;
    }
    let Ok(children) = fs::read_dir(entry.path()) else {
        return false;
    };
    children.into_iter().all(|child| {
        child.is_ok_and(|child| {
            !child.file_type().is_ok_and(|kind| kind.is_dir())
                || common_dir(&child.path()).is_none_or(|theirs| Some(theirs.as_path()) == ours)
        })
    })
}

/// Where the repository checked out at exactly `checkout` keeps its data.
///
/// Returns the canonical common dir, or `None` when `checkout` isn't a
/// repository. Never looks in a parent folder.
fn common_dir(checkout: &Path) -> Option<PathBuf> {
    let repository = read::open(checkout).ok()?;
    fs::canonicalize(repository.common_dir()).ok()
}
