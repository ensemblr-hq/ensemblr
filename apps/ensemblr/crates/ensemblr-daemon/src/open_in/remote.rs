//! The command lines of an editor's SSH mode (ADR 0193): which targets have
//! one, and the address each takes. Pure, so the table is checked on every
//! platform; `linux` and `macos` put each address in their own argv.
//!
//! - VS Code, VS Code Insiders, Cursor: `--folder-uri
//!   vscode-remote://ssh-remote+<authority><path>`; they have no port form,
//!   so a port other than 22 is refused.
//! - Zed: `ssh://[<user>@]<host>[:<port>]<path>` (macOS: `zed://ssh/…`).
//!
//! The editors use the user's own `ssh` setup, not Ensemblr's askpass.

use std::fmt::Write as _;
#[cfg(any(target_os = "linux", test))]
use std::path::Path;

#[cfg(any(target_os = "linux", test))]
use ensemblr_core::desktop_entry::{self, DesktopEntry};
use ensemblr_protocol::settings::RemoteFolder;

/// An editor with an SSH mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Editor {
    Code,
    CodeInsiders,
    Cursor,
    Zed,
}

/// The editor a target id names: a desktop file id on Linux, a bundle id on
/// macOS.
pub(super) fn editor(id: &str) -> Option<Editor> {
    match id {
        "code.desktop" | "com.microsoft.VSCode" => Some(Editor::Code),
        "code-insiders.desktop" | "com.microsoft.VSCodeInsiders" => Some(Editor::CodeInsiders),
        "cursor.desktop" | "com.todesktop.230313mzl4w4u92" => Some(Editor::Cursor),
        "dev.zed.Zed.desktop" | "zed.desktop" | "dev.zed.Zed" => Some(Editor::Zed),
        _ => None,
    }
}

/// Why `remote` can't be handed to `editor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refused {
    /// A host, user or path that is no plain one.
    Malformed,
    /// The editor has no way to name a port.
    Port,
}

/// Whether `text` can stand in an address's host or user.
fn plain(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with('-')
        && text
            .chars()
            .all(|c| !c.is_control() && !c.is_whitespace() && !"/?#@%\\".contains(c))
}

/// `path` with everything but unreserved characters and `/` as `%XX`.
fn encode(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn checked(remote: &RemoteFolder) -> Result<(), Refused> {
    let user_ok = remote.user.as_deref().is_none_or(plain);
    (plain(&remote.host) && user_ok && remote.path.starts_with('/') && !remote.path.contains('\0'))
        .then_some(())
        .ok_or(Refused::Malformed)
}

/// `[<user>@]<host>`.
fn authority(remote: &RemoteFolder) -> String {
    match &remote.user {
        Some(user) => format!("{user}@{}", remote.host),
        None => remote.host.clone(),
    }
}

/// The address `editor` is given for `remote`, as one argument; the form is
/// `ssh://…`, or for `zed_scheme` Zed's `zed://ssh/…`.
///
/// # Errors
///
/// [`Refused`].
pub(super) fn address(
    editor: Editor,
    remote: &RemoteFolder,
    zed_scheme: bool,
) -> Result<String, Refused> {
    checked(remote)?;
    let path = encode(&remote.path);
    match editor {
        Editor::Zed => {
            let port = remote
                .port
                .map(|port| format!(":{port}"))
                .unwrap_or_default();
            let scheme = if zed_scheme { "zed://ssh/" } else { "ssh://" };
            Ok(format!("{scheme}{}{port}{path}", authority(remote)))
        }
        Editor::Code | Editor::CodeInsiders | Editor::Cursor => {
            if remote.port.is_some_and(|port| port != 22) {
                return Err(Refused::Port);
            }
            Ok(format!(
                "vscode-remote://ssh-remote+{}{path}",
                authority(remote)
            ))
        }
    }
}

/// The argument words that follow the program: `--folder-uri <address>`
/// for the VS Code family, the address alone for Zed.
pub(super) fn words(editor: Editor, address: String) -> Vec<String> {
    match editor {
        Editor::Zed => vec![address],
        _ => vec!["--folder-uri".to_owned(), address],
    }
}

/// The argv that opens `address` in `editor`, started as the desktop entry
/// `entry` at `file` says: its whole `Exec` line, the address where its file
/// code stood, or after it; `None` when the line names no program. The line
/// stays whole because a launcher such as `flatpak run` needs its options and
/// app id before the address.
///
/// Zed takes the address inside the code's own word, so a `--uri=%u` stays
/// one argument. The VS Code family takes `--folder-uri` and the address as
/// their own words, and only the address when the line already has the flag.
#[cfg(any(target_os = "linux", test))]
pub(super) fn entry_argv(
    editor: Editor,
    entry: &DesktopEntry,
    file: &Path,
    address: String,
) -> Option<Vec<String>> {
    let slot = "\u{1}";
    let mut argv = desktop_entry::expand_exec(entry, file, Path::new(slot));
    let at = argv
        .iter()
        .position(|word| word.contains(slot))
        .filter(|&at| at > 0)?;
    if editor == Editor::Zed {
        return Some(
            argv.iter()
                .map(|word| word.replace(slot, &address))
                .collect(),
        );
    }
    let flagged = argv.get(at - 1).is_some_and(|word| word == "--folder-uri");
    argv.splice(
        at..=at,
        words(editor, address)
            .into_iter()
            .skip(usize::from(flagged)),
    );
    Some(argv)
}

/// The command line tool inside `editor`'s app bundle, for the VS Code
/// family on macOS, as a path under the bundle; `None` for Zed.
#[cfg(target_os = "macos")]
pub(super) const fn bundle_cli(editor: Editor) -> Option<&'static str> {
    match editor {
        Editor::Code => Some("Contents/Resources/app/bin/code"),
        Editor::CodeInsiders => Some("Contents/Resources/app/bin/code-insiders"),
        Editor::Cursor => Some("Contents/Resources/app/bin/cursor"),
        Editor::Zed => None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ensemblr_core::desktop_entry::DesktopEntry;
    use ensemblr_protocol::settings::RemoteFolder;

    use super::{Editor, Refused, address, editor, entry_argv, words};

    /// A folder `path` on the host `build.example`, reached as `user` on
    /// `port` when they are given.
    fn remote(user: Option<&str>, port: Option<u16>, path: &str) -> RemoteFolder {
        RemoteFolder {
            host: "build.example".to_owned(),
            user: user.map(str::to_owned),
            port,
            path: path.to_owned(),
        }
    }

    #[test]
    fn vs_code_takes_a_folder_uri_with_the_path_percent_encoded() {
        let at = remote(Some("ada"), None, "/home/ada/my project");

        let uri = address(Editor::Code, &at, false).unwrap();

        assert_eq!(
            uri,
            "vscode-remote://ssh-remote+ada@build.example/home/ada/my%20project"
        );
        assert_eq!(
            words(Editor::Code, uri.clone()),
            ["--folder-uri", uri.as_str()]
        );
    }

    #[test]
    fn zed_takes_an_ssh_url_or_its_macos_scheme() {
        let at = remote(Some("ada"), Some(2222), "/srv/app");

        assert_eq!(
            address(Editor::Zed, &at, false).unwrap(),
            "ssh://ada@build.example:2222/srv/app"
        );
        assert_eq!(
            address(Editor::Zed, &at, true).unwrap(),
            "zed://ssh/ada@build.example:2222/srv/app"
        );
        assert_eq!(words(Editor::Zed, "x".to_owned()), ["x"]);
    }

    #[test]
    fn the_vs_code_family_has_no_port_but_the_default() {
        let odd = remote(None, Some(2222), "/a");
        let default = remote(None, Some(22), "/a");

        for editor in [Editor::Code, Editor::CodeInsiders, Editor::Cursor] {
            assert_eq!(address(editor, &odd, false), Err(Refused::Port));
            assert!(address(editor, &default, false).is_ok());
        }
    }

    #[test]
    fn a_host_user_or_path_that_could_smuggle_something_is_refused() {
        let bad = |host: &str, user: Option<&str>, path: &str| {
            let mut at = remote(user, None, path);
            host.clone_into(&mut at.host);
            address(Editor::Zed, &at, false)
        };

        assert_eq!(bad("-oProxyCommand=x", None, "/a"), Err(Refused::Malformed));
        assert_eq!(bad("a b", None, "/a"), Err(Refused::Malformed));
        assert_eq!(bad("h", Some("u@v"), "/a"), Err(Refused::Malformed));
        assert_eq!(bad("h", None, "relative"), Err(Refused::Malformed));
        assert_eq!(bad("", None, "/a"), Err(Refused::Malformed));
    }

    #[test]
    fn targets_are_known_by_desktop_file_and_bundle_id() {
        assert_eq!(editor("code.desktop"), Some(Editor::Code));
        assert_eq!(
            editor("com.todesktop.230313mzl4w4u92"),
            Some(Editor::Cursor)
        );
        assert_eq!(editor("zed.desktop"), Some(Editor::Zed));
        assert_eq!(editor("org.kde.kate.desktop"), None);
    }

    #[test]
    fn a_remote_folder_takes_the_file_codes_place_in_the_exec_line() {
        let argv = |exec: &str| {
            let entry = DesktopEntry {
                name: "Zed".to_owned(),
                exec: exec.to_owned(),
                ..DesktopEntry::default()
            };
            entry_argv(
                Editor::Zed,
                &entry,
                Path::new("zed.desktop"),
                "ssh://host/srv".to_owned(),
            )
        };

        assert_eq!(
            argv("flatpak run --command=zed --file-forwarding dev.zed.Zed @@u %U @@").unwrap(),
            [
                "flatpak",
                "run",
                "--command=zed",
                "--file-forwarding",
                "dev.zed.Zed",
                "@@u",
                "ssh://host/srv",
                "@@",
            ]
        );
        assert_eq!(argv("zeditor %U").unwrap(), ["zeditor", "ssh://host/srv"]);
        assert_eq!(argv("zeditor").unwrap(), ["zeditor", "ssh://host/srv"]);
        assert_eq!(argv("%U"), None);
        assert_eq!(
            argv("wrapper --uri=%u").unwrap(),
            ["wrapper", "--uri=ssh://host/srv"]
        );
    }

    #[test]
    fn a_folder_uri_flag_the_exec_line_already_has_is_not_doubled() {
        let entry = DesktopEntry {
            name: "Code".to_owned(),
            exec: "code --folder-uri %U".to_owned(),
            ..DesktopEntry::default()
        };

        let argv = entry_argv(
            Editor::Code,
            &entry,
            Path::new("code.desktop"),
            "vscode-remote://ssh-remote+host/srv".to_owned(),
        );

        assert_eq!(
            argv.unwrap(),
            [
                "code",
                "--folder-uri",
                "vscode-remote://ssh-remote+host/srv"
            ]
        );
    }
}
