//! The `.desktop` files Open in finds its editors, terminals and file
//! managers from on Linux (phase 15 §1.12; Ensemblr 0.2 ADR 0028; the
//! freedesktop Desktop Entry specification): parsed, classified, and their
//! `Exec` line expanded for one path. The daemon reads the files and
//! launches; this is the pure part.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// What an Open in target is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetKind {
    /// A text editor or an IDE.
    Editor,
    /// A terminal emulator.
    Terminal,
    /// A file manager.
    FileManager,
}

/// The `[Desktop Entry]` group of one file, the keys Open in reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DesktopEntry {
    /// `Name`, unlocalized.
    pub name: String,
    /// `Exec`, as written.
    pub exec: String,
    /// `Icon`: a theme icon's name or an absolute path.
    pub icon: Option<String>,
    /// `Categories`.
    pub categories: Vec<String>,
    /// `NoDisplay=true`.
    pub no_display: bool,
    /// `Hidden=true`.
    pub hidden: bool,
    /// `TryExec`.
    pub try_exec: Option<String>,
    /// `Terminal=true`: it runs inside a terminal.
    pub terminal: bool,
}

/// The entry `text` holds, if it is an application entry Open in can use:
/// `Type=Application` (or no `Type`) with a `Name` and an `Exec`. Hidden
/// and `NoDisplay` entries come back marked, for the caller to skip.
#[must_use]
pub fn parse(text: &str) -> Option<DesktopEntry> {
    let mut entry = DesktopEntry::default();
    let mut in_group = false;
    let mut application = true;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            // Only the first group's keys count; actions come after it.
            if in_group {
                break;
            }
            in_group = line == "[Desktop Entry]";
            continue;
        }
        if !in_group || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = unescape(value.trim());
        match key.trim() {
            "Type" => application = value == "Application",
            "Name" => entry.name = value,
            "Exec" => entry.exec = value,
            "Icon" => entry.icon = Some(value).filter(|icon| !icon.is_empty()),
            "Categories" => {
                entry.categories = value
                    .split(';')
                    .filter(|category| !category.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
            "NoDisplay" => entry.no_display = value == "true",
            "Hidden" => entry.hidden = value == "true",
            "TryExec" => entry.try_exec = Some(value).filter(|program| !program.is_empty()),
            "Terminal" => entry.terminal = value == "true",
            _ => {}
        }
    }
    (application && !entry.name.is_empty() && !entry.exec.is_empty()).then_some(entry)
}

/// A value with the specification's escapes undone: `\s` a space, `\n`,
/// `\t`, `\r`, `\\`.
fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

/// What `entry` is, by its categories: `TextEditor`, `IDE` or a git client's
/// `RevisionControl` an editor, `TerminalEmulator` a terminal,
/// `FileManager` a file manager; anything else none. `Development` alone
/// isn't an editor: Linear, Figma, Bruno and keyboard configurators carry
/// it and can't open a folder.
#[must_use]
pub fn classify(entry: &DesktopEntry) -> Option<TargetKind> {
    let has = |wanted: &str| entry.categories.iter().any(|category| category == wanted);
    if has("TerminalEmulator") {
        Some(TargetKind::Terminal)
    } else if has("FileManager") {
        Some(TargetKind::FileManager)
    } else if has("TextEditor") || has("IDE") || has("RevisionControl") {
        Some(TargetKind::Editor)
    } else {
        None
    }
}

/// `exec`'s argv to open `path`: `%f %F %u %U` become the path, `%i`
/// `--icon <icon>` when there is one, `%c` the name, `%k` the file's
/// location, `%%` a percent sign; a line with no file code gets the path
/// appended.
#[must_use]
pub fn expand_exec(entry: &DesktopEntry, file: &Path, path: &Path) -> Vec<String> {
    let (mut argv, took_path) = expand(entry, file, Some(path));
    if !took_path {
        argv.push(path.to_string_lossy().into_owned());
    }
    argv
}

/// `exec`'s argv with no file at all: its file codes expand to nothing.
/// What a terminal runs another program with, after its `-e`.
#[must_use]
pub fn exec_words(entry: &DesktopEntry, file: &Path) -> Vec<String> {
    expand(entry, file, None).0
}

/// `exec`'s words with the codes expanded, the file codes to `path`, and
/// whether one was there.
fn expand(entry: &DesktopEntry, file: &Path, path: Option<&Path>) -> (Vec<String>, bool) {
    let path_text = path.map(|path| path.to_string_lossy());
    let mut argv = Vec::new();
    let mut took_path = false;
    for word in split(&entry.exec) {
        if word == "%i" {
            if let Some(icon) = &entry.icon {
                argv.extend(["--icon".to_owned(), icon.clone()]);
            }
            continue;
        }
        let mut out = String::with_capacity(word.len());
        let mut chars = word.chars();
        while let Some(c) = chars.next() {
            if c != '%' {
                out.push(c);
                continue;
            }
            match chars.next() {
                Some('f' | 'F' | 'u' | 'U') => {
                    out.push_str(path_text.as_deref().unwrap_or_default());
                    took_path = true;
                }
                Some('c') => out.push_str(&entry.name),
                Some('k') => out.push_str(&file.to_string_lossy()),
                Some('%') => out.push('%'),
                // `%d %D %n %N %v %m` are deprecated and `%i` mid-word
                // has nowhere to go: they expand to nothing.
                Some(_) | None => {}
            }
        }
        // A word that was only a code expanding to nothing goes.
        if !out.is_empty() || !word.starts_with('%') {
            argv.push(out);
        }
    }
    (argv, took_path)
}

/// `exec` split into words as the specification quotes them: double
/// quotes group, and inside them a backslash escapes `"`, `` ` ``, `$`
/// and itself.
fn split(exec: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut started = false;
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            '\\' if quoted => word.extend(chars.next()),
            c if c.is_whitespace() && !quoted => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            c => {
                word.push(c);
                started = true;
            }
        }
    }
    if started {
        words.push(word);
    }
    words
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{DesktopEntry, TargetKind, classify, exec_words, expand_exec, parse};

    const CODE: &str = "[Desktop Entry]
Name=Visual Studio Code
Name[de]=Visual Studio Code (de)
Comment=Code Editing. Redefined.
Exec=/usr/share/code/code %F
Icon=vscode
Type=Application
Categories=TextEditor;Development;IDE;
Keywords=vscode;

[Desktop Action new-empty-window]
Name=New Empty Window
Exec=/usr/share/code/code --new-window %F
";

    fn entry(exec: &str) -> DesktopEntry {
        DesktopEntry {
            name: "Thing".to_owned(),
            exec: exec.to_owned(),
            icon: Some("thing".to_owned()),
            ..DesktopEntry::default()
        }
    }

    fn expanded(exec: &str) -> Vec<String> {
        expand_exec(
            &entry(exec),
            Path::new("/apps/thing.desktop"),
            Path::new("/work/my repo"),
        )
    }

    #[test]
    fn an_entry_reads_its_own_group_only() {
        let code = parse(CODE).unwrap();

        assert_eq!(code.name, "Visual Studio Code");
        assert_eq!(code.exec, "/usr/share/code/code %F");
        assert_eq!(code.icon.as_deref(), Some("vscode"));
        assert_eq!(code.categories, ["TextEditor", "Development", "IDE"]);
        assert!(!code.terminal && !code.no_display && !code.hidden);
        assert_eq!(classify(&code), Some(TargetKind::Editor));
    }

    #[test]
    fn what_open_in_cant_use_is_none() {
        assert_eq!(
            parse("[Desktop Entry]\nType=Link\nName=A\nURL=https://a\n"),
            None
        );
        assert_eq!(parse("[Desktop Entry]\nName=No exec\n"), None);
        assert_eq!(parse("[Other Group]\nName=A\nExec=a\n"), None);
        let hidden = parse("[Desktop Entry]\nName=A\nExec=a\nHidden=true\nNoDisplay=true\n");
        assert!(hidden.is_some_and(|entry| entry.hidden && entry.no_display));
    }

    #[test]
    fn categories_pick_the_kind() {
        let of = |categories: &str| {
            let text = format!("[Desktop Entry]\nName=A\nExec=a\nCategories={categories}\n");
            parse(&text).and_then(|entry| classify(&entry))
        };

        assert_eq!(
            of("Qt;KDE;System;TerminalEmulator;"),
            Some(TargetKind::Terminal)
        );
        assert_eq!(
            of("GNOME;GTK;Utility;Core;FileManager;"),
            Some(TargetKind::FileManager)
        );
        assert_eq!(
            of("GNOME;GTK;Utility;TextEditor;"),
            Some(TargetKind::Editor)
        );
        assert_eq!(of("Development;IDE;"), Some(TargetKind::Editor));
        // Sublime Merge: a git client opens the repository too.
        assert_eq!(of("Development;RevisionControl;"), Some(TargetKind::Editor));
        // Apps that only say Development can't open a repository.
        assert_eq!(of("Development;"), None);
        assert_eq!(of("Development;Office;"), None);
        assert_eq!(of("Graphics;Development;"), None);
        assert_eq!(of("AudioVideo;Player;"), None);
    }

    #[test]
    fn exec_field_codes_expand_to_the_path() {
        assert_eq!(expanded("code %F"), ["code", "/work/my repo"]);
        assert_eq!(expanded("zed %U"), ["zed", "/work/my repo"]);
        assert_eq!(
            expanded("ghostty --working-directory=%f"),
            ["ghostty", "--working-directory=/work/my repo"]
        );
        assert_eq!(
            expanded("nautilus --new-window"),
            ["nautilus", "--new-window", "/work/my repo"]
        );
        assert_eq!(
            expanded("app %i --class %c %k 100%% %d %f"),
            [
                "app",
                "--icon",
                "thing",
                "--class",
                "Thing",
                "/apps/thing.desktop",
                "100%",
                "/work/my repo"
            ]
        );
        assert_eq!(
            expanded(r#""/opt/My App/bin/app" "--title=a \"b\"" %F"#),
            ["/opt/My App/bin/app", r#"--title=a "b""#, "/work/my repo"]
        );
    }

    #[test]
    fn a_program_run_in_a_terminal_loses_its_file_codes() {
        let words = exec_words(&entry("nvim %F --cmd x"), Path::new("/apps/nvim.desktop"));

        assert_eq!(words, ["nvim", "--cmd", "x"]);
    }

    #[test]
    fn values_lose_their_escapes() {
        let text = "[Desktop Entry]\nName=Two\\sWords\nExec=a\n";

        assert_eq!(parse(text).unwrap().name, "Two Words");
    }
}
