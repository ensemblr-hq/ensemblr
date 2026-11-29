//! The worktree files the daemon confirms an answer cites.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use ensemblr_client::Client;
use ensemblr_core::timeline::TimelineSeq;
use ensemblr_core::{RepoPath, WorkspaceId, WorktreeId, WorktreeState};
use ensemblr_ui::markdown::Answers;
use ensemblr_ui::markdown::path_chips::{OpenPath, PathChips};
use gpui::{Context, Entity, SharedString, Subscription, WeakEntity};

use super::SessionTimeline;
use crate::model::chat::timeline::lines::paths::{asked_paths, settled_markdown};
use crate::model::worktree_marks;
use crate::runtime::Io;
use crate::state::workspace::WorkspaceModel;

/// The most paths the daemon accepts in one lookup.
const MOST_PATHS: usize = 500;

/// One validated path in a particular worktree of this Session's Workspace.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Probe {
    worktree: Option<WorktreeId>,
    path: RepoPath,
}

/// What the daemon reported about a requested path.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ProbeState {
    Pending,
    Missing,
    Exists,
    Unavailable,
}

/// An answer citation and its candidate destination.
struct Citation {
    code: String,
    probe: Probe,
    absolute: PathBuf,
}

/// A settled answer's code texts and their confirmed absolute destinations.
type Confirmed = HashMap<String, PathBuf>;

/// Checks shared across settled answers, with confirmations published once per entry.
#[derive(Default)]
pub(super) struct KnownPaths {
    model: Option<WeakEntity<WorkspaceModel>>,
    watch: Option<Subscription>,
    seen: HashSet<TimelineSeq>,
    revision: Option<u64>,
    checked: HashMap<Probe, ProbeState>,
    pending: HashMap<TimelineSeq, Vec<Citation>>,
    confirmed: HashMap<TimelineSeq, Confirmed>,
}

impl KnownPaths {
    /// Registers settled `entries` under the Workspace `root` and optional `child`.
    /// Returns each file that has never been asked about before.
    fn collect<'a>(
        &mut self,
        entries: impl IntoIterator<Item = (TimelineSeq, &'a str)>,
        root: &Path,
        child: Option<(WorktreeId, &Path)>,
    ) -> Vec<Probe> {
        let mut fresh = Vec::new();
        for (seq, text) in entries {
            if !self.seen.insert(seq) {
                continue;
            }
            let candidates = citations(text, root, child);
            for citation in &candidates {
                if let std::collections::hash_map::Entry::Vacant(slot) =
                    self.checked.entry(citation.probe.clone())
                {
                    fresh.push(slot.key().clone());
                    slot.insert(ProbeState::Pending);
                }
            }
            if !candidates.is_empty() {
                self.pending.insert(seq, candidates);
            }
        }
        fresh
    }

    /// Publishes answers whose checks have all returned and yields the sequences that gained paths.
    fn settled(&mut self) -> Vec<TimelineSeq> {
        let mut changed = Vec::new();
        self.pending.retain(|seq, candidates| {
            if candidates
                .iter()
                .any(|citation| self.checked.get(&citation.probe) == Some(&ProbeState::Pending))
            {
                return true;
            }
            let mut preferred = HashMap::new();
            for citation in candidates {
                let destination = match self.checked.get(&citation.probe) {
                    Some(ProbeState::Exists) => Some(citation.absolute.clone()),
                    Some(ProbeState::Missing) => continue,
                    _ => None,
                };
                preferred
                    .entry(citation.code.clone())
                    .or_insert(destination);
            }
            let paths: Confirmed = preferred
                .into_iter()
                .filter_map(|(code, destination)| Some((code, destination?)))
                .collect();
            if !paths.is_empty() {
                self.confirmed.insert(*seq, paths);
                changed.push(*seq);
            }
            false
        });
        changed
    }
}

/// Returns the destinations cited by `text`, searching the `child` before the Workspace `root`.
fn citations(text: &str, root: &Path, child: Option<(WorktreeId, &Path)>) -> Vec<Citation> {
    let session = child.map_or(root, |(_, path)| path);
    let roots = child
        .filter(|(_, path)| *path != root)
        .map(|(id, path)| (Some(id), path))
        .into_iter()
        .chain([(None, root)]);
    roots
        .flat_map(|(worktree, lookup)| {
            asked_paths(text, (session, lookup))
                .into_iter()
                .map(move |(code, path)| Citation {
                    code,
                    absolute: lookup.join(path.as_str()),
                    probe: Probe { worktree, path },
                })
        })
        .collect()
}

impl SessionTimeline {
    /// Watches `model` for the worktree roots needed to ask about settled answers in `cx`.
    pub(crate) fn track_paths(
        &mut self,
        model: &Entity<WorkspaceModel>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.paths.watch.is_some() {
            return;
        }
        self.paths.model = Some(model.downgrade());
        self.paths.watch = Some(cx.observe(model, |this, _, cx| this.ask_paths(cx)));
    }

    /// Returns the confirmed code texts and absolute destinations for the answer at `seq`.
    pub(crate) fn confirmed_paths(&self, seq: TimelineSeq) -> Option<&HashMap<String, PathBuf>> {
        self.paths.confirmed.get(&seq)
    }

    /// The Markdown plugin the settled answer at `seq` draws with: its
    /// pictures, as [`Self::answers`], and its confirmed files as chips that
    /// call `open` when pressed. `key` tells its chips from other answers'.
    /// While none is confirmed it is exactly [`Self::answers`].
    pub(crate) fn answers_at(
        &self,
        seq: TimelineSeq,
        key: SharedString,
        open: OpenPath,
    ) -> Answers {
        let answers = self.answers();
        match self.confirmed_paths(seq) {
            Some(confirmed) if !confirmed.is_empty() => answers.paths(PathChips::new(
                key,
                std::sync::Arc::new(confirmed.clone()),
                self.generation(seq),
                open,
            )),
            _ => answers,
        }
    }

    /// The same timeline, the code spans of the answer at `seq` confirmed
    /// as files: the snapshots' stand-in for the daemon.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn with_paths(
        mut self,
        seq: TimelineSeq,
        confirmed: impl IntoIterator<Item = (String, PathBuf)>,
    ) -> Self {
        self.paths
            .confirmed
            .insert(seq, confirmed.into_iter().collect());
        self
    }

    /// Returns the path generation of the answer at `seq`, zero until it gains confirmed files.
    pub(crate) fn generation(&self, seq: TimelineSeq) -> u64 {
        u64::from(self.confirmed_paths(seq).is_some())
    }

    /// Starts any new file checks for the settled rows and publishes cached results in `cx`.
    pub(super) fn ask_paths(&mut self, cx: &mut Context<'_, Self>) {
        if self.suspended || self.paths.revision == Some(self.revision) {
            return;
        }
        let (Some(summary), Some(model)) = (
            &self.summary,
            self.paths.model.as_ref().and_then(WeakEntity::upgrade),
        ) else {
            return;
        };
        let Some(detail) = model.read(cx).detail() else {
            return;
        };
        let child = if summary.worktree.is_some() {
            let Some(child) = worktree_marks::of_session(&detail.summary, summary) else {
                return;
            };
            match (&child.state, child.path.as_ref()) {
                (WorktreeState::Live, Some(path)) => Some((child.id, path.clone())),
                (WorktreeState::Live, None) => return,
                _ => None,
            }
        } else {
            None
        };
        let root = detail.path.clone();
        self.ask_paths_in(
            summary.workspace,
            &root,
            child.as_ref().map(|(id, path)| (*id, path.as_path())),
            cx,
        );
    }

    /// Checks new settled citations in the `root` and optional `child` of `workspace`,
    /// publishing cached results and spawning fresh lookups in `cx`.
    fn ask_paths_in(
        &mut self,
        workspace: WorkspaceId,
        root: &Path,
        child: Option<(WorktreeId, &Path)>,
        cx: &mut Context<'_, Self>,
    ) {
        let (Some(client), Some(io)) = (&self.client, &self.io) else {
            return;
        };
        self.paths.revision = Some(self.revision);
        let entries = self.rows.iter().filter_map(settled_markdown);
        let fresh = self.paths.collect(entries, root, child);
        let mut by_worktree = HashMap::<_, Vec<_>>::new();
        for Probe { worktree, path } in fresh {
            by_worktree.entry(worktree).or_default().push(path);
        }
        for (worktree, paths) in by_worktree {
            for paths in paths.chunks(MOST_PATHS) {
                ask_batch(client.clone(), io, workspace, worktree, paths.to_vec(), cx);
            }
        }
        self.publish_paths(cx);
    }

    /// Remeasures the answers that gained confirmed paths and notifies `cx`.
    fn publish_paths(&mut self, cx: &mut Context<'_, Self>) {
        let changed = self.paths.settled();
        if changed.is_empty() {
            return;
        }
        for seq in changed {
            if self.generation(seq) != 0
                && let Some(index) = self.row_index(seq)
            {
                self.list.remeasure_items(index..index + 1);
            }
        }
        cx.notify();
    }
}

/// Asks through `client` on `io` about `paths` in the selected worktree of
/// `workspace`, then publishes the result to the timeline in `cx`.
fn ask_batch(
    client: Client,
    io: &Io,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    paths: Vec<RepoPath>,
    cx: &mut Context<'_, SessionTimeline>,
) {
    let requested = paths.clone();
    let asking = io.run(async move {
        client
            .existing_files_in(workspace, worktree, requested)
            .await
    });
    cx.spawn(async move |timeline, cx| {
        let existing = match asking.await {
            Some(Ok(paths)) => Some(paths.into_iter().collect::<HashSet<_>>()),
            Some(Err(error)) => {
                tracing::debug!(%error, %workspace, "answer file lookups failed");
                None
            }
            None => None,
        };
        let _gone = timeline.update(cx, |timeline, cx| {
            for path in paths {
                let state = match &existing {
                    Some(existing) if existing.contains(&path) => ProbeState::Exists,
                    Some(_) => ProbeState::Missing,
                    None => ProbeState::Unavailable,
                };
                timeline
                    .paths
                    .checked
                    .insert(Probe { worktree, path }, state);
            }
            timeline.publish_paths(cx);
        });
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ensemblr_client::{Client, LiveBlock, LiveKind, SessionChange};
    use ensemblr_core::WorktreeId;
    use ensemblr_core::timeline::{EntryKind, SubagentOutcome, TimelineSeq};
    use gpui::{Entity, TestAppContext};
    use serde_json::json;

    use super::{KnownPaths, ProbeState, SessionTimeline};
    use crate::runtime::{self, Io};
    use crate::state::chat::timeline::TimelineFeed;
    use crate::state::chat::timeline::tests::{feed, prompt, text, timeline, view};
    use crate::state::fake_daemon::{FakeDaemon, wait_until};

    /// Attaches `fake`'s client on `runtime` to a manually fed timeline in `cx`.
    fn connected(
        fake: &FakeDaemon,
        runtime: &tokio::runtime::Runtime,
        cx: &mut TestAppContext,
    ) -> Entity<SessionTimeline> {
        FakeDaemon::allow(cx);
        let client = runtime
            .block_on(Client::connect(fake.socket(), "answer path tests"))
            .unwrap();
        let timeline = timeline(cx);
        timeline.update(cx, |timeline, _| {
            timeline.client = Some(client);
            timeline.io = Some(Io::new(runtime.handle().clone()));
        });
        timeline
    }

    /// Runs the lookup for `timeline` once the Workspace root is known, in `cx`.
    fn ask(timeline: &Entity<SessionTimeline>, cx: &mut TestAppContext) {
        timeline.update(cx, |timeline, cx| {
            let workspace = timeline.summary().unwrap().workspace;
            timeline.ask_paths_in(workspace, Path::new("/workspace"), None, cx);
        });
    }

    /// Repeated citations share a wire lookup, while only matching answers gain a generation.
    #[gpui::test]
    fn a_settled_answers_paths_are_asked_about_once(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(|request| {
            if request.get("review") == Some(&json!("existing_files")) {
                json!({"ok": {"type": "review", "review": "existing", "paths": ["src/a.rs"]}})
            } else {
                crate::state::fake_daemon::done()
            }
        });
        let runtime = runtime::start().unwrap();
        let timeline = connected(&fake, &runtime, cx);
        let entries = vec![
            text(1, "`src/a.rs:10` and `src/a.rs:20`"),
            text(2, "`missing.rs`"),
            text(3, "`src/a.rs`"),
            ensemblr_core::timeline::TimelineEntry {
                kind: EntryKind::SubagentStarted {
                    call: "reporter".to_owned(),
                    description: String::new(),
                },
                ..text(4, "")
            },
        ];
        feed(&timeline, view(entries, Vec::new(), false), cx);
        ask(&timeline, cx);
        let report = ensemblr_core::timeline::TimelineEntry {
            kind: EntryKind::SubagentEnded {
                call: "reporter".to_owned(),
                outcome: SubagentOutcome::Completed,
                summary: "`src/a.rs`".to_owned(),
            },
            ..text(5, "")
        };
        feed(
            &timeline,
            TimelineFeed::Changes(vec![SessionChange::Entry {
                entry: report,
                completes: None,
            }]),
            cx,
        );
        ask(&timeline, cx);
        wait_until(cx, |cx| {
            timeline.read_with(cx, |timeline, _| timeline.generation(TimelineSeq(4)) == 1)
        });
        let requests = fake.requests("review");
        let [request] = requests.as_slice() else {
            panic!("expected one lookup, got {requests:?}");
        };
        assert_eq!(request.get("review"), Some(&json!("existing_files")));
        assert_eq!(
            request.get("paths"),
            Some(&json!(["src/a.rs", "missing.rs"]))
        );
        timeline.read_with(cx, |timeline, _| {
            let first = TimelineSeq(1);
            assert_eq!(timeline.generation(first), 1);
            assert_eq!(timeline.generation(TimelineSeq(2)), 0);
            assert_eq!(timeline.generation(TimelineSeq(4)), 1);
            assert_eq!(timeline.generation(TimelineSeq(5)), 0);
            let paths = timeline.confirmed_paths(first).unwrap();
            assert_eq!(
                paths.get("src/a.rs:20").map(std::path::PathBuf::as_path),
                Some(Path::new("/workspace/src/a.rs"))
            );
        });
    }

    /// Waits for the preferred Child result and falls back only after confirmed absence.
    #[test]
    fn path_chip_fallback_waits_for_a_successful_child_lookup() {
        let root = Path::new("/workspace");
        let child_root = Path::new("/child");
        let child = WorktreeId::from_uuid(uuid::Uuid::from_u128(7));
        let seq = TimelineSeq(1);
        for (state, destination) in [
            (ProbeState::Unavailable, None),
            (ProbeState::Exists, Some(child_root.join("src/a.rs"))),
            (ProbeState::Missing, Some(root.join("src/a.rs"))),
        ] {
            let mut known = KnownPaths::default();
            let probes = known.collect([(seq, "`src/a.rs`")], root, Some((child, child_root)));
            let [preferred, fallback] = probes.as_slice() else {
                panic!("expected a Child and Workspace probe");
            };
            known.checked.insert(fallback.clone(), ProbeState::Exists);
            assert_eq!(known.settled(), []);
            known.checked.insert(preferred.clone(), state);
            known.settled();
            let found = known
                .confirmed
                .get(&seq)
                .and_then(|paths| paths.get("src/a.rs"));
            assert_eq!(found, destination.as_ref());
        }
    }

    /// The timeline's live answer and prompt make no file lookups.
    #[gpui::test]
    fn a_streaming_answer_asks_nothing(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(|_| crate::state::fake_daemon::done());
        let runtime = runtime::start().unwrap();
        let timeline = connected(&fake, &runtime, cx);
        let live = vec![LiveBlock {
            block: 1,
            kind: LiveKind::Text,
            text: "`src/a.rs`".to_owned(),
        }];
        feed(
            &timeline,
            view(vec![prompt(1, "`src/a.rs`")], live, false),
            cx,
        );
        ask(&timeline, cx);
        timeline.read_with(cx, |timeline, _| {
            assert!(timeline.paths.checked.is_empty());
        });
        assert_eq!(fake.requests("review"), [] as [serde_json::Value; 0]);
    }
}
