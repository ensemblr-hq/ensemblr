//! What Open does with a file a Task shows: an Output, an Attachment, a file
//! Claude read, wrote or edited. Claude made most of them, so they are
//! untrusted, and Open never hands one to the desktop to run.

use std::path::Path;

/// What Open does with a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Opening {
    /// Opens it in the app the desktop picks for its type.
    DefaultApp,
    /// Shows it selected in its folder instead. It is a program, a script
    /// or a launcher, and the app the desktop picks for one may run it.
    /// The user can still pick an app for it themselves.
    ShowInFolder,
}

/// The extensions, in lower case, of files that run when the desktop's
/// default app for them opens them, or install something:
///
/// - launchers and programs: `.desktop`, `.AppImage`, Wine's Windows
///   programs, macOS bundles and Java archives;
/// - packages a desktop's software centre installs, running their scripts;
/// - scripts for a shell or an interpreter, which a desktop may hand to
///   the interpreter rather than to an editor;
/// - systemd units and Flatpak references, which start or install
///   something.
const RUNNABLE: [&str; 63] = [
    // Launchers and programs.
    "desktop",
    "appimage",
    "run",
    "bin",
    "elf",
    "out",
    "exe",
    "msi",
    "com",
    "scr",
    "pif",
    "cpl",
    "lnk",
    "url",
    "app",
    "command",
    "tool",
    "jar",
    "jnlp",
    // Packages.
    "deb",
    "rpm",
    "snap",
    "flatpak",
    "flatpakref",
    "flatpakrepo",
    "pkg",
    "dmg",
    // Shell scripts.
    "sh",
    "bash",
    "zsh",
    "ksh",
    "csh",
    "tcsh",
    "fish",
    // Windows scripts.
    "bat",
    "cmd",
    "ps1",
    "psm1",
    "vbs",
    "vbe",
    "js",
    "jse",
    "wsf",
    "wsh",
    "hta",
    "reg",
    // Interpreters' scripts.
    "py",
    "pyw",
    "pyc",
    "pl",
    "rb",
    "php",
    "lua",
    "tcl",
    "mjs",
    "cjs",
    "awk",
    "applescript",
    "scpt",
    "workflow",
    // Units and references that start or install something.
    "service",
    "timer",
    "socket",
];

impl Opening {
    /// What Open does with the file at `path`, given whether it has an
    /// executable bit set. Only the name is read: the caller looks at the
    /// file.
    #[must_use]
    pub fn for_file(path: &Path, executable: bool) -> Self {
        if executable || is_runnable(path) {
            Self::ShowInFolder
        } else {
            Self::DefaultApp
        }
    }
}

/// Whether `path`'s name marks a program, a script or a launcher.
fn is_runnable(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            RUNNABLE
                .iter()
                .any(|runnable| runnable.eq_ignore_ascii_case(extension))
        })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::Opening;

    fn opening(path: &str) -> Opening {
        Opening::for_file(Path::new(path), false)
    }

    #[test]
    fn documents_and_pictures_open_in_the_default_app() {
        for path in [
            "/s/report.pdf",
            "/s/notes.md",
            "/s/table.csv",
            "/s/screenshot.png",
            "/s/README",
            "/s/archive.tar.gz",
        ] {
            assert_eq!(opening(path), Opening::DefaultApp, "{path}");
        }
    }

    #[test]
    fn launchers_scripts_and_programs_show_in_their_folder() {
        for path in [
            "/s/launch.desktop",
            "/s/build.sh",
            "/s/Tool.AppImage",
            "/s/setup.exe",
            "/s/run.command",
            "/s/Thing.app",
            "/s/clean.py",
            "/s/install.ps1",
            "/s/start.BAT",
            "/s/sync.service",
            "/s/app.flatpakref",
            "/s/tool.jar",
        ] {
            assert_eq!(opening(path), Opening::ShowInFolder, "{path}");
        }
    }

    #[test]
    fn an_executable_file_shows_in_its_folder_whatever_its_name() {
        assert_eq!(
            Opening::for_file(Path::new("/s/notes.txt"), true),
            Opening::ShowInFolder
        );
        assert_eq!(
            Opening::for_file(Path::new("/s/configure"), true),
            Opening::ShowInFolder
        );
    }

    #[test]
    fn only_the_last_extension_counts() {
        assert_eq!(opening("/s/notes.sh.txt"), Opening::DefaultApp);
        assert_eq!(opening("/s/notes.txt.sh"), Opening::ShowInFolder);
        assert_eq!(opening("/s/.bashrc"), Opening::DefaultApp);
    }
}
