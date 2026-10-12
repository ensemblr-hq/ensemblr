//! The files the timeline's Task created or changed: its Outputs and its
//! Work files.

use std::collections::HashSet;
use std::path::PathBuf;

use super::{Item, Timeline};

impl Timeline {
    /// Every Output, each once, in the order the Task first created or
    /// changed it. Work files aren't among them.
    pub(crate) fn outputs(&self) -> Vec<&PathBuf> {
        self.files(false)
    }

    /// Every Work file, each once, in the order the Task first created or
    /// changed it.
    pub(crate) fn work_files(&self) -> Vec<&PathBuf> {
        self.files(true)
    }

    /// Whether the Task created or changed any file, an Output or a Work
    /// file.
    pub(crate) fn has_files(&self) -> bool {
        self.items
            .iter()
            .any(|item| matches!(item, Item::Output { .. }))
    }

    /// The Work files when `work`, else the Outputs, each once.
    fn files(&self, work: bool) -> Vec<&PathBuf> {
        let mut seen = HashSet::new();
        self.items
            .iter()
            .filter_map(|item| match item {
                Item::Output {
                    path, work_file, ..
                } if *work_file == work && seen.insert(path) => Some(path),
                _ => None,
            })
            .collect()
    }
}
