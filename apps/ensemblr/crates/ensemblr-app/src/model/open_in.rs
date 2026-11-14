//! Open in's menu as plain data (phase 15, Builder B): the targets the
//! daemon found, editors first, the primary, and keys 1 to 9.

use ensemblr_client::settings::OpenTarget;

/// How many targets have a number key.
pub(crate) const KEYED: usize = 9;

/// One line of the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Entry {
    /// A target, by its place in the list, with its number key.
    Target {
        /// Its place, from 0: `OpenInTarget`'s index.
        index: u8,
        /// `1` to `9`, for the first nine.
        key: Option<char>,
        /// It is the primary.
        primary: bool,
    },
    /// A line between two kinds.
    Separator,
}

/// The menu's targets: each kind together, a line between kinds, the
/// first nine numbered.
pub(crate) fn entries(targets: &[OpenTarget], primary: Option<&str>) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut kind = None;
    for (index, target) in targets.iter().enumerate().take(usize::from(u8::MAX)) {
        if kind.is_some_and(|kind| kind != target.kind) {
            entries.push(Entry::Separator);
        }
        kind = Some(target.kind);
        entries.push(Entry::Target {
            index: u8::try_from(index).unwrap_or(u8::MAX),
            key: (index < KEYED)
                .then(|| char::from_digit(u32::try_from(index + 1).unwrap_or(0), 10))
                .flatten(),
            primary: primary == Some(target.id.as_str()),
        });
    }
    entries
}

/// The primary target: the one the daemon names, else the first.
pub(crate) fn primary<'a>(
    targets: &'a [OpenTarget],
    primary: Option<&str>,
) -> Option<&'a OpenTarget> {
    targets
        .iter()
        .find(|target| Some(target.id.as_str()) == primary)
        .or_else(|| targets.first())
}

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) mod testing {
    use std::path::PathBuf;

    use ensemblr_client::settings::OpenTarget;
    use ensemblr_core::desktop_entry::TargetKind;

    /// Five targets: three editors, a terminal and a file manager, each
    /// with an icon under `icons`.
    pub(crate) fn targets(icons: &std::path::Path) -> Vec<OpenTarget> {
        [
            (
                "code.desktop",
                "Visual Studio Code",
                TargetKind::Editor,
                "code",
            ),
            ("dev.zed.Zed.desktop", "Zed", TargetKind::Editor, "zed"),
            ("org.kde.kate.desktop", "Kate", TargetKind::Editor, "kate"),
            (
                "org.kde.konsole.desktop",
                "Konsole",
                TargetKind::Terminal,
                "konsole",
            ),
            (
                "org.kde.dolphin.desktop",
                "Dolphin",
                TargetKind::FileManager,
                "dolphin",
            ),
        ]
        .into_iter()
        .map(|(id, name, kind, icon)| OpenTarget {
            id: id.to_owned(),
            name: name.to_owned(),
            kind,
            icon: Some(PathBuf::from(icons).join(format!("{icon}.png"))),
            ssh: false,
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::testing::targets;
    use super::{Entry, entries, primary};

    #[test]
    fn the_menu_groups_kinds_and_numbers_the_first_nine() {
        let targets = targets(Path::new("/icons"));

        let entries = entries(&targets, Some("dev.zed.Zed.desktop"));

        let keys: Vec<Option<char>> = entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Target { key, .. } => Some(*key),
                Entry::Separator => None,
            })
            .collect();
        assert_eq!(
            keys,
            [Some('1'), Some('2'), Some('3'), Some('4'), Some('5')]
        );
        assert_eq!(
            entries
                .iter()
                .filter(|entry| **entry == Entry::Separator)
                .count(),
            2
        );
        assert!(matches!(entries[1], Entry::Target { primary: true, .. }));
        assert_eq!(
            primary(&targets, Some("gone.desktop")).map(|t| t.name.as_str()),
            Some("Visual Studio Code")
        );
        assert_eq!(primary(&[], None), None);
    }
}
