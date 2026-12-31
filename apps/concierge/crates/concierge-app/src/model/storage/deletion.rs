//! What the question before deleting a Task says goes with it (ADR 0051):
//! its Scratch and its Claude Code session, which the daemon moves to the
//! trash, and the files it created outside its Scratch, which stay unless
//! the user picks them one by one.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use concierge_client::{StorageItem, StorageItemKind, TaskStorage};
use concierge_core::OutputChange;

use crate::words::{tr, tr_with};
use concierge_client::readable_size as size;

/// What goes when the Task goes, as its storage says.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Deletion {
    /// The bytes its Scratch takes, when it has one on disk.
    pub(crate) scratch: Option<u64>,
    /// The bytes its Claude Code files take, when there are any.
    pub(crate) session: Option<u64>,
    /// The bytes its Codex rollout and state directory take, when there
    /// are any.
    pub(crate) codex: Option<u64>,
    /// The bytes its Pi session directory takes, when it has one.
    pub(crate) pi: Option<u64>,
    /// The bytes its Muse Code session and state directory take, when there
    /// are any.
    pub(crate) muse: Option<u64>,
    /// The files it created outside its Scratch that are still there and
    /// may go to the trash, by path. Files it changed, such as a
    /// `~/.bashrc` Claude edited, are never offered: they were the user's
    /// before.
    pub(crate) elsewhere: Vec<StorageItem>,
}

impl Deletion {
    /// What deleting `task` would take: the size of each kind of its data that
    /// is still there, and the removable files it created outside its Scratch.
    /// Returns them as a [`Deletion`].
    pub(crate) fn of(task: &TaskStorage) -> Self {
        let there = || task.items.iter().filter(|item| item.exists);
        let added = |kind: fn(&StorageItem) -> bool| {
            let mut found = there().filter(|item| kind(item)).peekable();
            found
                .peek()
                .is_some()
                .then(|| found.map(|item| item.size).sum())
        };
        Self {
            scratch: added(|item| matches!(item.kind, StorageItemKind::Scratch { .. })),
            session: added(|item| matches!(item.kind, StorageItemKind::ClaudeCode)),
            codex: added(|item| matches!(item.kind, StorageItemKind::Codex)),
            pi: added(|item| matches!(item.kind, StorageItemKind::Pi)),
            muse: added(|item| matches!(item.kind, StorageItemKind::Muse)),
            elsewhere: there()
                .filter(|item| {
                    item.removable
                        && matches!(
                            item.kind,
                            StorageItemKind::Output {
                                change: OutputChange::Created,
                                in_scratch: false,
                            }
                        )
                })
                .cloned()
                .collect(),
        }
    }
}

/// What deleting a Task says goes with it: from `deletion` when its storage
/// was read, else in general; then `note` when the Task is a Run.
pub(crate) fn description(deletion: Option<&Deletion>, note: Option<&str>) -> String {
    let goes = deletion.map_or_else(
        || tr("settings-m-storage-deletion-general").to_owned(),
        |deletion| {
            let moved: Vec<String> = [
                deletion.scratch.map(|bytes| {
                    tr_with(
                        "settings-m-storage-deletion-scratch",
                        &[("size", size(bytes).into())],
                    )
                }),
                deletion.session.map(|bytes| {
                    tr_with(
                        "settings-m-storage-deletion-claude",
                        &[("size", size(bytes).into())],
                    )
                }),
                deletion.codex.map(|bytes| {
                    tr_with(
                        "settings-m-storage-deletion-codex",
                        &[("size", size(bytes).into())],
                    )
                }),
                deletion.pi.map(|bytes| {
                    tr_with(
                        "settings-m-storage-deletion-pi",
                        &[("size", size(bytes).into())],
                    )
                }),
                deletion.muse.map(|bytes| {
                    tr_with(
                        "settings-m-storage-deletion-muse",
                        &[("size", size(bytes).into())],
                    )
                }),
            ]
            .into_iter()
            .flatten()
            .collect();
            let moved = match moved.as_slice() {
                [] => tr("settings-m-storage-deletion-nothing").to_owned(),
                [one] => tr_with(
                    "settings-m-storage-deletion-one",
                    &[("what", one.as_str().into())],
                ),
                [first, second, ..] => tr_with(
                    "settings-m-storage-deletion-two",
                    &[
                        ("first", first.as_str().into()),
                        ("second", second.as_str().into()),
                    ],
                ),
            };
            if deletion.elsewhere.is_empty() {
                moved
            } else {
                tr_with(
                    "settings-m-storage-deletion-with-outputs",
                    &[("moved", moved.into())],
                )
            }
        },
    );
    match note {
        Some(note) => ensemblr_lang::join_sentences(&[&goes, note]),
        None => goes,
    }
}

/// The Outputs the user checked to go to the trash with the Task. None at
/// first: they are the user's files.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Picked(BTreeSet<PathBuf>);

impl Picked {
    /// Checks or unchecks `path`.
    pub(crate) fn set(&mut self, path: &Path, checked: bool) {
        if checked {
            self.0.insert(path.to_owned());
        } else {
            self.0.remove(path);
        }
    }

    pub(crate) fn contains(&self, path: &Path) -> bool {
        self.0.contains(path)
    }

    /// The checked paths, in order.
    pub(crate) fn paths(&self) -> Vec<PathBuf> {
        self.0.iter().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use concierge_client::{StorageItem, StorageItemKind, TaskStorage};
    use concierge_core::OutputChange;

    use super::{Deletion, Picked, description};

    fn item(path: &str, kind: StorageItemKind, exists: bool, size: u64) -> StorageItem {
        StorageItem {
            path: PathBuf::from(path),
            kind,
            exists,
            directory: false,
            size,
            removable: true,
            cleanup: false,
        }
    }

    fn output(path: &str, in_scratch: bool, exists: bool) -> StorageItem {
        let kind = StorageItemKind::Output {
            change: OutputChange::Created,
            in_scratch,
        };
        item(path, kind, exists, 400)
    }

    fn changed(path: &str) -> StorageItem {
        let kind = StorageItemKind::Output {
            change: OutputChange::Changed,
            in_scratch: false,
        };
        item(path, kind, true, 400)
    }

    fn task(items: Vec<StorageItem>) -> TaskStorage {
        TaskStorage {
            id: "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap(),
            title: Some("Receipts".to_owned()),
            project: None,
            project_name: None,
            created: 0,
            last_activity: 0,
            deleted: None,
            size: 0,
            items,
            removable_from_server: false,
        }
    }

    #[test]
    fn only_files_it_created_outside_the_scratch_that_may_go_are_offered() {
        let kept = StorageItem {
            removable: false,
            ..output("/etc/created.conf", false, true)
        };
        let deletion = Deletion::of(&task(vec![
            item(
                "/s",
                StorageItemKind::Scratch { attachments: 0 },
                true,
                2_100,
            ),
            output("/s/report.md", true, true),
            output("/home/ada/notes.md", false, true),
            output("/home/ada/gone.md", false, false),
            changed("/home/ada/.bashrc"),
            kept,
            item("/c.jsonl", StorageItemKind::ClaudeCode, true, 48_000),
        ]));

        assert_eq!(deletion.scratch, Some(2_100));
        assert_eq!(deletion.session, Some(48_000));
        let offered: Vec<_> = deletion.elsewhere.iter().map(|item| &item.path).collect();
        assert_eq!(offered, [Path::new("/home/ada/notes.md")]);
    }

    #[test]
    fn a_muse_task_says_its_session_goes() {
        let deletion = Deletion::of(&task(vec![
            item("/m/1", StorageItemKind::Muse, true, 1_000),
            item("/m/2", StorageItemKind::Muse, true, 1_100),
        ]));

        assert_eq!(deletion.muse, Some(2_100));
        assert!(description(Some(&deletion), None).contains("its Muse Code session (2.1 KB)"));
    }

    #[test]
    fn the_description_names_what_goes_with_its_size() {
        let deletion = Deletion::of(&task(vec![
            item(
                "/s",
                StorageItemKind::Scratch { attachments: 0 },
                true,
                2_100,
            ),
            item("/c.jsonl", StorageItemKind::ClaudeCode, true, 48_000),
        ]));

        assert_eq!(
            description(Some(&deletion), None),
            "Its conversation goes, and its Scratch (2.1 KB) and its Claude Code session \
             (48 KB) move to the trash."
        );
    }

    #[test]
    fn a_codex_tasks_files_are_named_as_its_codex_session() {
        let deletion = Deletion::of(&task(vec![
            item(
                "/s",
                StorageItemKind::Scratch { attachments: 0 },
                true,
                2_100,
            ),
            item("/r.jsonl", StorageItemKind::Codex, true, 48_000),
            item("/state", StorageItemKind::Codex, true, 2_000),
        ]));

        assert_eq!(deletion.session, None);
        assert_eq!(
            description(Some(&deletion), None),
            "Its conversation goes, and its Scratch (2.1 KB) and its Codex session \
             (50 KB) move to the trash."
        );
    }

    #[test]
    fn a_pi_tasks_session_directory_is_named_as_its_pi_session() {
        let deletion = Deletion::of(&task(vec![
            item(
                "/s",
                StorageItemKind::Scratch { attachments: 0 },
                true,
                2_100,
            ),
            item("/concierge-1", StorageItemKind::Pi, true, 12_000),
        ]));

        assert_eq!(deletion.session, None);
        assert_eq!(
            description(Some(&deletion), None),
            "Its conversation goes, and its Scratch (2.1 KB) and its Pi session \
             (12 KB) move to the trash."
        );
    }

    #[test]
    fn without_its_storage_the_description_is_the_general_one_with_the_run_note() {
        let text = description(None, Some("Run history keeps the Run."));

        assert!(text.starts_with("Its conversation goes, and its Scratch"));
        assert!(text.ends_with("Run history keeps the Run."));
    }

    #[test]
    fn files_elsewhere_are_mentioned_and_start_unchecked() {
        let deletion = Deletion::of(&task(vec![output("/home/ada/notes.md", false, true)]));
        let text = description(Some(&deletion), None);
        let mut picked = Picked::default();

        assert!(text.contains("They stay unless you check them"));
        assert_eq!(picked.paths(), Vec::<PathBuf>::new());
        picked.set(Path::new("/home/ada/notes.md"), true);
        assert!(picked.contains(Path::new("/home/ada/notes.md")));
        picked.set(Path::new("/home/ada/notes.md"), false);
        assert_eq!(picked.paths(), Vec::<PathBuf>::new());
    }
}
