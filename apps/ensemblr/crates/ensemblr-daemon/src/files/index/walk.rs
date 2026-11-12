//! The walk that fills an index: the worktree's files and folders, or
//! those under one folder of it, that git's ignore rules leave, hidden ones
//! included, `.git` never, and no link followed. It runs off the async
//! runtime (`spawn_blocking`).

use std::ops::ControlFlow;
use std::path::Path;

use ignore::WalkBuilder;

/// Walks `root`, or `from` under it, handing each path, relative to
/// `root` with `/` between names, and whether it is a folder, to `keep`,
/// in name order, until `keep` says stop. `from` itself is handed over
/// first unless it is `root`.
pub(super) fn walk(
    root: &Path,
    from: &Path,
    mut keep: impl FnMut(String, bool) -> ControlFlow<()>,
) {
    let entries = WalkBuilder::new(from)
        .hidden(false)
        // ripgrep's `.ignore` isn't git's: what git tracks stays findable.
        .ignore(false)
        .follow_links(false)
        .sort_by_file_name(Ord::cmp)
        .filter_entry(|entry| entry.file_name() != ".git")
        .build();
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                tracing::debug!(%error, root = %root.display(), "skipping part of a worktree");
                continue;
            }
        };
        let Some(path) = relative(root, entry.path()) else {
            continue;
        };
        let dir = entry.file_type().is_some_and(|kind| kind.is_dir());
        if keep(path, dir).is_break() {
            return;
        }
    }
}

/// `path` relative to `root`, as text with `/` between names; `None` for
/// `root` itself, a path outside it, or a name that isn't UTF-8.
pub(super) fn relative(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    if relative.as_os_str().is_empty() {
        return None;
    }
    let names: Option<Vec<&str>> = relative
        .components()
        .map(|component| component.as_os_str().to_str())
        .collect();
    Some(names?.join("/"))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::ops::ControlFlow;
    use std::path::Path;

    use super::{relative, walk};

    #[test]
    fn the_walk_leaves_out_what_git_ignores_and_git_itself() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        fs::write(root.join(".gitignore"), "target/\n*.log\n").unwrap();
        fs::write(root.join(".ignore"), "src/deep/\n").unwrap();
        fs::create_dir_all(root.join("src/deep")).unwrap();
        fs::create_dir_all(root.join("target/debug")).unwrap();
        fs::create_dir_all(root.join(".github")).unwrap();
        fs::write(root.join("src/lib.rs"), "").unwrap();
        fs::write(root.join("src/deep/x.rs"), "").unwrap();
        fs::write(root.join("target/debug/app"), "").unwrap();
        fs::write(root.join("build.log"), "").unwrap();
        fs::write(root.join(".github/ci.yml"), "").unwrap();
        let mut found = Vec::new();
        walk(root, root, |path, dir| {
            found.push((path, dir));
            ControlFlow::Continue(())
        });
        let found: Vec<(&str, bool)> = found
            .iter()
            .map(|(path, dir)| (path.as_str(), *dir))
            .collect();
        assert_eq!(
            found,
            [
                (".github", true),
                (".github/ci.yml", false),
                (".gitignore", false),
                (".ignore", false),
                ("src", true),
                ("src/deep", true),
                ("src/deep/x.rs", false),
                ("src/lib.rs", false),
            ]
        );
    }

    #[test]
    fn a_walk_under_a_folder_names_it_first_and_stops_when_told() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir_all(root.join("new/a")).unwrap();
        fs::write(root.join("new/a/one.rs"), "").unwrap();
        fs::write(root.join("new/two.rs"), "").unwrap();
        let mut found = Vec::new();
        walk(root, &root.join("new"), |path, _| {
            found.push(path);
            if found.len() == 2 {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        });
        assert_eq!(found, ["new", "new/a"]);
    }

    #[test]
    fn relative_paths_use_slashes_and_leave_out_the_root() {
        let root = Path::new("/w");
        assert_eq!(relative(root, Path::new("/w")), None);
        assert_eq!(relative(root, Path::new("/elsewhere")), None);
        assert_eq!(
            relative(root, Path::new("/w/a/b.rs")).as_deref(),
            Some("a/b.rs")
        );
    }
}
