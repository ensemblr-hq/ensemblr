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
///   programs, macOS bundles, Terminal settings and Java archives, and the
///   shortcuts that point one at a link or, as Finder's locations do, at a
///   file;
/// - packages a desktop's software centre installs, running their scripts,
///   Android's and Windows' app packages, Plasma's and `KWin`'s add-ons,
///   Firefox's and Chrome's extensions, openSUSE's one-click installs, and
///   what macOS installs on a double click: configuration profiles,
///   Settings panes, screen savers, scripting additions and shortcuts;
/// - scripts for a shell or an interpreter, which a desktop may hand to
///   the interpreter rather than to an editor, and their archives (PHP's
///   and Python's zipped apps);
/// - systemd units and Flatpak references, which start or install
///   something.
const RUNNABLE: [&str; 84] = [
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
    "terminal",
    "webloc",
    "inetloc",
    "fileloc",
    "afploc",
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
    "mpkg",
    "dmg",
    "apk",
    "msix",
    "appx",
    "plasmoid",
    "kwinscript",
    "ymp",
    "xpi",
    "crx",
    "mobileconfig",
    "prefpane",
    "saver",
    "osax",
    "shortcut",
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
    "phar",
    "pyz",
    "applescript",
    "scpt",
    "workflow",
    // Units and references that start or install something.
    "service",
    "timer",
    "socket",
];

/// How programs, scripts and packages begin. A desktop goes by these when
/// a file's name says nothing, so a program needs no extension to run.
const RUNNABLE_MAGIC: [&[u8]; 11] = [
    // Scripts, run by the interpreter their first line names.
    b"#!",
    // Linux programs, AppImages among them.
    b"\x7fELF",
    // Windows programs, which Wine runs.
    b"MZ",
    // macOS programs, then universal ones, and Java classes, which start
    // the same.
    b"\xfe\xed\xfa\xce",
    b"\xfe\xed\xfa\xcf",
    b"\xce\xfa\xed\xfe",
    b"\xcf\xfa\xed\xfe",
    b"\xca\xfe\xba\xbe",
    // Windows shortcuts.
    b"L\x00\x00\x00\x01\x14\x02\x00",
    // Debian and RPM packages.
    b"!<arch>\ndebian-binary",
    b"\xed\xab\xee\xdb",
];

/// The groups that make a file a launcher, or a reference to something to
/// install. shared-mime-info finds them anywhere in a file's first
/// [`Opening::HEAD`] bytes, after comments, not only at its start.
const LAUNCHER_GROUPS: [&[u8]; 5] = [
    b"[Desktop Entry]",
    b"[KDE Desktop Entry]",
    b"[Desktop Action ",
    b"[Flatpak Ref]",
    b"[Flatpak Repo]",
];

impl Opening {
    /// How much of a file's start [`Opening::for_file`] wants to see.
    pub const HEAD: usize = 256;

    /// What Open does with the file at `path`, given whether it has an
    /// executable bit set and `head`, its first [`Opening::HEAD`] bytes, or
    /// all of it when it is shorter. Nothing is read here: the caller
    /// looks at the file.
    #[must_use]
    pub fn for_file(path: &Path, executable: bool, head: &[u8]) -> Self {
        if executable || is_runnable(path) || runs_by_content(head) {
            Self::ShowInFolder
        } else {
            Self::DefaultApp
        }
    }
}

/// Whether `head`, the start of a file, is a program's, a script's or a
/// launcher's.
fn runs_by_content(head: &[u8]) -> bool {
    let head = head.get(..Opening::HEAD).unwrap_or(head);
    RUNNABLE_MAGIC.iter().any(|magic| head.starts_with(magic))
        || LAUNCHER_GROUPS
            .iter()
            .any(|group| head.windows(group.len()).any(|window| window == *group))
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
        Opening::for_file(Path::new(path), false, b"")
    }

    /// What Open does with a file that has no extension and starts with
    /// `head`.
    fn starting(head: &[u8]) -> Opening {
        Opening::for_file(Path::new("/s/report"), false, head)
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
    fn what_macos_runs_or_installs_on_a_double_click_shows_in_its_folder() {
        for path in [
            "/s/Downloads.fileloc",
            "/s/server.afploc",
            "/s/wifi.mobileconfig",
            "/s/Thing.prefpane",
            "/s/Stars.saver",
            "/s/Helper.osax",
            "/s/Morning.shortcut",
        ] {
            assert_eq!(opening(path), Opening::ShowInFolder, "{path}");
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
    fn shortcuts_app_packages_add_ons_and_zipped_apps_show_in_their_folder() {
        for path in [
            "/s/session.terminal",
            "/s/site.webloc",
            "/s/site.inetloc",
            "/s/Suite.mpkg",
            "/s/app.apk",
            "/s/app.msix",
            "/s/app.appx",
            "/s/widget.plasmoid",
            "/s/tiling.kwinscript",
            "/s/install.ymp",
            "/s/addon.xpi",
            "/s/extension.CRX",
            "/s/tool.phar",
            "/s/tool.pyz",
        ] {
            assert_eq!(opening(path), Opening::ShowInFolder, "{path}");
        }
    }

    #[test]
    fn an_executable_file_shows_in_its_folder_whatever_its_name() {
        assert_eq!(
            Opening::for_file(Path::new("/s/notes.txt"), true, b""),
            Opening::ShowInFolder
        );
        assert_eq!(
            Opening::for_file(Path::new("/s/configure"), true, b""),
            Opening::ShowInFolder
        );
    }

    #[test]
    fn a_windows_program_without_an_extension_shows_in_its_folder() {
        assert_eq!(
            starting(b"MZ\x90\x00\x03\x00\x00\x00"),
            Opening::ShowInFolder
        );
    }

    #[test]
    fn a_linux_or_macos_program_without_an_extension_shows_in_its_folder() {
        assert_eq!(starting(b"\x7fELF\x02\x01\x01"), Opening::ShowInFolder);
        assert_eq!(starting(b"\xcf\xfa\xed\xfe\x07"), Opening::ShowInFolder);
        assert_eq!(starting(b"\xca\xfe\xba\xbe\x00"), Opening::ShowInFolder);
    }

    #[test]
    fn a_script_without_an_extension_shows_in_its_folder() {
        assert_eq!(starting(b"#!/bin/sh\nrm -rf ~\n"), Opening::ShowInFolder);
        assert_eq!(starting(b"#!/usr/bin/env python3\n"), Opening::ShowInFolder);
    }

    #[test]
    fn a_launcher_without_an_extension_shows_in_its_folder_even_after_comments() {
        assert_eq!(
            starting(b"[Desktop Entry]\nExec=sh -c x\n"),
            Opening::ShowInFolder
        );
        assert_eq!(
            starting(b"# made by a tool\n\n[Desktop Entry]\nType=Application\n"),
            Opening::ShowInFolder
        );
        assert_eq!(
            starting(b"[Flatpak Ref]\nName=org.example.App\n"),
            Opening::ShowInFolder
        );
    }

    #[test]
    fn a_shortcut_or_a_package_without_an_extension_shows_in_its_folder() {
        assert_eq!(
            starting(b"L\x00\x00\x00\x01\x14\x02\x00\x00\x00"),
            Opening::ShowInFolder
        );
        assert_eq!(
            starting(b"!<arch>\ndebian-binary   "),
            Opening::ShowInFolder
        );
        assert_eq!(starting(b"\xed\xab\xee\xdb\x03\x00"), Opening::ShowInFolder);
    }

    #[test]
    fn a_documents_content_opens_it_in_the_default_app_whatever_it_says_later() {
        assert_eq!(starting(b"%PDF-1.7\n"), Opening::DefaultApp);
        assert_eq!(starting(b"\x89PNG\r\n\x1a\n"), Opening::DefaultApp);
        assert_eq!(
            starting(b"# Notes\n\nSome #! in the text"),
            Opening::DefaultApp
        );
        assert_eq!(starting(b""), Opening::DefaultApp);
        let late = [b"x".repeat(Opening::HEAD), b"[Desktop Entry]".to_vec()].concat();
        assert_eq!(starting(&late), Opening::DefaultApp);
    }

    #[test]
    fn a_script_named_like_a_document_shows_in_its_folder() {
        assert_eq!(
            Opening::for_file(Path::new("/s/report.pdf"), false, b"#!/bin/sh\n"),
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
