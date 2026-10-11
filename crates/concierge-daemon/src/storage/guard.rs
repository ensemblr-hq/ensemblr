//! The last check before a path goes to the trash (ADR 0050): it has to be
//! a plain absolute path below one of the places it may be moved from, and
//! no link may stand between that place and the path's folder. The place
//! itself may be reached through links, as a home directory under a linked
//! `/home` is. The path's own last part isn't resolved, so a link goes to
//! the trash as the link.

use std::fs;
use std::path::{Component, Path, PathBuf};

/// Why `path` may not be moved to the trash from inside `roots`, or `None`
/// when it may.
pub(crate) fn refusal(path: &Path, roots: &[PathBuf]) -> Option<&'static str> {
    if !is_plain(path) {
        return Some("Its path isn't a plain absolute path.");
    }
    let Some(parent) = path.parent().filter(|_| path.file_name().is_some()) else {
        return Some("Its path isn't a plain absolute path.");
    };
    let Ok(real_parent) = fs::canonicalize(parent) else {
        return Some("Its folder can't be read.");
    };
    let inside = roots.iter().any(|root| {
        // Lexically below the root, and the same folder once every link is
        // resolved: no link in between.
        let Ok(below) = parent.strip_prefix(root) else {
            return false;
        };
        fs::canonicalize(root).is_ok_and(|real_root| real_root.join(below) == real_parent)
    });
    if inside {
        None
    } else {
        Some("It is outside the folders Concierge may clean up, or reached through a link.")
    }
}

/// Whether `path` is absolute with no `.` or `..` in it.
pub(crate) fn is_plain(path: &Path) -> bool {
    let mut components = path.components();
    components.next() == Some(Component::RootDir)
        && components.all(|component| matches!(component, Component::Normal(_)))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;

    use super::refusal;

    #[test]
    fn a_file_inside_a_root_may_go() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("a/out.md");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "x").unwrap();

        assert_eq!(refusal(&file, &[root.path().to_owned()]), None);
    }

    #[test]
    fn a_root_itself_never_goes() {
        let root = tempfile::tempdir().unwrap();

        assert!(refusal(root.path(), &[root.path().to_owned()]).is_some());
    }

    #[test]
    fn a_path_outside_every_root_stays() {
        let root = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let file = elsewhere.path().join("out.md");
        fs::write(&file, "x").unwrap();

        assert!(refusal(&file, &[root.path().to_owned()]).is_some());
    }

    #[test]
    fn a_folder_reached_through_a_link_out_of_the_root_stays() {
        let root = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        fs::write(elsewhere.path().join("precious"), "x").unwrap();
        symlink(elsewhere.path(), root.path().join("link")).unwrap();

        let through = root.path().join("link/precious");

        assert!(refusal(&through, &[root.path().to_owned()]).is_some());
    }

    #[test]
    fn a_folder_linked_elsewhere_inside_the_same_root_stays() {
        // A Task links a folder of its Scratch to another one in the home
        // directory: both are inside the home root, but the path lies about
        // where it is.
        let home = tempfile::tempdir().unwrap();
        let secrets = home.path().join(".ssh");
        fs::create_dir(&secrets).unwrap();
        fs::write(secrets.join("id_ed25519"), "key").unwrap();
        let scratch = home.path().join("scratch");
        fs::create_dir(&scratch).unwrap();
        symlink(&secrets, scratch.join("sub")).unwrap();

        let through = scratch.join("sub/id_ed25519");

        assert!(refusal(&through, &[scratch.clone(), home.path().to_owned()]).is_some());
    }

    #[test]
    fn a_root_reached_through_a_link_still_counts() {
        let real = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let home = elsewhere.path().join("home");
        symlink(real.path(), &home).unwrap();
        fs::write(real.path().join("notes.md"), "x").unwrap();

        assert_eq!(
            refusal(&home.join("notes.md"), std::slice::from_ref(&home)),
            None
        );
    }

    #[test]
    fn a_link_inside_the_root_goes_as_the_link() {
        let root = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let link = root.path().join("link");
        symlink(elsewhere.path(), &link).unwrap();

        assert_eq!(refusal(&link, &[root.path().to_owned()]), None);
    }

    #[test]
    fn dots_and_relative_paths_stay() {
        let root = tempfile::tempdir().unwrap();
        let roots = [root.path().to_owned()];

        assert!(refusal(&root.path().join("a/../b"), &roots).is_some());
        assert!(refusal(&PathBuf::from("relative/x"), &roots).is_some());
    }
}
