//! The worktree files the daemon confirms an answer cites.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_client::Client;
use ensemblr_core::timeline::TimelineSeq;
use ensemblr_core::{RepoPath, WorkspaceId, WorktreeId, WorktreeState};
use ensemblr_ui::markdown::Answers;
use ensemblr_ui::markdown::path_chips::{OpenPath, PathChips};
use gpui::{AppContext as _, Context, Entity, SharedString, Subscription, WeakEntity};

use super::{SYNC_BYTES, SessionTimeline};
use crate::model::chat::timeline::lines::paths::{asked_paths, path_candidates, settled_markdown};
use crate::model::worktree_marks;
use crate::runtime::Io;
use crate::state::workspace::WorkspaceModel;

/// The most paths the daemon accepts in one lookup.
const MOST_PATHS: usize = 500;

/// Allows transient failures to recover without polling older daemons that lack file lookups forever.
const MAX_PROBE_ATTEMPTS: u8 = 3;

/// One validated path in a particular worktree of this Session's Workspace.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Probe {
    worktree: Option<WorktreeId>,
    path: RepoPath,
}

/// The progress or result of a lookup, including the attempt number while unresolved.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ProbeState {
    Pending(u8),
    Failed(u8),
    Missing,
    Exists,
}

/// An answer citation and its candidate destination.
struct Citation {
    code: String,
    probe: Probe,
    absolute: PathBuf,
}

/// A settled answer's code texts and their confirmed absolute destinations.
type Confirmed = HashMap<String, PathBuf>;

/// Shared file map and parser generation for one settled answer.
struct AnswerPaths {
    files: Arc<Confirmed>,
    generation: u64,
}

/// Checks shared across settled answers, with confirmed destinations cached per answer.
#[derive(Default)]
pub(super) struct KnownPaths {
    model: Option<WeakEntity<WorkspaceModel>>,
    watch: Option<Subscription>,
    seen: HashSet<TimelineSeq>,
    revision: Option<u64>,
    scanning: bool,
    checked: HashMap<Probe, ProbeState>,
    pending: HashMap<TimelineSeq, Vec<Citation>>,
    confirmed: HashMap<TimelineSeq, AnswerPaths>,
}

impl KnownPaths {
    /// Registers each answer's citations in `entries` and returns the probes still needed.
    fn collect(&mut self, entries: Vec<(TimelineSeq, Vec<Citation>)>) -> Vec<Probe> {
        let mut fresh = Vec::new();
        for (seq, candidates) in entries {
            for citation in &candidates {
                let attempt = match self.checked.get(&citation.probe) {
                    None => 1,
                    Some(ProbeState::Failed(attempt)) if *attempt < MAX_PROBE_ATTEMPTS => {
                        attempt + 1
                    }
                    _ => continue,
                };
                fresh.push(citation.probe.clone());
                self.checked
                    .insert(citation.probe.clone(), ProbeState::Pending(attempt));
            }
            if !candidates.is_empty() {
                self.pending.insert(seq, candidates);
            }
        }
        fresh
    }

    /// Publishes answers whose checks have returned and returns sequences with changed destinations.
    /// Keeps failed citations queued while any of their probes can still retry.
    fn settled(&mut self) -> Vec<TimelineSeq> {
        let mut changed = Vec::new();
        self.pending.retain(|seq, candidates| {
            if candidates.iter().any(|citation| {
                matches!(
                    self.checked.get(&citation.probe),
                    Some(ProbeState::Pending(_))
                )
            }) {
                return true;
            }
            let mut retry = false;
            let mut files = Confirmed::new();
            for citation in candidates {
                match self.checked.get(&citation.probe) {
                    Some(ProbeState::Exists) => {
                        files
                            .entry(citation.code.clone())
                            .or_insert_with(|| citation.absolute.clone());
                    }
                    Some(ProbeState::Failed(attempt)) if *attempt < MAX_PROBE_ATTEMPTS => {
                        retry = true;
                    }
                    _ => {}
                }
            }
            let previous = self.confirmed.get(seq);
            if !files.is_empty() && previous.is_none_or(|paths| *paths.files != files) {
                let generation = previous.map_or(1, |paths| paths.generation + 1);
                self.confirmed.insert(
                    *seq,
                    AnswerPaths {
                        files: Arc::new(files),
                        generation,
                    },
                );
                changed.push(*seq);
            }
            if retry {
                self.seen.remove(seq);
            }
            retry
        });
        changed
    }
}

/// Returns the destinations cited by `text`, searching the `child` before the Workspace `root`.
fn citations(text: &str, root: &Path, child: Option<(WorktreeId, &Path)>) -> Vec<Citation> {
    let candidates = path_candidates(text);
    let session = child.map_or(root, |(_, path)| path);
    let roots = child
        .filter(|(_, path)| *path != root)
        .map(|(id, path)| (Some(id), path))
        .into_iter()
        .chain([(None, root)]);
    roots
        .flat_map(|(worktree, lookup)| {
            asked_paths(&candidates, (session, lookup))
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
    pub(crate) fn confirmed_paths(&self, seq: TimelineSeq) -> Option<&Arc<Confirmed>> {
        self.paths.confirmed.get(&seq).map(|paths| &paths.files)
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
                Arc::clone(confirmed),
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
        self.paths.confirmed.insert(
            seq,
            AnswerPaths {
                files: Arc::new(confirmed.into_iter().collect()),
                generation: 1,
            },
        );
        self
    }

    /// Returns the parser generation of the answer at `seq`, zero until it gains confirmed files.
    pub(crate) fn generation(&self, seq: TimelineSeq) -> u64 {
        self.paths
            .confirmed
            .get(&seq)
            .map_or(0, |paths| paths.generation)
    }

    /// Starts any new file checks for the settled rows and publishes cached results in `cx`.
    pub(super) fn ask_paths(&mut self, cx: &mut Context<'_, Self>) {
        if self.suspended || self.paths.scanning || self.paths.revision == Some(self.revision) {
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

    /// Scans settled answers in the `root` and optional `child` of `workspace`.
    /// Uses the background executor in `cx` for answers above the synchronous parse limit.
    fn ask_paths_in(
        &mut self,
        workspace: WorkspaceId,
        root: &Path,
        child: Option<(WorktreeId, &Path)>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.paths.revision == Some(self.revision)
            || self.paths.scanning
            || self.client.is_none()
            || self.io.is_none()
        {
            return;
        }
        self.paths.revision = Some(self.revision);
        let mut ready = Vec::new();
        let mut large = Vec::new();
        for (seq, text) in self.rows.iter().filter_map(settled_markdown) {
            if !self.paths.seen.insert(seq) {
                continue;
            }
            if let Some(cached) = self.paths.pending.remove(&seq) {
                ready.push((seq, cached));
            } else if text.len() > SYNC_BYTES {
                large.push((seq, text.to_owned()));
            } else {
                ready.push((seq, citations(text, root, child)));
            }
        }
        if large.is_empty() {
            self.check_paths(workspace, ready, cx);
            return;
        }

        self.paths.scanning = true;
        let root = root.to_path_buf();
        let child = child.map(|(id, path)| (id, path.to_path_buf()));
        let scan = cx.background_spawn(async move {
            let child = child.as_ref().map(|(id, path)| (*id, path.as_path()));
            ready.extend(
                large
                    .into_iter()
                    .map(|(seq, text)| (seq, citations(&text, &root, child))),
            );
            ready
        });
        cx.spawn(async move |timeline, cx| {
            let entries = scan.await;
            let _gone = timeline.update(cx, |timeline, cx| {
                timeline.paths.scanning = false;
                timeline.check_paths(workspace, entries, cx);
                timeline.ask_paths(cx);
            });
        })
        .detach();
    }

    /// Registers scanned `entries`, asks about new probes in `workspace`, and publishes in `cx`.
    /// Queues the entries for the next scan pass if the lookup connection is unavailable.
    fn check_paths(
        &mut self,
        workspace: WorkspaceId,
        entries: Vec<(TimelineSeq, Vec<Citation>)>,
        cx: &mut Context<'_, Self>,
    ) {
        let (Some(client), Some(io)) = (&self.client, &self.io) else {
            self.paths.revision = None;
            for (seq, candidates) in entries {
                self.paths.seen.remove(&seq);
                self.paths.pending.insert(seq, candidates);
            }
            return;
        };
        let fresh = self.paths.collect(entries);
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

    /// Remeasures answers with changed destinations and notifies `cx`.
    fn publish_paths(&mut self, cx: &mut Context<'_, Self>) {
        let changed = self.paths.settled();
        if changed.is_empty() {
            return;
        }
        for seq in changed {
            if let Some(index) = self.row_index(seq) {
                self.list.remeasure_items(index..index + 1);
            }
        }
        cx.notify();
    }
}

/// Asks through `client` on `io` about `paths` in the optional `worktree` of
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
                let probe = Probe { worktree, path };
                let Some(ProbeState::Pending(attempt)) =
                    timeline.paths.checked.get(&probe).copied()
                else {
                    continue;
                };
                let state = match &existing {
                    Some(existing) if existing.contains(&probe.path) => ProbeState::Exists,
                    Some(_) => ProbeState::Missing,
                    None => ProbeState::Failed(attempt),
                };
                timeline.paths.checked.insert(probe, state);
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

    use super::{KnownPaths, ProbeState, SessionTimeline, citations};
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

    /// Waits for the preferred Child result and uses a confirmed fallback on failure.
    #[test]
    fn paths_use_the_workspace_file_when_the_child_lookup_fails() {
        let root = Path::new("/workspace");
        let child_root = Path::new("/child");
        let child = WorktreeId::from_uuid(uuid::Uuid::from_u128(7));
        let seq = TimelineSeq(1);
        for (state, destination) in [
            (ProbeState::Failed(1), root.join("src/a.rs")),
            (ProbeState::Exists, child_root.join("src/a.rs")),
            (ProbeState::Missing, root.join("src/a.rs")),
        ] {
            let mut known = KnownPaths::default();
            let candidates = citations("`src/a.rs`", root, Some((child, child_root)));
            let probes = known.collect(vec![(seq, candidates)]);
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
                .and_then(|paths| paths.files.get("src/a.rs"));
            assert_eq!(found, Some(&destination));
        }
    }

    /// Checks that a failed lookup in `cx` is retried only on a later timeline revision.
    #[gpui::test]
    fn paths_retry_a_failed_lookup_on_the_next_revision(cx: &mut TestAppContext) {
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let fake = FakeDaemon::start(move |request| {
            if request.get("review") == Some(&json!("existing_files"))
                && calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed) > 0
            {
                json!({"ok": {"type": "review", "review": "existing", "paths": ["a.rs"]}})
            } else {
                crate::state::fake_daemon::done()
            }
        });
        let runtime = runtime::start().unwrap();
        let timeline = connected(&fake, &runtime, cx);
        feed(
            &timeline,
            view(vec![text(1, "`a.rs`")], Vec::new(), false),
            cx,
        );
        ask(&timeline, cx);
        wait_until(cx, |cx| {
            timeline.read_with(cx, |timeline, _| {
                !timeline
                    .paths
                    .checked
                    .values()
                    .any(|state| matches!(state, ProbeState::Pending(_)))
            })
        });
        ask(&timeline, cx);
        assert_eq!(fake.requests("review").len(), 1);
        timeline.update(cx, |timeline, _| timeline.revision += 1);
        ask(&timeline, cx);
        wait_until(cx, |cx| {
            timeline.read_with(cx, |timeline, _| timeline.generation(TimelineSeq(1)) == 1)
        });
        assert_eq!(fake.requests("review").len(), 2);
    }

    /// Stops asking after three failed lookups and leaves the answer as inline code in `cx`.
    #[gpui::test]
    fn paths_stop_retrying_after_three_failures(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(|_| crate::state::fake_daemon::done());
        let runtime = runtime::start().unwrap();
        let timeline = connected(&fake, &runtime, cx);
        feed(
            &timeline,
            view(vec![text(1, "`a.rs`")], Vec::new(), false),
            cx,
        );
        for expected in [1, 2, 3, 3, 3] {
            ask(&timeline, cx);
            wait_until(cx, |cx| {
                timeline.read_with(cx, |timeline, _| {
                    !timeline
                        .paths
                        .checked
                        .values()
                        .any(|state| matches!(state, ProbeState::Pending(_)))
                })
            });
            assert_eq!(fake.requests("review").len(), expected);
            timeline.update(cx, |timeline, _| timeline.revision += 1);
        }
        timeline.read_with(cx, |timeline, _| {
            assert!(timeline.confirmed_paths(TimelineSeq(1)).is_none());
        });
    }

    /// Resumes a completed background scan when the lookup connection returns in `cx`.
    #[gpui::test]
    fn paths_resume_a_scan_finished_without_io(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(
            |_| json!({"ok": {"type": "review", "review": "existing", "paths": ["a.rs"]}}),
        );
        let runtime = runtime::start().unwrap();
        let timeline = connected(&fake, &runtime, cx);
        let markdown = format!("{} `a.rs`", "word ".repeat(1024));
        feed(
            &timeline,
            view(vec![text(1, &markdown)], Vec::new(), false),
            cx,
        );
        let io = timeline.update(cx, |timeline, cx| {
            let workspace = timeline.summary().unwrap().workspace;
            timeline.ask_paths_in(workspace, Path::new("/workspace"), None, cx);
            assert!(timeline.paths.scanning);
            timeline.io.take()
        });
        wait_until(cx, |cx| {
            timeline.read_with(cx, |timeline, _| !timeline.paths.scanning)
        });
        assert_eq!(fake.requests("review"), [] as [serde_json::Value; 0]);
        timeline.update(cx, |timeline, _| timeline.io = io);
        ask(&timeline, cx);
        assert!(!timeline.read_with(cx, |timeline, _| timeline.paths.scanning));
        wait_until(cx, |cx| {
            timeline.read_with(cx, |timeline, _| timeline.generation(TimelineSeq(1)) == 1)
        });
        assert_eq!(fake.requests("review").len(), 1);
    }

    /// Large settled answers start their file lookups only after the background scan in `cx`.
    #[gpui::test]
    fn paths_scan_large_answers_in_the_background(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(
            |_| json!({"ok": {"type": "review", "review": "existing", "paths": ["a.rs"]}}),
        );
        let runtime = runtime::start().unwrap();
        let timeline = connected(&fake, &runtime, cx);
        let markdown = format!("{} `a.rs`", "word ".repeat(1024));
        feed(
            &timeline,
            view(vec![text(1, &markdown)], Vec::new(), false),
            cx,
        );
        timeline.update(cx, |timeline, cx| {
            let workspace = timeline.summary().unwrap().workspace;
            let child = WorktreeId::from_uuid(uuid::Uuid::from_u128(7));
            timeline.ask_paths_in(
                workspace,
                Path::new("/workspace"),
                Some((child, Path::new("/child"))),
                cx,
            );
            assert!(timeline.paths.checked.is_empty());
        });
        wait_until(cx, |cx| {
            timeline.read_with(cx, |timeline, _| {
                timeline
                    .confirmed_paths(TimelineSeq(1))
                    .and_then(|paths| paths.get("a.rs"))
                    .is_some_and(|path| path == Path::new("/child/a.rs"))
            })
        });
        assert_eq!(fake.requests("review").len(), 2);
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
