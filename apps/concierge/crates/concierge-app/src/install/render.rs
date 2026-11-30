//! What the AppImage installs, rendered from the files every other install
//! uses: the daemon's unit template, the app's desktop entry and its icon.
//! Nothing here touches the disk.

/// In everything the AppImage writes. Uninstalling removes only files that
/// carry it, and a start rewrites only those on its own.
pub(super) const MARKER: &str = "Installed by the Concierge AppImage";

/// The daemon's unit, the same template the Nix package and
/// `just daemon-start` fill in.
const UNIT_TEMPLATE: &str =
    include_str!("../../../concierge-daemon/systemd/concierge-daemon.service");

/// The app's desktop entry, shared with the Nix package. Its `Exec` lines
/// name the program bare, so they can be pointed at the AppImage.
const APP_ENTRY: &str =
    include_str!("../../../../../../packaging/linux/dev.ensemblr.concierge.desktop");

/// "Send to Concierge", hidden from menus, which puts the app in Open with
/// for the files it can share (ADR 0039).
const SHARE_ENTRY: &str =
    include_str!("../../../../../../packaging/linux/dev.ensemblr.concierge.share.desktop");

/// The daemon's hidden desktop entry, which the `GlobalShortcuts` portal looks
/// its app id up in for the Computer use kill switch.
const DAEMON_ENTRY: &str =
    include_str!("../../../../../../packaging/linux/dev.ensemblr.concierge.daemon.desktop");

/// The app's icon.
const ICON: &str = include_str!("../../../../../../packaging/linux/dev.ensemblr.concierge.svg");

/// The program the AppImage starts when it is run with no subcommand.
const UI_PROGRAM: &str = "concierge-app";

/// The program the AppImage starts as `<AppImage> daemon`.
const DAEMON_PROGRAM: &str = "concierge-daemon";

/// What the template's `ExecStart` holds until it is filled in.
const DAEMON_PLACEHOLDER: &str = "@daemon@";

/// What the AppImage sets when it runs without FUSE. Whatever it installs
/// starts it the same way.
pub(super) const EXTRACT_AND_RUN: &str = "APPIMAGE_EXTRACT_AND_RUN";

/// Keeps an extracted AppImage after the program it ran exits. The app, the
/// daemon and the CLI share one extraction, and without this the first to
/// exit deletes it from under the others.
const NO_CLEANUP: &str = "NO_CLEANUP";

/// The unit's `KillMode` for an AppImage that runs extracted, in place of
/// the template's `mixed`.
const EXTRACTED_KILL_MODE: &str = "\n# Extracted, the AppImage runtime stays the main process and doesn't pass\n\
     # SIGTERM on, so the whole group gets it and the daemon still stops cleanly.\n\
     KillMode=control-group\n";

/// The AppImage the installed files start.
#[derive(Debug, Clone, Copy)]
pub(super) struct Target<'a> {
    /// Its absolute path, with no control characters in it.
    pub(super) path: &'a str,
    /// The version it holds.
    pub(super) version: &'a str,
    /// It ran extracted, because the machine has no FUSE.
    pub(super) extract_and_run: bool,
}

/// A desktop entry the AppImage installs and the file name it goes under.
#[derive(Debug, Clone, Copy)]
pub(super) struct Entry {
    /// The file name in the applications directory.
    pub(super) name: &'static str,
    /// The entry as the Nix package ships it.
    template: &'static str,
}

/// The app's desktop entry, the only one also written to the autostart
/// directory.
pub(super) const APP: Entry = Entry {
    name: "dev.ensemblr.concierge.desktop",
    template: APP_ENTRY,
};

/// The desktop entries for `~/.local/share/applications`, the app's first.
pub(super) const ENTRIES: &[Entry] = &[
    APP,
    Entry {
        name: "dev.ensemblr.concierge.daemon.desktop",
        template: DAEMON_ENTRY,
    },
    Entry {
        name: "dev.ensemblr.concierge.share.desktop",
        template: SHARE_ENTRY,
    },
];

/// The icon's file name in the hicolor theme's `scalable/apps`.
pub(super) const ICON_NAME: &str = "dev.ensemblr.concierge.svg";

/// The unit's file name in the systemd user directory.
pub(super) const UNIT_NAME: &str = "concierge-daemon.service";

/// A desktop entry's `Exec` names a program the AppImage doesn't start.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the desktop entry starts `{program}`, which the AppImage doesn't hold")]
pub(crate) struct UnknownProgram {
    /// The program.
    program: String,
}

/// The daemon's unit, starting `<AppImage> daemon` so the runtime passes
/// the stable AppImage path in `APPIMAGE` to the daemon and its updater.
pub(super) fn unit(target: Target<'_>) -> String {
    let exec = format!("{} daemon", systemd_quoted(target.path));
    let mut body = without_leading_comments(UNIT_TEMPLATE).replace(DAEMON_PLACEHOLDER, &exec);
    if target.extract_and_run {
        body = body.replace(
            "[Service]\n",
            &format!("[Service]\nEnvironment={EXTRACT_AND_RUN}=1 {NO_CLEANUP}=1\n"),
        );
        body = body.replace("\nKillMode=mixed\n", EXTRACTED_KILL_MODE);
    }
    format!("{}{body}", header("#", target))
}

/// A desktop entry for the applications menu, every `Exec` pointed at the
/// AppImage.
pub(super) fn application(entry: Entry, target: Target<'_>) -> Result<String, UnknownProgram> {
    let mut out = header("#", target);
    for line in entry.template.lines() {
        out.push_str(&exec_line(line, target)?);
        out.push('\n');
    }
    Ok(out)
}

/// The login autostart entry: the app's main entry without its actions,
/// the URL scheme it handles or the files it takes, starting the app with
/// `--hidden`.
pub(super) fn autostart(entry: Entry, target: Target<'_>) -> Result<String, UnknownProgram> {
    let mut out = header("#", target);
    for line in entry
        .template
        .lines()
        .take_while(|line| !line.starts_with("[Desktop Action "))
        .filter(|line| !line.starts_with("Actions=") && !line.starts_with("MimeType="))
    {
        let line = exec_line(&without_field_codes(line), target)?;
        out.push_str(&line);
        if line.starts_with("Exec=") {
            out.push_str(" --hidden");
        }
        out.push('\n');
    }
    Ok(format!("{}\n", out.trim_end()))
}

/// The icon, with the marker in an XML comment after the declaration.
pub(super) fn icon(version: &str) -> String {
    let comment = format!("<!-- {MARKER} {version}. -->\n");
    match ICON.split_once('\n') {
        Some((first, rest)) if first.starts_with("<?xml") => format!("{first}\n{comment}{rest}"),
        _ => format!("{comment}{ICON}"),
    }
}

/// The comment the AppImage puts at the top of a file it writes. The first
/// line is the marker [`marker`] reads; the third names the AppImage, so
/// another AppImage's start can tell whether that one is still there.
fn header(comment: &str, target: Target<'_>) -> String {
    format!(
        "{comment} {MARKER} {version}. Starting the AppImage keeps this file\n\
         {comment} current; running it with --uninstall removes it.\n\
         {comment} {APPIMAGE_LABEL} {path}\n",
        version = target.version,
        path = target.path,
    )
}

/// What starts the header line that names the AppImage.
const APPIMAGE_LABEL: &str = "AppImage:";

/// What a file the AppImage wrote says about who wrote it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Marker<'a> {
    /// The version that wrote it.
    pub(super) version: &'a str,
    /// The AppImage that wrote it, where the file names one: the icon
    /// doesn't, nor do files from before it was named.
    pub(super) appimage: Option<&'a str>,
}

/// The marker of a file the AppImage wrote, or `None` for any other file.
/// Only the exact header counts: on the first line, or on the second after
/// an XML declaration. The words anywhere else, such as in a user's own
/// file that quotes them, don't make the file the AppImage's.
pub(super) fn marker(text: &str) -> Option<Marker<'_>> {
    let mut lines = text.lines();
    let first = lines.next()?;
    let line = if first.starts_with("<?xml") {
        lines.next()?
    } else {
        first
    };
    let rest = line
        .strip_prefix("# ")
        .or_else(|| line.strip_prefix("<!-- "))?
        .strip_prefix(MARKER)?
        .strip_prefix(' ')?;
    let (version, _) = rest.split_once(". ")?;
    if version.is_empty() || version.contains(char::is_whitespace) {
        return None;
    }
    let appimage = text.lines().take(3).find_map(|line| {
        line.strip_prefix("# ")?
            .strip_prefix(APPIMAGE_LABEL)?
            .strip_prefix(' ')
    });
    Some(Marker { version, appimage })
}

/// The template without the comment block that explains it to developers.
fn without_leading_comments(template: &str) -> String {
    let body: Vec<&str> = template
        .lines()
        .skip_while(|line| line.starts_with('#') || line.trim().is_empty())
        .collect();
    format!("{}\n", body.join("\n"))
}

/// `line` without the field codes, such as `%U`, its `Exec` passes; any
/// other line as it is.
fn without_field_codes(line: &str) -> String {
    let Some(command) = line.strip_prefix("Exec=") else {
        return line.to_owned();
    };
    let kept: Vec<&str> = command
        .split(' ')
        .filter(|word| !(word.len() == 2 && word.starts_with('%')))
        .collect();
    format!("Exec={}", kept.join(" "))
}

/// `line` with its `Exec` pointed at the AppImage; any other line as it is.
fn exec_line(line: &str, target: Target<'_>) -> Result<String, UnknownProgram> {
    let Some(command) = line.strip_prefix("Exec=") else {
        return Ok(line.to_owned());
    };
    let (program, arguments) = command
        .split_once(' ')
        .map_or((command, None), |(program, rest)| (program, Some(rest)));
    let subcommand = match program {
        UI_PROGRAM => "",
        DAEMON_PROGRAM => " daemon",
        other => {
            return Err(UnknownProgram {
                program: other.to_owned(),
            });
        }
    };
    let prefix = if target.extract_and_run {
        format!("env {EXTRACT_AND_RUN}=1 {NO_CLEANUP}=1 ")
    } else {
        String::new()
    };
    let arguments = arguments.map_or_else(String::new, |rest| format!(" {rest}"));
    Ok(format!(
        "Exec={prefix}{}{subcommand}{arguments}",
        desktop_quoted(target.path)
    ))
}

/// `path` as one word of a unit's `ExecStart`: quoted, with systemd's
/// specifiers and variable references escaped.
fn systemd_quoted(path: &str) -> String {
    let mut out = String::from('"');
    for character in path.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '%' => out.push_str("%%"),
            '$' => out.push_str("$$"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// `path` as one argument of a desktop entry's `Exec`. The specification
/// quotes first, then escapes the result as a string value, so a backslash
/// in the path ends up as four.
fn desktop_quoted(path: &str) -> String {
    let mut out = String::from('"');
    for character in path.chars() {
        match character {
            '"' | '`' | '$' => {
                out.push_str("\\\\");
                out.push(character);
            }
            '\\' => out.push_str("\\\\\\\\"),
            '%' => out.push_str("%%"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use crate::app::APP_ID;

    use super::{
        APP_ENTRY, DAEMON_ENTRY, ENTRIES, ICON_NAME, MARKER, Marker, Target, UnknownProgram,
        application, autostart, icon, marker, unit,
    };

    const PLAIN: Target<'static> = Target {
        path: "/home/me/Apps/EnsemblrConcierge-1.2.3-x86_64.AppImage",
        version: "1.2.3",
        extract_and_run: false,
    };

    fn exec_lines(text: &str) -> Vec<&str> {
        text.lines()
            .filter(|line| line.starts_with("Exec"))
            .collect()
    }

    #[test]
    fn the_entries_and_the_icon_go_by_the_app_ids() {
        assert_eq!(ENTRIES[0].name, format!("{APP_ID}.desktop"));
        assert_eq!(ENTRIES[1].name, format!("{APP_ID}.daemon.desktop"));
        assert_eq!(ICON_NAME, format!("{APP_ID}.svg"));
        // Windows group under the entry, and both entries show the icon.
        assert!(APP_ENTRY.contains(&format!("\nStartupWMClass={APP_ID}\n")));
        for entry in [APP_ENTRY, DAEMON_ENTRY] {
            assert!(entry.contains(&format!("\nIcon={APP_ID}\n")), "{entry}");
        }
    }

    /// Checks the daemon launch command for the release AppImage.
    #[test]
    fn the_unit_starts_the_appimage_as_the_daemon() {
        let unit = unit(PLAIN);

        assert!(unit.starts_with(&format!("# {MARKER} 1.2.3.")));
        assert!(unit.contains(
            "\nExecStart=\"/home/me/Apps/EnsemblrConcierge-1.2.3-x86_64.AppImage\" daemon\n"
        ));
        assert!(unit.contains("\nKillMode=mixed\n"));
        assert!(unit.contains("\nWantedBy=default.target\n"));
        assert!(!unit.contains("@daemon@"));
        assert!(!unit.contains("just daemon-start"));
    }

    #[test]
    fn the_unit_escapes_what_systemd_would_expand() {
        let unit = unit(Target {
            path: "/home/me/My Apps/100% \"$HOME\"\\x.AppImage",
            ..PLAIN
        });

        assert!(
            unit.contains(
                "ExecStart=\"/home/me/My Apps/100%% \\\"$$HOME\\\"\\\\x.AppImage\" daemon\n"
            ),
            "{unit}"
        );
    }

    #[test]
    fn a_unit_for_an_appimage_without_fuse_runs_it_extracted() {
        let unit = unit(Target {
            extract_and_run: true,
            ..PLAIN
        });

        assert!(unit.contains("[Service]\nEnvironment=APPIMAGE_EXTRACT_AND_RUN=1 NO_CLEANUP=1\n"));
    }

    #[test]
    fn a_unit_for_an_extracted_appimage_stops_the_whole_group() {
        let unit = unit(Target {
            extract_and_run: true,
            ..PLAIN
        });

        assert!(unit.contains("\nKillMode=control-group\n"));
        assert!(!unit.contains("KillMode=mixed"));
    }

    /// Checks the Open and Quick panel commands for the release AppImage.
    #[test]
    fn the_application_entry_points_every_exec_at_the_appimage() {
        let entry = application(ENTRIES[0], PLAIN).unwrap();

        assert_eq!(
            exec_lines(&entry),
            [
                "Exec=\"/home/me/Apps/EnsemblrConcierge-1.2.3-x86_64.AppImage\" %U",
                "Exec=\"/home/me/Apps/EnsemblrConcierge-1.2.3-x86_64.AppImage\" --quick-panel",
            ]
        );
        assert!(entry.contains("\nActions=quick-panel;\n"));
        assert!(entry.contains("\nMimeType=x-scheme-handler/concierge;\n"));
        assert!(entry.contains(MARKER));
    }

    /// Checks that file manager integrations can use the hidden Share entry.
    #[test]
    fn the_share_entry_opens_the_share_picker_and_stays_out_of_menus() {
        let entry = application(ENTRIES[2], PLAIN).unwrap();

        assert_eq!(
            exec_lines(&entry),
            ["Exec=\"/home/me/Apps/EnsemblrConcierge-1.2.3-x86_64.AppImage\" --share %U"]
        );
        assert!(entry.contains("\nNoDisplay=true\n"));
        assert!(entry.contains("\nName=Send to Concierge\n"));
    }

    /// Checks the login command and the absence of desktop actions.
    #[test]
    fn the_autostart_entry_starts_the_app_hidden_and_has_no_actions() {
        let entry = autostart(ENTRIES[0], PLAIN).unwrap();

        assert_eq!(
            exec_lines(&entry),
            ["Exec=\"/home/me/Apps/EnsemblrConcierge-1.2.3-x86_64.AppImage\" --hidden"]
        );
        assert!(!entry.contains("Actions="));
        assert!(!entry.contains("[Desktop Action"));
        assert!(!entry.contains("MimeType="));
        assert!(entry.ends_with(&format!("StartupWMClass={APP_ID}\n")));
    }

    #[test]
    fn desktop_entries_quote_and_escape_the_path_as_the_specification_says() {
        let entry = autostart(
            ENTRIES[0],
            Target {
                path: "/a b/50% `$x`\\y.AppImage",
                ..PLAIN
            },
        )
        .unwrap();

        assert_eq!(
            exec_lines(&entry),
            ["Exec=\"/a b/50%% \\\\`\\\\$x\\\\`\\\\\\\\y.AppImage\" --hidden"]
        );
    }

    /// Checks that an unpacked AppImage keeps extract mode at login.
    #[test]
    fn desktop_entries_for_an_appimage_without_fuse_run_it_extracted() {
        let entry = autostart(
            ENTRIES[0],
            Target {
                extract_and_run: true,
                ..PLAIN
            },
        )
        .unwrap();

        assert_eq!(
            exec_lines(&entry),
            [
                "Exec=env APPIMAGE_EXTRACT_AND_RUN=1 NO_CLEANUP=1 \"/home/me/Apps/EnsemblrConcierge-1.2.3-x86_64.AppImage\" --hidden"
            ]
        );
    }

    /// Checks that the hidden daemon entry runs the AppImage in daemon mode.
    #[test]
    fn the_daemons_entry_starts_the_appimage_as_the_daemon() {
        let entry = application(ENTRIES[1], PLAIN).unwrap();

        assert_eq!(
            exec_lines(&entry),
            ["Exec=\"/home/me/Apps/EnsemblrConcierge-1.2.3-x86_64.AppImage\" daemon"]
        );
        assert!(entry.contains("\nNoDisplay=true\n"));
    }

    #[test]
    fn an_entry_starting_a_program_the_appimage_lacks_is_refused() {
        let entry = super::Entry {
            name: "x.desktop",
            template: "[Desktop Entry]\nExec=firefox %u\n",
        };

        assert_eq!(
            application(entry, PLAIN),
            Err(UnknownProgram {
                program: "firefox".to_owned()
            })
        );
    }

    #[test]
    fn the_icon_carries_the_marker_and_stays_an_xml_document() {
        let icon = icon("1.2.3");

        assert!(icon.starts_with("<?xml"));
        assert!(icon.lines().nth(1).unwrap().contains(MARKER));
        assert!(icon.contains("<svg"));
    }

    #[test]
    fn every_file_the_appimage_writes_carries_a_marker_naming_its_version() {
        assert_eq!(
            marker(&unit(PLAIN)),
            Some(Marker {
                version: "1.2.3",
                appimage: Some(PLAIN.path),
            })
        );
        assert_eq!(
            marker(&icon("1.2.3")),
            Some(Marker {
                version: "1.2.3",
                appimage: None,
            })
        );
        let entry = application(ENTRIES[0], PLAIN).unwrap();
        assert_eq!(marker(&entry).map(|found| found.version), Some("1.2.3"));
    }

    #[test]
    fn the_marker_words_anywhere_but_the_header_dont_count() {
        let quoted = format!("[Service]\n# {MARKER} 1.2.3. Copied from elsewhere\n");
        let prose = format!("Description=Not {MARKER} 1.2.3. at all\n");
        let unversioned = format!("# {MARKER}. Starting the AppImage\n");
        for text in [quoted, prose, unversioned] {
            assert_eq!(marker(&text), None, "{text}");
        }
    }
}
