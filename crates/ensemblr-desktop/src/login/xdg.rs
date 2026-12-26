//! Linux: an XDG autostart entry (the Desktop Application Autostart
//! Specification). The entry is the choice: with it the app opens at login,
//! without it it doesn't, and nothing else remembers which. An entry a
//! desktop switched off in place, with `Hidden=true` or GNOME's
//! `X-GNOME-Autostart-enabled=false`, is off too.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::{DecidedBy, LoginItems, OpenAtLogin};

/// The user's autostart folder: `$XDG_CONFIG_HOME/autostart`, or
/// `~/.config/autostart`.
#[must_use]
pub fn directory() -> Option<PathBuf> {
    dirs::config_dir().map(|config| config.join("autostart"))
}

/// Whether a desktop switched the entry `text` off in place:
/// `Hidden=true`, which the autostart specification says makes it ignored,
/// or GNOME's `X-GNOME-Autostart-enabled=false`. Only the `[Desktop Entry]`
/// group counts.
#[must_use]
pub fn switched_off(text: &str) -> bool {
    let mut in_entry = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| in_entry) else {
            continue;
        };
        if matches!(
            (key.trim(), value.trim()),
            ("Hidden", "true") | ("X-GNOME-Autostart-enabled", "false")
        ) {
            return true;
        }
    }
    false
}

/// The entry that starts `program` with `args` at login, named `name`.
///
/// # Errors
///
/// When `program` isn't UTF-8, or the program or an argument contains a
/// control character that an entry's `Exec` can't carry.
pub fn entry(name: &str, program: &Path, args: &[&str]) -> Result<String, String> {
    let program = program
        .to_str()
        .filter(|program| !program.contains(char::is_control))
        .ok_or_else(|| format!("{} can't go in an autostart entry", program.display()))?;
    if let Some(argument) = args
        .iter()
        .find(|argument| argument.contains(char::is_control))
    {
        return Err(format!("{argument:?} can't go in an autostart entry"));
    }
    let exec = std::iter::once(program)
        .chain(args.iter().copied())
        .map(exec_argument)
        .collect::<Vec<_>>()
        .join(" ");
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\nTerminal=false\n"
    ))
}

/// `argument` as `Exec` takes it: quoted when it holds a reserved
/// character, else with a `%` doubled so it isn't a field code.
fn exec_argument(argument: &str) -> String {
    const RESERVED: [char; 18] = [
        ' ', '\t', '"', '\'', '\\', '>', '<', '~', '|', '&', ';', '$', '*', '?', '#', '(', ')', '`',
    ];
    if argument.contains(RESERVED) {
        quoted_exec_argument(argument)
    } else {
        argument.replace('%', "%%")
    }
}

/// `argument` quoted as one argument of a desktop entry's `Exec`. The
/// specification quotes first, then escapes the result as a string value, so
/// a backslash in it ends up as four; a `%` is doubled so it isn't a field
/// code.
#[must_use]
pub fn quoted_exec_argument(argument: &str) -> String {
    let mut quoted = String::from('"');
    for character in argument.chars() {
        if matches!(character, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(character);
    }
    quoted.push('"');
    quoted.replace('\\', "\\\\").replace('%', "%%")
}

/// An app whose own switch writes or removes one autostart entry.
#[derive(Debug, Clone)]
pub struct XdgAutostart {
    path: PathBuf,
    contents: String,
}

impl XdgAutostart {
    /// The entry at `path`, written with `contents` when the app is turned
    /// on (see [`entry`]).
    #[must_use]
    pub const fn new(path: PathBuf, contents: String) -> Self {
        Self { path, contents }
    }
}

impl LoginItems for XdgAutostart {
    fn read(&self) -> Result<OpenAtLogin, String> {
        let on = match fs::read_to_string(&self.path) {
            Ok(text) => !switched_off(&text),
            Err(error) if error.kind() == ErrorKind::NotFound => false,
            Err(error) => return Err(format!("{}: {error}", self.path.display())),
        };
        Ok(OpenAtLogin {
            on,
            decided_by: DecidedBy::App,
        })
    }

    fn set(&self, on: bool) -> Result<OpenAtLogin, String> {
        let failed = |error: std::io::Error| format!("{}: {error}", self.path.display());
        match (self.read()?.on, on) {
            (false, true) => write(&self.path, &self.contents).map_err(failed)?,
            (true, false) => fs::remove_file(&self.path).map_err(failed)?,
            (true, true) | (false, false) => {}
        }
        self.read()
    }
}

/// Writes `contents` to `path` whole: to a file beside it first, then
/// renamed over it.
fn write(path: &Path, contents: &str) -> std::io::Result<()> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(ErrorKind::InvalidInput.into());
    };
    fs::create_dir_all(parent)?;
    let mut temporary = std::ffi::OsString::from(".");
    temporary.push(name);
    temporary.push(".new");
    let temporary = parent.join(temporary);
    fs::write(&temporary, contents)?;
    fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_desktop_switches_an_entry_off_with_hidden_or_gnomes_key() {
        let entry = "[Desktop Entry]\nType=Application\nExec=concierge-app --hidden\n";

        assert!(!switched_off(entry));
        assert!(switched_off(&format!("{entry}Hidden=true\n")));
        assert!(switched_off(&format!(
            "{entry}X-GNOME-Autostart-enabled=false\n"
        )));
        assert!(!switched_off(&format!("{entry}Hidden=false\n")));
        assert!(!switched_off(&format!(
            "{entry}X-GNOME-Autostart-enabled=true\n"
        )));
    }

    #[test]
    fn only_the_desktop_entry_group_switches_it_off() {
        let entry = "[Desktop Entry]\nExec=concierge-app --hidden\n\n\
                     [Desktop Action quick-panel]\nHidden=true\n";

        assert!(!switched_off(entry));
    }

    #[test]
    fn an_argument_with_a_control_character_is_refused() {
        let refused = entry("App", Path::new("/usr/bin/env"), &["/home/a/E\n.AppImage"]);
        assert!(refused.is_err());
        assert!(entry("App", Path::new("/usr/bin/env"), &["/home/a/E.AppImage"]).is_ok());
    }

    #[test]
    fn exec_quotes_what_the_specification_reserves() {
        let plain = entry(
            "Ensemblr",
            Path::new("/opt/ensemblr/ensemblr-app"),
            &["--hidden"],
        );
        let spaced = entry("Ensemblr", Path::new("/home/a b/100% $x"), &[]);

        assert!(
            plain
                .unwrap()
                .contains("\nExec=/opt/ensemblr/ensemblr-app --hidden\n")
        );
        assert!(
            spaced
                .unwrap()
                .contains("\nExec=\"/home/a b/100%% \\\\$x\"\n")
        );
        assert!(entry("Ensemblr", Path::new("/a\nb"), &[]).is_err());
    }

    #[test]
    fn the_switch_writes_and_removes_its_entry() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("autostart/dev.ensemblr.app.desktop");
        let contents = entry("Ensemblr", Path::new("/bin/ensemblr-app"), &["--hidden"]).unwrap();
        let items = XdgAutostart::new(path.clone(), contents.clone());

        assert!(!items.read().unwrap().on);
        let on = items.set(true).unwrap();
        assert_eq!(
            on,
            OpenAtLogin {
                on: true,
                decided_by: DecidedBy::App
            }
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), contents);
        assert!(!items.set(false).unwrap().on);
        assert!(!path.exists());
    }

    #[test]
    fn an_entry_a_desktop_switched_off_is_written_again_when_turned_on() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("ensemblr.desktop");
        fs::write(&path, "[Desktop Entry]\nExec=old\nHidden=true\n").unwrap();
        let items = XdgAutostart::new(path.clone(), "[Desktop Entry]\nExec=new\n".to_owned());

        assert!(!items.read().unwrap().on);
        assert!(items.set(true).unwrap().on);
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "[Desktop Entry]\nExec=new\n"
        );
    }
}
