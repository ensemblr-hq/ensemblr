//! A Task's Outputs as this Machine lists them (ADR 0076).
//!
//! An Output's path is absolute on the Machine that recorded it. One
//! another Machine recorded is listed at where this Machine has the file:
//! in its Scratch for the Task, its Project's directory or a Folder it
//! mapped. A file this Machine doesn't have is listed with the name of the
//! Machine it is on, and a client shows no preview for it.
//!
//! Only the Scratch syncs, and `CLAUDE.md` of a Project's directory. An
//! Output another Machine recorded anywhere else, in the Project's directory
//! or a mapped Folder, is where this Machine has that place, but the file
//! may never have been here: it isn't taken for a deleted file when it isn't
//! found, and shows the Machine that recorded it instead.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use concierge_core::{MachineId, OutputChange, TaskId};
use concierge_event::FileContent;
use concierge_protocol::OutputInfo;
use concierge_store::{Reader, RecordedOutput, ScratchEntry, StoreError};

use super::case::Placed;
use super::locate::Located;
use super::places::FolderMap;
use crate::layout::Layout;
use crate::task::outputs::Roots;

/// Where an Output's file is, as far as this Machine can tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Site {
    /// On this Machine, unless it was deleted since.
    Here,
    /// On the Machine only: nothing here says it is on this one.
    Elsewhere(MachineId),
    /// Where nothing syncs it, or in the Scratch where it is too large to
    /// sync: on that Machine only, unless it is here as well.
    ElsewhereUnlessHere(MachineId),
}

/// An Output and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Seen {
    path: PathBuf,
    change: OutputChange,
    site: Site,
}

/// What the store holds of one Task's Outputs.
#[derive(Debug)]
pub(crate) struct Listing {
    this: MachineId,
    roots: Roots,
    scratch: PathBuf,
    /// The Project's `CLAUDE.md`, which syncs, when the Task is in one.
    instructions: Option<PathBuf>,
    outputs: Vec<RecordedOutput>,
    manifest: HashMap<PathBuf, ScratchEntry>,
    /// Files of the Scratch, by where they would be here, that the file
    /// system can't hold beside the file of another name that differs only by
    /// case, with the Machine that has them.
    shadowed: HashMap<PathBuf, MachineId>,
}

impl Listing {
    /// What the store holds of `task`'s Outputs, or `None` when it has no
    /// such Task. `this` is this Machine.
    pub(crate) fn read(
        reader: &Reader,
        layout: &Layout,
        this: MachineId,
        task: TaskId,
    ) -> Result<Option<Self>, StoreError> {
        let Some(summary) = reader.task(task)? else {
            return Ok(None);
        };
        let project = match summary.task.project() {
            Some(project) => reader.project(project)?,
            None => None,
        };
        let folders = FolderMap::of_task(reader, this, &summary.task)?;
        let scratch = layout.scratch(task);
        let mut entries = reader.scratch_files(task)?;
        let shadowed = shadowed(&scratch, &mut entries);
        Ok(Some(Self {
            this,
            roots: Roots::mapped(layout, &summary.task, project.as_ref(), &folders),
            scratch,
            instructions: project
                .as_ref()
                .map(|project| layout.project_directory(project).join(INSTRUCTIONS)),
            outputs: reader.outputs_with_machines(task)?,
            manifest: entries
                .into_iter()
                .map(|entry| (entry.path.clone(), entry))
                .collect(),
            shadowed,
        }))
    }

    /// Returns recorded Outputs mapped to local paths, folding compatible sites.
    fn seen(&self) -> Vec<Seen> {
        self.outputs
            .iter()
            .map(|recorded| {
                let recorded_path = recorded.output.path();
                let (path, site) = if recorded.machine == self.this {
                    (recorded_path.to_owned(), Site::Here)
                } else {
                    match self.roots.locate(recorded_path) {
                        Located::Here(path) => {
                            let site = self.site_of(&path, recorded.machine);
                            (path, site)
                        }
                        Located::Elsewhere => {
                            (recorded_path.to_owned(), Site::Elsewhere(recorded.machine))
                        }
                    }
                };
                Seen {
                    path,
                    change: recorded.output.change(),
                    site,
                }
            })
            .fold(Vec::<Seen>::new(), |seen, next| {
                let same = |prior: &Seen| {
                    prior.path == next.path
                        && (prior.site == next.site
                            || (!matches!(prior.site, Site::Elsewhere(_))
                                && !matches!(next.site, Site::Elsewhere(_))))
                };
                if !seen.iter().any(same) {
                    return seen.into_iter().chain(std::iter::once(next)).collect();
                }
                seen.into_iter()
                    .map(|prior| {
                        if !same(&prior) {
                            return prior;
                        }
                        Seen {
                            path: prior.path,
                            change: if prior.change == OutputChange::Created
                                || next.change == OutputChange::Created
                            {
                                OutputChange::Created
                            } else {
                                prior.change
                            },
                            site: if matches!(prior.site, Site::Here) {
                                next.site
                            } else {
                                prior.site
                            },
                        }
                    })
                    .collect()
            })
    }

    /// Returns the site of `path`, recorded by `machine`. Only Scratch and
    /// Instructions sync, so missing mapped files retain their remote holder.
    fn site_of(&self, path: &Path, machine: MachineId) -> Site {
        if let Some(holder) = self.shadowed.get(path) {
            return Site::Elsewhere(*holder);
        }
        if path.starts_with(&self.scratch) {
            return self
                .too_large_there(path)
                .map_or(Site::Here, Site::ElsewhereUnlessHere);
        }
        if self.instructions.as_deref() == Some(path) {
            return Site::Here;
        }
        Site::ElsewhereUnlessHere(machine)
    }

    /// The Machine a Scratch file at `path` is on alone because it is too
    /// large to sync, if it is such a file.
    fn too_large_there(&self, path: &Path) -> Option<MachineId> {
        let relative = path.strip_prefix(&self.scratch).ok()?;
        let entry = self.manifest.get(relative)?;
        (matches!(entry.content, FileContent::TooLarge { .. }) && entry.machine != self.this)
            .then_some(entry.machine)
    }

    /// The paths to look for on this Machine, to know which Outputs are
    /// still there.
    pub(crate) fn to_look_for(&self) -> Vec<PathBuf> {
        self.seen()
            .into_iter()
            .filter(|seen| !matches!(seen.site, Site::Elsewhere(_)))
            .map(|seen| seen.path)
            .collect()
    }

    /// The Outputs as clients see them. `missing` are the paths of
    /// [`Listing::to_look_for`] that aren't there, and `name` says what the
    /// Account calls a Machine. An Output whose file is deleted is left out,
    /// unless it is one that isn't here by design.
    pub(crate) fn infos(
        &self,
        missing: &HashSet<PathBuf>,
        name: impl Fn(MachineId) -> String,
    ) -> Vec<OutputInfo> {
        self.seen()
            .into_iter()
            .filter_map(|seen| {
                let elsewhere = match seen.site {
                    Site::Here if missing.contains(&seen.path) => return None,
                    Site::Here => None,
                    Site::Elsewhere(machine) => Some(machine),
                    Site::ElsewhereUnlessHere(machine) => {
                        missing.contains(&seen.path).then_some(machine)
                    }
                };
                Some(OutputInfo {
                    work_file: self.roots.is_work_file(&seen.path),
                    path: seen.path,
                    change: seen.change,
                    elsewhere: elsewhere.map(&name),
                })
            })
            .collect()
    }
}

/// The name of a Project's Instructions.
const INSTRUCTIONS: &str = "CLAUDE.md";

/// The files of the Scratch at `scratch` that the log names and the file
/// system holds under another name already, in the order of the log, which
/// says which is the first, with the Machine that wrote each (ADR 0074).
fn shadowed(scratch: &Path, entries: &mut [ScratchEntry]) -> HashMap<PathBuf, MachineId> {
    entries.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.path.cmp(&b.path)));
    let mut placed = Placed::default();
    let mut shadowed = HashMap::new();
    for entry in entries
        .iter()
        .filter(|entry| !matches!(entry.content, FileContent::Removed))
    {
        if placed.shadowed(scratch, &entry.path) {
            shadowed.insert(scratch.join(&entry.path), entry.machine);
        } else {
            placed.add(&entry.path);
        }
    }
    shadowed
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};
    use std::path::PathBuf;

    use concierge_core::{
        Access, AccessLevel, ApprovalMode, Folder, MachineId, Name, Output, OutputChange, Project,
        ProjectId, SessionId, Task, TaskId,
    };
    use concierge_event::{FileContent, Hlc};
    use concierge_store::{RecordedOutput, ScratchEntry};
    use uuid::Uuid;

    use super::{Listing, shadowed};
    use crate::layout::Layout;
    use crate::sync::files::places::{FolderMap, Placed};
    use crate::task::outputs::Roots;

    const HERE: MachineId = MachineId::from_uuid(Uuid::from_u128(1));
    const THERE: MachineId = MachineId::from_uuid(Uuid::from_u128(2));

    fn name(machine: MachineId) -> String {
        if machine == THERE { "Studio" } else { "Laptop" }.to_owned()
    }

    fn listing(
        outputs: &[(&str, MachineId)],
        manifest: &[(&str, FileContent, MachineId)],
    ) -> Listing {
        let layout = Layout::new(PathBuf::from("/data"), PathBuf::from("/home/ada"));
        let project_id = ProjectId::from_uuid(Uuid::from_u128(5));
        let project = Project::new(project_id, Name::new("Taxes").unwrap())
            .with_folder(Folder::new("/Users/bob/Taxes").unwrap())
            .with_folder(Folder::new("/Users/bob/Bank").unwrap());
        let task = Task::new(
            TaskId::from_uuid(Uuid::from_u128(4)),
            SessionId::from_uuid(Uuid::from_u128(3)),
            Access::new(AccessLevel::FolderAccess),
            ApprovalMode::Ask,
        )
        .in_project(project_id);
        let folders = FolderMap::from_placed(vec![
            Placed {
                attached: Folder::new("/Users/bob/Taxes").unwrap(),
                attached_on: THERE,
                here: Some(Folder::new("/home/ada/Taxes").unwrap()),
            },
            Placed {
                attached: Folder::new("/Users/bob/Bank").unwrap(),
                attached_on: THERE,
                here: None,
            },
        ]);
        Listing {
            this: HERE,
            roots: Roots::mapped(&layout, &task, Some(&project), &folders),
            scratch: layout.scratch(task.id()),
            instructions: Some(layout.project_directory(&project).join("CLAUDE.md")),
            shadowed: HashMap::new(),
            outputs: outputs
                .iter()
                .map(|(path, machine)| RecordedOutput {
                    output: Output::new(*path, OutputChange::Created).unwrap(),
                    machine: *machine,
                })
                .collect(),
            manifest: manifest
                .iter()
                .map(|(path, content, machine)| {
                    (
                        PathBuf::from(path),
                        ScratchEntry {
                            path: PathBuf::from(path),
                            content: *content,
                            machine: *machine,
                            at: Hlc::new(1, 0),
                        },
                    )
                })
                .collect(),
        }
    }

    fn infos(listing: &Listing, missing: &[&str]) -> Vec<(String, Option<String>)> {
        let missing: HashSet<PathBuf> = missing.iter().map(PathBuf::from).collect();
        listing
            .infos(&missing, name)
            .into_iter()
            .map(|info| (info.path.display().to_string(), info.elsewhere))
            .collect()
    }

    /// One Scratch output recorded on two Machines has one local row.
    #[test]
    fn scratch_output_from_two_machines_shows_once() {
        let local = "/data/scratch/00000000-0000-0000-0000-000000000004/out/a.md";
        let remote = "/Users/bob/x/scratch/00000000-0000-0000-0000-000000000004/out/a.md";
        let listing = listing(&[(local, HERE), (remote, THERE)], &[]);
        assert_eq!(infos(&listing, &[]), vec![(local.to_owned(), None)]);
    }

    /// Mapped duplicates retain the remote holder when missing locally.
    #[test]
    fn mapped_output_from_two_machines_shows_once() {
        let local = "/home/ada/Taxes/w2.pdf";
        for outputs in [
            vec![(local, HERE), ("/Users/bob/Taxes/w2.pdf", THERE)],
            vec![("/Users/bob/Taxes/w2.pdf", THERE), (local, HERE)],
        ] {
            let listing = listing(&outputs, &[]);
            assert_eq!(infos(&listing, &[]), vec![(local.to_owned(), None)]);
            assert_eq!(
                infos(&listing, &[local]),
                vec![(local.to_owned(), Some("Studio".to_owned()))]
            );
        }
    }

    /// A Created record wins when another Machine later changes the same file.
    #[test]
    fn created_outputs_win_over_changed_records() {
        let local = "/home/ada/Taxes/w2.pdf";
        for outputs in [
            vec![
                (local, OutputChange::Changed, HERE),
                ("/Users/bob/Taxes/w2.pdf", OutputChange::Created, THERE),
            ],
            vec![
                (local, OutputChange::Created, HERE),
                ("/Users/bob/Taxes/w2.pdf", OutputChange::Changed, THERE),
            ],
        ] {
            let listing = Listing {
                outputs: outputs
                    .into_iter()
                    .map(|(path, change, machine)| RecordedOutput {
                        output: Output::new(path, change).unwrap(),
                        machine,
                    })
                    .collect(),
                ..listing(&[], &[])
            };
            assert_eq!(
                listing.infos(&HashSet::new(), name)[0].change,
                OutputChange::Created
            );
        }
    }

    /// Unmapped files with equal names retain their separate paths.
    #[test]
    fn unmapped_outputs_with_the_same_name_stay_separate() {
        let listing = listing(&[("/one/report.md", HERE), ("/two/report.md", THERE)], &[]);
        assert_eq!(infos(&listing, &[]).len(), 2);
    }

    #[test]
    fn an_output_this_machine_recorded_is_where_it_was_recorded() {
        let listing = listing(&[("/tmp/report.md", HERE)], &[]);

        assert_eq!(
            infos(&listing, &[]),
            vec![("/tmp/report.md".to_owned(), None)]
        );
        assert_eq!(listing.to_look_for(), vec![PathBuf::from("/tmp/report.md")]);
    }

    #[test]
    fn an_output_in_another_machines_scratch_is_in_this_machines_scratch() {
        let listing = listing(
            &[(
                "/Users/bob/Library/Application Support/Concierge/scratch/00000000-0000-0000-0000-000000000004/out/a.md",
                THERE,
            )],
            &[],
        );

        assert_eq!(
            infos(&listing, &[]),
            vec![(
                "/data/scratch/00000000-0000-0000-0000-000000000004/out/a.md".to_owned(),
                None
            )]
        );
    }

    #[test]
    fn an_output_in_a_mapped_folder_is_where_this_machine_has_the_folder() {
        let listing = listing(&[("/Users/bob/Taxes/w2.pdf", THERE)], &[]);

        assert_eq!(
            infos(&listing, &[]),
            vec![("/home/ada/Taxes/w2.pdf".to_owned(), None)]
        );
    }

    #[test]
    fn an_output_in_an_unmapped_folder_or_nowhere_that_syncs_names_the_machine_it_is_on() {
        let listing = listing(
            &[
                ("/Users/bob/Bank/statement.pdf", THERE),
                ("/Users/bob/Downloads/x.zip", THERE),
            ],
            &[],
        );

        assert_eq!(
            infos(&listing, &[]),
            vec![
                (
                    "/Users/bob/Bank/statement.pdf".to_owned(),
                    Some("Studio".to_owned())
                ),
                (
                    "/Users/bob/Downloads/x.zip".to_owned(),
                    Some("Studio".to_owned())
                ),
            ]
        );
        assert!(
            listing.to_look_for().is_empty(),
            "a file that can't be here isn't looked for"
        );
    }

    #[test]
    fn a_deleted_file_leaves_the_list() {
        let listing = listing(
            &[("/Users/bob/Taxes/w2.pdf", THERE), ("/tmp/b.md", HERE)],
            &[],
        );

        assert_eq!(
            infos(&listing, &["/tmp/b.md"]),
            vec![("/home/ada/Taxes/w2.pdf".to_owned(), None)]
        );
    }

    #[test]
    fn a_scratch_file_too_large_to_sync_is_on_the_machine_that_has_it_until_it_is_here_too() {
        let scratch_file = "/Users/bob/x/scratch/00000000-0000-0000-0000-000000000004/big.bin";
        let manifest = [("big.bin", FileContent::TooLarge { size: 9 }, THERE)];
        let listing = listing(&[(scratch_file, THERE)], &manifest);
        let here = "/data/scratch/00000000-0000-0000-0000-000000000004/big.bin";

        assert_eq!(
            infos(&listing, &[here]),
            vec![(here.to_owned(), Some("Studio".to_owned()))]
        );
        assert_eq!(infos(&listing, &[]), vec![(here.to_owned(), None)]);
    }

    const PROJECT_FILE: &str =
        "/home/bob/.local/share/concierge/projects/00000000-0000-0000-0000-000000000005";

    #[test]
    fn an_output_in_the_project_directory_or_a_folder_that_isnt_here_isnt_taken_for_a_deleted_file()
    {
        let listing = listing(
            &[
                (&format!("{PROJECT_FILE}/notes.md"), THERE),
                ("/Users/bob/Taxes/w2.pdf", THERE),
            ],
            &[],
        );
        let notes = "/data/projects/00000000-0000-0000-0000-000000000005/notes.md";
        let w2 = "/home/ada/Taxes/w2.pdf";

        assert_eq!(
            infos(&listing, &[notes, w2]),
            vec![
                (notes.to_owned(), Some("Studio".to_owned())),
                (w2.to_owned(), Some("Studio".to_owned())),
            ],
            "nothing there syncs, so a file that isn't here is on the Machine that wrote it"
        );
        assert_eq!(
            infos(&listing, &[]),
            vec![(notes.to_owned(), None), (w2.to_owned(), None)],
            "and one that is here is shown as an Output of this Machine"
        );
    }

    #[test]
    fn the_projects_instructions_sync_so_one_that_is_gone_leaves_the_list() {
        let listing = listing(&[(&format!("{PROJECT_FILE}/CLAUDE.md"), THERE)], &[]);
        let here = "/data/projects/00000000-0000-0000-0000-000000000005/CLAUDE.md";

        assert_eq!(infos(&listing, &[here]), Vec::new());
        assert_eq!(infos(&listing, &[]), vec![(here.to_owned(), None)]);
    }

    #[test]
    fn a_scratch_file_the_file_system_holds_under_another_spelling_is_on_the_machine_that_has_it() {
        let scratch_file = "/Users/bob/x/scratch/00000000-0000-0000-0000-000000000004/Report.md";
        let mut listing = listing(&[(scratch_file, THERE)], &[]);
        let here = PathBuf::from("/data/scratch/00000000-0000-0000-0000-000000000004/Report.md");
        listing.shadowed.insert(here.clone(), THERE);

        assert_eq!(
            infos(&listing, &[]),
            vec![(here.display().to_string(), Some("Studio".to_owned()))]
        );
        assert_eq!(listing.to_look_for(), Vec::<PathBuf>::new());
    }

    #[test]
    fn the_first_of_two_names_that_differ_only_by_case_is_the_one_that_lands() {
        let scratch = tempfile::tempdir().unwrap();
        std::fs::write(scratch.path().join("report.md"), "one").unwrap();
        let entry = |path: &str, at: u64| ScratchEntry {
            path: PathBuf::from(path),
            content: FileContent::TooLarge { size: 1 },
            machine: THERE,
            at: Hlc::new(at, 0),
        };
        let mut entries = vec![entry("Report.md", 20), entry("report.md", 10)];

        let shadowed = shadowed(scratch.path(), &mut entries);

        // Where case doesn't matter the later one opens the earlier one's file.
        let expected: Vec<PathBuf> = if scratch.path().join("Report.md").exists() {
            vec![scratch.path().join("Report.md")]
        } else {
            Vec::new()
        };
        assert_eq!(shadowed.into_keys().collect::<Vec<_>>(), expected);
    }
}
