//! The CLI inside the macOS app bundle.

use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The app bundle around `executable`, a file under its `Contents/MacOS`.
/// Both macOS bundle layouts are activated through Launch Services.
pub(crate) fn mac_bundle(executable: &Path) -> Option<&Path> {
    let macos = executable.parent().filter(|path| path.ends_with("MacOS"))?;
    let contents = macos.parent().filter(|path| path.ends_with("Contents"))?;
    contents
        .parent()
        .filter(|path| path.extension().is_some_and(|ext| ext == "app"))
}

/// The file in an app bundle that `started` leads to, when `started` is
/// another path to it, such as a symbolic link. `None` for the file's own
/// path, a file outside a bundle and a link that can't be resolved.
fn real_in_bundle(started: &Path) -> Option<PathBuf> {
    let real = std::fs::canonicalize(started).ok()?;
    (real != started && mac_bundle(&real).is_some()).then_some(real)
}

/// Runs this CLI again from its own file in the app bundle, when it was
/// started through a symbolic link: the same arguments, environment,
/// standard streams and process, so signals and the exit code are the second
/// run's.
///
/// Returns when there is nothing to do, or the file can't be run, and the
/// CLI goes on as it is.
///
/// # Remarks
///
/// macOS takes a program's app bundle from the path it was started by, so
/// through a link the CLI isn't the app's and would start its daemon outside
/// the app's launchd agent. It can't loop: the second run's path is the
/// resolved one, which resolves to itself.
pub(crate) fn rejoin_bundle() {
    let Some(real) = std::env::current_exe()
        .ok()
        .and_then(|started| real_in_bundle(&started))
    else {
        return;
    };
    let mut arguments = std::env::args_os();
    let mut command = Command::new(&real);
    if let Some(name) = arguments.next() {
        command.arg0(name);
    }
    let error = command.args(arguments).exec();
    eprintln!(
        "ensemblr: couldn't start again from {}: {error}",
        real.display()
    );
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;
    use std::path::Path;

    use super::{mac_bundle, real_in_bundle};

    #[test]
    fn the_bundle_around_the_cli_is_found() {
        let bundle = Path::new("/Applications/Ensemblr Preview.app");
        for cli in ["ensemblr-cli", "ensemblr"] {
            assert_eq!(
                mac_bundle(&bundle.join("Contents/MacOS").join(cli)),
                Some(bundle)
            );
        }
        assert_eq!(mac_bundle(Path::new("/bin/ensemblr")), None);
    }

    #[test]
    fn only_another_path_to_a_bundled_file_is_resolved() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap();
        let macos = root.join("Ensemblr.app/Contents/MacOS");
        std::fs::create_dir_all(&macos).unwrap();
        let cli = macos.join("ensemblr-cli");
        let plain = root.join("plain");
        std::fs::write(&cli, "").unwrap();
        std::fs::write(&plain, "").unwrap();
        let link = root.join("ensemblr");
        symlink(&cli, &link).unwrap();
        let relative = root.join("again");
        symlink("ensemblr", &relative).unwrap();
        let outside = root.join("other");
        symlink(&plain, &outside).unwrap();
        let broken = root.join("broken");
        symlink(root.join("gone"), &broken).unwrap();

        assert_eq!(real_in_bundle(&link), Some(cli.clone()));
        assert_eq!(real_in_bundle(&relative), Some(cli.clone()));
        assert_eq!(real_in_bundle(&cli), None);
        assert_eq!(real_in_bundle(&outside), None);
        assert_eq!(real_in_bundle(&broken), None);
    }
}
