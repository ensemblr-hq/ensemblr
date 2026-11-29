//! What the Outputs panel lists: the Task's Outputs that are still where it
//! left them, and apart from them, in a section that starts folded, its Work
//! files that are. A file found gone leaves the panel and its counts, and
//! comes back if it turns up again.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::model::timeline::{Item, Timeline};
use crate::words::tr_with;

/// The files the Outputs panel lists, each once, in the order the Task first
/// created or changed them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct OutputList {
    /// The Outputs still there.
    pub(crate) outputs: Vec<PathBuf>,
    /// The Work files still there.
    pub(crate) work_files: Vec<PathBuf>,
    /// The files of both that are only on another Machine, with its name:
    /// they show where they are, with no preview and nothing to open.
    pub(crate) elsewhere: HashMap<PathBuf, String>,
}

impl OutputList {
    /// What `timeline` lists, leaving out the files in `gone`.
    pub(crate) fn of(timeline: &Timeline, gone: &HashSet<PathBuf>) -> Self {
        let there = |paths: Vec<&PathBuf>| -> Vec<PathBuf> {
            paths
                .into_iter()
                .filter(|path| !gone.contains(*path))
                .cloned()
                .collect()
        };
        Self {
            outputs: there(timeline.outputs()),
            work_files: there(timeline.work_files()),
            elsewhere: HashMap::new(),
        }
    }

    /// This list, with the files of `files` among its own marked as only on
    /// another Machine.
    pub(crate) fn with_elsewhere(mut self, files: &HashMap<PathBuf, String>) -> Self {
        self.elsewhere = self
            .outputs
            .iter()
            .chain(&self.work_files)
            .filter_map(|path| {
                files
                    .get(path)
                    .map(|machine| (path.clone(), machine.clone()))
            })
            .collect();
        self
    }

    /// Whether there is nothing to list, so the panel doesn't show.
    pub(crate) fn is_empty(&self) -> bool {
        self.outputs.is_empty() && self.work_files.is_empty()
    }

    /// The panel's rows, top to bottom: the Outputs, then, when there are
    /// Work files, their heading, and the files themselves when `work_open`.
    pub(crate) fn rows(&self, work_open: bool) -> Vec<PanelRow> {
        let heading = (!self.work_files.is_empty()).then_some(PanelRow::WorkFiles);
        let work_files = (0..self.work_files.len())
            .filter(|_| work_open)
            .map(PanelRow::WorkFile);
        (0..self.outputs.len())
            .map(PanelRow::Output)
            .chain(heading)
            .chain(work_files)
            .collect()
    }
}

/// One row of the Outputs panel. The panel draws only the rows in view, so
/// a Task with thousands of files costs no more to draw than one with ten.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PanelRow {
    /// The Output at this index of [`OutputList::outputs`].
    Output(usize),
    /// The heading that opens and folds the Work files.
    WorkFiles,
    /// The Work file at this index of [`OutputList::work_files`].
    WorkFile(usize),
}

/// The files of `gone`, found missing here, that no other Machine has
/// either: one the daemon says another Machine has stays listed, though a
/// check here may have counted it missing before the daemon said so.
pub(crate) fn gone_here(
    gone: &HashSet<PathBuf>,
    elsewhere: &HashMap<PathBuf, String>,
) -> HashSet<PathBuf> {
    gone.iter()
        .filter(|path| !elsewhere.contains_key(*path))
        .cloned()
        .collect()
}

/// Every file whose presence the Task view keeps checking: its Outputs and
/// its Work files, but for those only another Machine has, which are never
/// here to be found.
pub(crate) fn watched(
    timeline: &Timeline,
    elsewhere: &HashMap<PathBuf, String>,
) -> HashSet<PathBuf> {
    timeline
        .outputs()
        .into_iter()
        .chain(timeline.work_files())
        .filter(|path| !elsewhere.contains_key(*path))
        .cloned()
        .collect()
}

/// How many times the Task has created or changed a file so far, Outputs
/// and Work files alike. A new one has the files checked at once: a file
/// found gone may be back.
pub(crate) fn touches(timeline: &Timeline) -> usize {
    timeline
        .items()
        .iter()
        .filter(|item| matches!(item, Item::Output { .. }))
        .count()
}

/// The heading of the Work files section, with how many there are.
pub(crate) fn work_files_heading(count: usize) -> String {
    tr_with("timeline-work-files-heading", &[("count", count.into())])
}

/// The files that were gone and are back, or were there and are gone: those
/// in one of `before` and `after` but not both.
pub(crate) fn flipped(before: &HashSet<PathBuf>, after: &HashSet<PathBuf>) -> Vec<PathBuf> {
    before.symmetric_difference(after).cloned().collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::path::PathBuf;

    use concierge_client::{Entry, EntryId, EntryKind, Update};
    use concierge_core::{MachineId, OutputChange};

    use super::{OutputList, PanelRow, flipped, gone_here, touches, watched, work_files_heading};
    use crate::model::timeline::Timeline;
    use std::collections::HashMap;

    const MACHINE: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000aa";

    /// A Task that made `files`, each a path and whether it is a Work file.
    fn timeline(files: &[(&str, bool)]) -> Timeline {
        let mut timeline = Timeline::default();
        for (sequence, &(path, work_file)) in (1..).zip(files) {
            timeline.apply(Update::Entry {
                entry: Entry {
                    id: EntryId {
                        machine: MACHINE.parse::<MachineId>().unwrap(),
                        sequence,
                    },
                    at: 0,
                    kind: EntryKind::Output {
                        path: path.into(),
                        change: OutputChange::Created,
                        work_file,
                    },
                    subagent: None,
                },
            });
        }
        timeline
    }

    fn paths(paths: &[&str]) -> Vec<PathBuf> {
        paths.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn the_panel_lists_outputs_and_keeps_work_files_apart() {
        let timeline = timeline(&[
            ("/s/.playwright-cli/page-1.yml", true),
            ("/s/report.md", false),
            ("/s/.work/console-1.log", true),
            ("/s/form.png", false),
        ]);

        let list = OutputList::of(&timeline, &HashSet::new());

        assert_eq!(list.outputs, paths(&["/s/report.md", "/s/form.png"]));
        assert_eq!(
            list.work_files,
            paths(&["/s/.playwright-cli/page-1.yml", "/s/.work/console-1.log"])
        );
        assert_eq!(work_files_heading(list.work_files.len()), "Work files (2)");
    }

    #[test]
    fn the_panel_shows_the_work_files_under_their_heading_only_once_opened() {
        let both = timeline(&[
            ("/s/report.md", false),
            ("/s/.work/console-1.log", true),
            ("/s/form.png", false),
        ]);
        let list = OutputList::of(&both, &HashSet::new());

        assert_eq!(
            list.rows(false),
            [
                PanelRow::Output(0),
                PanelRow::Output(1),
                PanelRow::WorkFiles
            ]
        );
        assert_eq!(
            list.rows(true),
            [
                PanelRow::Output(0),
                PanelRow::Output(1),
                PanelRow::WorkFiles,
                PanelRow::WorkFile(0)
            ]
        );
        let outputs_only = OutputList::of(&timeline(&[("/s/report.md", false)]), &HashSet::new());
        assert_eq!(outputs_only.rows(true), [PanelRow::Output(0)]);
    }

    #[test]
    fn every_write_counts_as_a_touch_even_of_a_file_seen_before() {
        let timeline = timeline(&[
            ("/s/report.md", false),
            ("/s/.work/page-1.yml", true),
            ("/s/report.md", false),
        ]);

        assert_eq!(touches(&timeline), 3);
        assert_eq!(watched(&timeline, &HashMap::new()).len(), 2);
    }

    #[test]
    fn a_file_that_is_gone_leaves_the_panel_and_its_counts() {
        let timeline = timeline(&[
            ("/s/report.md", false),
            ("/s/form.png", false),
            ("/s/.work/page-1.yml", true),
        ]);
        let gone = HashSet::from([PathBuf::from("/s/form.png"), "/s/.work/page-1.yml".into()]);

        let list = OutputList::of(&timeline, &gone);

        assert_eq!(list.outputs, paths(&["/s/report.md"]));
        assert_eq!(list.work_files, Vec::<PathBuf>::new());
        assert!(!list.is_empty());
    }

    #[test]
    fn a_task_with_only_work_files_still_has_a_panel() {
        let timeline = timeline(&[("/s/.work/page-1.yml", true)]);

        let list = OutputList::of(&timeline, &HashSet::new());

        assert_eq!(list.outputs, Vec::<PathBuf>::new());
        assert!(!list.is_empty());
        let all_gone = HashSet::from([PathBuf::from("/s/.work/page-1.yml")]);
        assert!(OutputList::of(&timeline, &all_gone).is_empty());
    }

    #[test]
    fn every_output_and_work_file_is_watched() {
        let timeline = timeline(&[("/s/a.md", false), ("/s/.work/b", true), ("/s/a.md", false)]);

        assert_eq!(
            watched(&timeline, &HashMap::new()),
            HashSet::from([PathBuf::from("/s/a.md"), "/s/.work/b".into()])
        );
    }

    #[test]
    fn a_file_only_another_machine_has_is_listed_with_its_machine_and_never_watched() {
        let timeline = timeline(&[("/s/report.md", false), ("/home/ada/Taxes/a.pdf", false)]);
        let files = HashMap::from([
            (PathBuf::from("/home/ada/Taxes/a.pdf"), "desktop".to_owned()),
            (PathBuf::from("/elsewhere.txt"), "desktop".to_owned()),
        ]);

        let list = OutputList::of(&timeline, &HashSet::new()).with_elsewhere(&files);

        assert_eq!(
            list.outputs,
            paths(&["/s/report.md", "/home/ada/Taxes/a.pdf"])
        );
        assert_eq!(
            list.elsewhere,
            HashMap::from([(PathBuf::from("/home/ada/Taxes/a.pdf"), "desktop".to_owned())])
        );
        assert_eq!(
            watched(&timeline, &files),
            HashSet::from([PathBuf::from("/s/report.md")])
        );
    }

    #[test]
    fn a_file_found_missing_here_stays_listed_once_another_machine_has_it() {
        let timeline = timeline(&[("/s/report.md", false), ("/home/ada/Taxes/a.pdf", false)]);
        let gone = HashSet::from([
            PathBuf::from("/s/report.md"),
            "/home/ada/Taxes/a.pdf".into(),
        ]);
        let files = HashMap::from([(PathBuf::from("/home/ada/Taxes/a.pdf"), "desktop".to_owned())]);

        let list = OutputList::of(&timeline, &gone_here(&gone, &files)).with_elsewhere(&files);

        assert_eq!(list.outputs, paths(&["/home/ada/Taxes/a.pdf"]));
    }

    #[test]
    fn a_file_flips_when_it_goes_or_comes_back() {
        let before = HashSet::from([PathBuf::from("/s/a"), "/s/b".into()]);
        let after = HashSet::from([PathBuf::from("/s/b"), "/s/c".into()]);

        let mut flipped = flipped(&before, &after);
        flipped.sort();

        assert_eq!(flipped, paths(&["/s/a", "/s/c"]));
    }
}
