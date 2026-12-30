//! The review scenes' and view tests' data, fed the way the daemon's answers are: a
//! Workspace that changed nine files in every status, two commits, its
//! comments (yours, its agent's, a resolved one, GitHub's), its todos, its
//! pull request in each state, its worktree, and a Rust file's diff with
//! three hunks. Fixed ids and times, literal paths, no emoji (phase 7
//! §4.2 rule 4).

use std::sync::Arc;

use ensemblr_client::{
    ChangeList, ChangeTotals, ChecksView, CommentView, CommitInfo, ConflictList, DirEntry,
    DirEntryKind, DirListing, FileDiff, GitOperation, GitStatusView, GithubThreads, HunkWords,
    LineWords, RefreshFailure, RefreshProblem, ReviewView, TextAnswer, TextMeta,
};
use ensemblr_core::forge::Forge;
use ensemblr_core::review::anchor::{Anchor, Placement, Side};
use ensemblr_core::review::comment::{Comment, CommentAuthor, Reply, Resolution};
use ensemblr_core::review::hunks::HunkSpan;
use ensemblr_core::review::pr::{
    Approvals, CheckState, ForgeComment, ForgeThread, MergeDetail, PrPill, PrState,
};
use ensemblr_core::review::todo::Todo;
use ensemblr_core::review::{
    ChangeStatus, CommentId, CommitId, ContentHash, DiffSource, Lines as Counts, ReplyId, TodoId,
};
use ensemblr_core::{RepoPath, SessionId};

use crate::model::review::changes::testing::file;
use crate::model::review::checks::testing::{check, gitlab_view, job, view};
use crate::model::review::text::Lines;
use crate::model::workspaces::testing::workspace_id;
use crate::state::review::code_doc::{Content, SideDoc};

/// The Workspace the crowded fixture selects (`ui::snapshots::fixtures`).
const SELECTED: u128 = 1;

/// The frozen clock, as `ensemblr_ui::snapshots::FROZEN_AT`.
const NOW: i64 = 1_792_000_000_000;

/// A minute.
const MINUTE: i64 = 60_000;

fn path(text: &str) -> RepoPath {
    RepoPath::parse(text).unwrap_or_else(|_| panic!("{text} is a path"))
}

/// The diff's file.
pub(crate) const DIFF_PATH: &str = "src/state/review.rs";

/// Nine changed files, one in every status, two marked viewed, a rebase
/// stopped on the conflict.
pub(crate) fn changes() -> ChangeList {
    let renamed = file(
        "src/model/rows.rs",
        ChangeStatus::Renamed {
            from: path("src/model/diff_rows.rs"),
        },
        14,
        9,
    );
    let mut binary = file("assets/icon.png", ChangeStatus::Modified, 0, 0);
    binary.lines = None;
    binary.binary = true;
    let files = vec![
        file("src/merge.rs", ChangeStatus::Conflicted, 4, 4),
        file("README.md", ChangeStatus::Modified, 6, 2),
        file("src/ui/code_surface.rs", ChangeStatus::Added, 342, 0),
        file("src/ui/changes.rs", ChangeStatus::Modified, 48, 12),
        file(DIFF_PATH, ChangeStatus::Modified, 12, 7),
        file("src/legacy/old_diff.rs", ChangeStatus::Deleted, 0, 88),
        renamed,
        file("notes/scratch.md", ChangeStatus::Untracked, 12, 0),
        binary,
    ];
    let mut list =
        crate::model::review::changes::testing::list(files, &["README.md", "src/ui/changes.rs"]);
    list.operation = Some(GitOperation::Rebase);
    list.base = ensemblr_core::BaseBranch::new("main").ok();
    list.totals = ChangeTotals {
        files: 9,
        added: 438,
        removed: 122,
        ahead: 6,
        behind: 1,
    };
    list
}

/// The same files with nothing stopped and no conflict.
pub(crate) fn quiet_changes() -> ChangeList {
    let mut list = changes();
    list.files.remove(0);
    list.operation = None;
    list
}

/// Nothing changed.
pub(crate) fn no_changes() -> ChangeList {
    let mut list = changes();
    list.files.clear();
    list.viewed.clear();
    list.operation = None;
    list
}

/// The branch's commits, newest first.
pub(crate) fn commits() -> Vec<CommitInfo> {
    let commit = |seed: u8, subject: &str, minutes: i64| CommitInfo {
        id: CommitId::from_bytes([seed; 20]),
        subject: subject.to_owned(),
        author: "Ada Moreau".to_owned(),
        at: NOW - minutes * MINUTE,
    };
    vec![
        commit(
            0xa4,
            "Lay out the diff rows once and splice them on change",
            42,
        ),
        commit(0x3c, "Highlight both sides off the UI thread", 180),
    ]
}

fn anchor(line: u32, excerpt: &str) -> Anchor {
    Anchor {
        side: Side::New,
        line: Some(line),
        content: ContentHash::from_bytes([9; 20]),
        line_hash: None,
        before: Vec::new(),
        after: Vec::new(),
        excerpt: excerpt.to_owned(),
    }
}

fn comment(id: u128, line: u32, body: &str, author: CommentAuthor, minutes: i64) -> Comment {
    Comment {
        id: CommentId::from_uuid(uuid::Uuid::from_u128(id)),
        path: path(DIFF_PATH),
        anchor: anchor(line, ""),
        body: body.to_owned(),
        author,
        at: NOW - minutes * MINUTE,
        replies: Vec::new(),
        resolved: None,
    }
}

/// The Session the agent comments as: the selected Workspace's.
fn agent() -> CommentAuthor {
    CommentAuthor::Agent {
        session: SessionId::from_uuid(workspace_id(SELECTED).uuid()),
    }
}

/// Four of Ensemblr's comments (one with a reply, one resolved, one
/// outdated), one of GitHub's threads, three todos.
pub(crate) fn review() -> ReviewView {
    let mut asked = comment(
        1,
        30,
        "This runs on every notify from the app. Can it return early when the shown Workspace didn't change?",
        CommentAuthor::User,
        26,
    );
    asked.replies.push(Reply {
        id: ReplyId::from_uuid(uuid::Uuid::from_u128(11)),
        body: "Yes: `reconcile` compares the Workspace first and only resubscribes when it moved."
            .to_owned(),
        author: agent(),
        at: NOW - 18 * MINUTE,
    });
    let agents = comment(
        2,
        38,
        "Following starts again here only when the Workspace moved, so a notify from the layout costs nothing.",
        agent(),
        12,
    );
    let mut resolved = comment(
        3,
        2,
        "BTreeMap keeps the follows in order for the debug view.",
        CommentAuthor::User,
        90,
    );
    resolved.resolved = Some(Resolution {
        by: CommentAuthor::User,
        at: NOW - 60 * MINUTE,
    });
    let mut outdated = comment(4, 55, "Use the shared Lru here.", CommentAuthor::User, 300);
    outdated.anchor = anchor(55, "let cache = HashMap::new();");
    let views = vec![
        CommentView {
            comment: asked,
            placement: Placement::At { line: 30 },
        },
        CommentView {
            comment: agents,
            placement: Placement::At { line: 38 },
        },
        CommentView {
            comment: resolved,
            placement: Placement::At { line: 2 },
        },
        CommentView {
            comment: outdated,
            placement: Placement::Outdated,
        },
    ];
    ReviewView {
        comments: views,
        github: GithubThreads {
            threads: vec![ForgeThread {
                path: Some(path(DIFF_PATH)),
                line: Some(35),
                original_line: Some(35),
                side: Side::New,
                resolved: false,
                outdated: false,
                comments: vec![ForgeComment {
                    login: "mkovacs".to_owned(),
                    body: "Does this keep the scroll position when a comment lands above the viewport?".to_owned(),
                    url: "https://github.com/ensemblr-hq/ensemblr/pull/482#discussion_r1849302".to_owned(),
                    at: NOW - 35 * MINUTE,
                }],
            }],
            fetched_at: Some(NOW - 2 * MINUTE),
            failure: None,
        },
        todos: vec![
            todo(1, "Check split view at exactly 900 px", false),
            todo(2, "Run just ui-snapshots on the Mac", false),
            todo(3, "Rebase onto main", true),
        ],
    }
}

fn todo(id: u128, text: &str, done: bool) -> Todo {
    Todo {
        id: TodoId::from_uuid(uuid::Uuid::from_u128(100 + id)),
        text: text.to_owned(),
        done,
    }
}

/// The branch: three files uncommitted, two commits unpushed.
fn git() -> GitStatusView {
    GitStatusView {
        uncommitted: 3,
        unpushed: 2,
        upstream: Some("origin/ada/review-diff".to_owned()),
        ahead: 6,
        behind: 1,
        head: None,
    }
}

/// The pull request in `pill`'s state, its checks to match.
pub(crate) fn checks(pill: PrPill) -> ChecksView {
    let passed = [
        "lint",
        "test (linux)",
        "test (macos)",
        "doctor",
        "deny",
        "snapshots",
    ];
    let mut listed: Vec<_> = passed
        .iter()
        .map(|name| check(name, CheckState::Pass))
        .collect();
    let state = match pill {
        PrPill::Draft => PrState::Draft,
        PrPill::Merged => PrState::Merged {
            at: NOW - 5 * MINUTE,
        },
        PrPill::Closed => PrState::Closed,
        PrPill::Open | PrPill::Checking | PrPill::Failing | PrPill::Conflicting | PrPill::Ready => {
            PrState::Open
        }
    };
    match pill {
        PrPill::Checking => {
            listed[1].state = CheckState::Pending;
            listed[2].state = CheckState::Pending;
        }
        PrPill::Failing => {
            listed[1].state = CheckState::Fail;
            listed.push(check("bench", CheckState::Cancelled));
        }
        _ => listed.push(check("docs", CheckState::Skipped)),
    }
    let mut checks = view(state, pill, listed);
    checks.git = GitStatusView {
        uncommitted: 0,
        unpushed: 0,
        ..git()
    };
    checks.deployment = Some("https://pr-482.preview.ensemblr.dev".to_owned());
    checks.fetched_at = Some(NOW - MINUTE);
    checks
}

/// A ready pull request the worktree has moved past: three files
/// uncommitted, two commits unpushed, so the band asks to update it.
pub(crate) fn unshipped() -> ChecksView {
    let mut checks = checks(PrPill::Ready);
    checks.git = git();
    checks
}

/// Merged, the worktree still on its head with nothing uncommitted (so the
/// band has no ⋮), its preview on Vercel.
pub(crate) fn merged() -> ChecksView {
    let mut checks = checks(PrPill::Merged);
    checks.git.head = checks.pr.as_ref().map(|pr| pr.head);
    checks.deployment = Some("https://ensemblr-git-ada-review-diff.vercel.app".to_owned());
    checks
}

/// Ready, but GitHub couldn't be asked for 14 minutes.
pub(crate) fn refresh_failed() -> ChecksView {
    let mut checks = checks(PrPill::Open);
    checks.failure = Some(RefreshFailure {
        problem: RefreshProblem::GhNotAuthenticated,
        since: NOW - 14 * MINUTE,
    });
    checks
}

/// No pull request yet; a conflict in progress.
pub(crate) fn no_pr() -> ChecksView {
    ChecksView {
        github: true,
        fetched_at: Some(NOW - MINUTE),
        git: git(),
        conflicts: ConflictList {
            operation: Some(GitOperation::Rebase),
            in_progress: vec![path("src/merge.rs")],
            against_base: Vec::new(),
            base: ensemblr_core::BaseBranch::new("main").ok(),
        },
        ..ChecksView::default()
    }
}

/// gh isn't installed: no pull request can be followed.
pub(crate) fn gh_missing() -> ChecksView {
    ChecksView {
        github: true,
        git: git(),
        failure: Some(RefreshFailure {
            problem: RefreshProblem::GhUnavailable,
            since: NOW - 3 * MINUTE,
        }),
        ..ChecksView::default()
    }
}

/// A merge request on GitLab in `pill`'s state: jobs in three stages, the
/// branch pushed, GitLab's own words on the merge and its approvals.
pub(crate) fn gitlab_checks(pill: PrPill) -> ChecksView {
    let mut jobs = vec![
        job("compile", CheckState::Pass, "build"),
        job("lint", CheckState::Pass, "build"),
        job("unit", CheckState::Pass, "test"),
        job("e2e", CheckState::Pass, "test"),
        job("deploy-review", CheckState::Pass, "deploy"),
    ];
    let detail = match pill {
        PrPill::Checking => {
            jobs[2].state = CheckState::Pending;
            jobs[3].state = CheckState::Pending;
            MergeDetail::ChecksRunning
        }
        PrPill::Failing => {
            jobs[2].state = CheckState::Fail;
            jobs[3].state = CheckState::Cancelled;
            MergeDetail::ChecksMustPass
        }
        _ => MergeDetail::Mergeable,
    };
    let state = if pill == PrPill::Draft {
        PrState::Draft
    } else {
        PrState::Open
    };
    let mut checks = gitlab_view(state, pill, jobs);
    checks.git = GitStatusView {
        uncommitted: 0,
        unpushed: 0,
        ..git()
    };
    checks.fetched_at = Some(NOW - MINUTE);
    if let Some(pr) = checks.pr.as_mut() {
        pr.merge_detail = Some(detail);
        pr.approvals = Some(Approvals {
            approved: pill == PrPill::Ready,
            left: Some(u32::from(pill != PrPill::Ready)),
        });
    }
    checks
}

/// A GitLab pipeline with a job that failed and may, and one that waits to
/// be started, beside the passed ones.
pub(crate) fn gitlab_warning_and_manual() -> ChecksView {
    let mut checks = gitlab_checks(PrPill::Ready);
    if let Some(pr) = checks.pr.as_mut() {
        pr.checks
            .push(job("flaky-integration", CheckState::Warning, "test"));
        pr.checks
            .push(job("deploy-production", CheckState::Manual, "deploy"));
    }
    checks
}

/// GitLab didn't say how many approvals are missing.
pub(crate) fn gitlab_unknown_approvals() -> ChecksView {
    let mut checks = gitlab_checks(PrPill::Open);
    if let Some(pr) = checks.pr.as_mut() {
        pr.approvals = Some(Approvals {
            approved: false,
            left: None,
        });
        pr.merge_detail = Some(MergeDetail::NotApproved);
    }
    checks
}

/// The branch was pushed and GitLab still shows the head from before: the
/// checks on show are the previous run's.
pub(crate) fn gitlab_awaiting_head() -> ChecksView {
    let mut checks = gitlab_checks(PrPill::Checking);
    checks.pushed_head = Some(CommitId::from_bytes([9; 20]));
    checks
}

/// glab isn't installed: no merge request can be followed.
pub(crate) fn glab_missing() -> ChecksView {
    ChecksView {
        github: false,
        forge: Some(Forge::Gitlab),
        git: git(),
        failure: Some(RefreshFailure {
            problem: RefreshProblem::GlabUnavailable,
            since: NOW - 3 * MINUTE,
        }),
        ..ChecksView::default()
    }
}

/// glab isn't signed in to the host: the last good merge request shows,
/// with the command that signs in.
pub(crate) fn glab_signed_out() -> ChecksView {
    let mut checks = gitlab_checks(PrPill::Open);
    checks.failure = Some(RefreshFailure {
        problem: RefreshProblem::GlabNotAuthenticated {
            host: "gitlab.com".to_owned(),
        },
        since: NOW - 14 * MINUTE,
    });
    checks
}

/// The file or folder at `text` in a listing, `ignored` by git or not.
pub(crate) fn entry(text: &str, kind: DirEntryKind, ignored: bool) -> DirEntry {
    DirEntry {
        path: path(text),
        kind,
        ignored,
        large: text.ends_with("node_modules"),
    }
}

/// The worktree's root, `src` open, its `ui` folder open with a page left.
pub(crate) fn listings() -> Vec<DirListing> {
    let dir = DirEntryKind::Directory;
    let file = DirEntryKind::File;
    vec![
        DirListing {
            dir: None,
            entries: vec![
                entry(".github", dir, false),
                entry("assets", dir, false),
                entry("docs", dir, false),
                entry("node_modules", dir, true),
                entry("src", dir, false),
                entry("target", dir, true),
                entry("Cargo.lock", file, false),
                entry("Cargo.toml", file, false),
                entry("README.md", file, false),
                entry("justfile", file, false),
            ],
            more: 0,
        },
        DirListing {
            dir: Some(path("src")),
            entries: vec![
                entry("src/legacy", dir, false),
                entry("src/model", dir, false),
                entry("src/state", dir, false),
                entry("src/ui", dir, false),
                entry("src/lib.rs", file, false),
                entry("src/main.rs", file, false),
                entry("src/merge.rs", file, false),
            ],
            more: 0,
        },
        DirListing {
            dir: Some(path("src/ui")),
            entries: vec![
                entry("src/ui/changes.rs", file, false),
                entry("src/ui/checks.rs", file, false),
                entry("src/ui/code_surface.rs", file, false),
                entry("src/ui/dialogs.rs", file, false),
            ],
            more: 1_284,
        },
    ]
}

/// A root like this repository's, with one of each kind of file the
/// icons tell apart, and `.github` and `src` open.
pub(crate) fn mixed_listings() -> Vec<DirListing> {
    let dir = DirEntryKind::Directory;
    let file = DirEntryKind::File;
    let root = [
        (".cargo", dir, false),
        (".context", dir, true),
        (".github", dir, false),
        ("apps", dir, false),
        ("nix", dir, false),
        ("src", dir, false),
        ("tests", dir, false),
        (".editorconfig", file, false),
        (".envrc", file, false),
        (".gitignore", file, false),
        ("AGENTS.md", file, false),
        ("Cargo.lock", file, false),
        ("Cargo.toml", file, false),
        ("Dockerfile", file, false),
        ("GLOSSARY.md", file, false),
        ("LICENSE-APACHE", file, false),
        ("README.md", file, false),
        ("deny.toml", file, false),
        ("flake.lock", file, false),
        ("flake.nix", file, false),
        ("justfile", file, false),
        ("logo.svg", file, false),
        ("package.json", file, false),
        ("rust-toolchain.toml", file, false),
    ];
    vec![
        DirListing {
            dir: None,
            entries: root
                .iter()
                .map(|(name, kind, ignored)| entry(name, *kind, *ignored))
                .collect(),
            more: 0,
        },
        DirListing {
            dir: Some(path(".github")),
            entries: vec![entry(".github/workflows", dir, false)],
            more: 0,
        },
        DirListing {
            dir: Some(path("src")),
            entries: [
                "src/lib.rs",
                "src/app.tsx",
                "src/build.sh",
                "src/schema.json",
            ]
            .iter()
            .map(|name| entry(name, file, false))
            .collect(),
            more: 0,
        },
    ]
}

/// The diff's old side.
const OLD: &str = r"//! The review side of the Main window: the shown Workspace's feeds.

use std::collections::HashMap;

use ensemblr_client::{ChangeList, ChecksView, ReviewView};
use ensemblr_core::WorkspaceId;
use gpui::{Context, Entity, Task};

use crate::state::app::AppState;

/// What the feeds last said about the shown Workspace.
#[derive(Debug, Default)]
pub(crate) struct Shown {
    pub(crate) workspace: Option<WorkspaceId>,
    pub(crate) changes: Option<ChangeList>,
    pub(crate) review: Box<ReviewView>,
    pub(crate) checks: Option<Box<ChecksView>>,
}

/// The review side of one Main window.
pub(crate) struct ReviewState {
    app: Entity<AppState>,
    shown: Shown,
    follows: HashMap<WorkspaceId, Task<()>>,
}

impl ReviewState {
    /// Starts and stops the feeds for what shows now.
    fn reconcile(&mut self, cx: &mut Context<'_, Self>) {
        let workspace = self.app.read(cx).selected();
        self.shown = Shown {
            workspace,
            ..Shown::default()
        };
        if let Some(workspace) = workspace {
            self.follow(workspace, cx);
        }
        cx.notify();
    }

    /// Follows `workspace`'s change list.
    fn follow(&mut self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        let task = cx.spawn(async move |this, cx| {
            let _ = (this, cx, workspace);
        });
        self.follows.insert(workspace, task);
    }

    /// Takes in a change list.
    pub(crate) fn receive_changes(&mut self, list: ChangeList, cx: &mut Context<'_, Self>) {
        self.shown.changes = Some(list);
        cx.notify();
    }
}
";

/// The old side, its edits, and the new side with its hunks.
pub(crate) fn diff_texts() -> (Lines, Lines, Vec<HunkSpan>) {
    let old: Vec<&str> = OLD.lines().collect();
    let edits: [(usize, usize, &[&str]); 3] = [
        (2, 1, &["use std::collections::BTreeMap;"]),
        (
            29,
            5,
            &[
                "        let workspace = Self::shown_workspace(self.app.read(cx));",
                "        if workspace == self.shown.workspace {",
                "            return;",
                "        }",
                "        self.shown = Shown {",
                "            workspace,",
                "            revision: self.shown.revision + 1,",
                "            ..Shown::default()",
                "        };",
            ],
        ),
        (
            51,
            1,
            &["        self.shown.revision += 1;", "        cx.notify();"],
        ),
    ];
    let mut new: Vec<String> = Vec::new();
    let mut hunks = Vec::new();
    let mut at = 0;
    for (start, len, lines) in edits {
        new.extend(old[at..start].iter().map(|line| (*line).to_owned()));
        let from = u32::try_from(new.len()).unwrap_or(0);
        new.extend(lines.iter().map(|line| (*line).to_owned()));
        hunks.push(HunkSpan {
            old: u32::try_from(start).unwrap_or(0)..u32::try_from(start + len).unwrap_or(0),
            new: from..u32::try_from(new.len()).unwrap_or(0),
        });
        at = start + len;
    }
    new.extend(old[at..].iter().map(|line| (*line).to_owned()));
    let text = |lines: Vec<String>| Lines::new(Arc::from(lines.join("\n") + "\n"));
    let old = text(old.iter().map(|line| (*line).to_owned()).collect());
    (old, text(new), hunks)
}

/// The diff, as its document holds it.
pub(crate) fn diff_content() -> Content {
    let (old, new, hunks) = diff_texts();
    let meta = |lines: &Lines, seed: u8| TextMeta {
        hash: Some(ContentHash::from_bytes([seed; 20])),
        lines: lines.len(),
        bytes: u64::try_from(lines.text().len()).unwrap_or(0),
        binary: false,
        truncated: false,
    };
    let (old_meta, new_meta) = (meta(&old, 0x51), meta(&new, 0x52));
    Content::Diff {
        diff: Box::new(FileDiff {
            path: path(DIFF_PATH),
            status: ChangeStatus::Modified,
            key: ensemblr_client::DiffKey {
                old: old_meta.hash,
                new: new_meta.hash,
            },
            old: old_meta,
            new: new_meta,
            hunks,
            lines: Some(Counts {
                added: 12,
                removed: 7,
            }),
            texts: Vec::new(),
        }),
        old: SideDoc {
            meta: old_meta,
            lines: Some(old),
        },
        new: SideDoc {
            meta: new_meta,
            lines: Some(new),
        },
        conflict: None,
        markers: None,
    }
}

/// The diff's changed words: the import's type, the line that counts.
pub(crate) fn words() -> Vec<HunkWords> {
    vec![HunkWords {
        hunk: 0,
        old: vec![LineWords {
            line: 2,
            ranges: vec![std::ops::Range { start: 22, end: 29 }],
        }],
        new: vec![LineWords {
            line: 2,
            ranges: vec![std::ops::Range { start: 22, end: 30 }],
        }],
    }]
}

/// A conflict: ours against theirs, in progress.
pub(crate) fn conflict_content() -> Content {
    let Content::Diff { diff, old, new, .. } = diff_content() else {
        return Content::Loading;
    };
    Content::Diff {
        diff,
        old,
        new,
        conflict: Some(ensemblr_client::ConflictKind::InProgress),
        markers: None,
    }
}

/// The release notes, outside the worktree, with a flat frontmatter.
const NOTES: &str = "---\ntitle: Ensemblr 0.3 release notes\nowner: ada\nstatus: draft\n---\n# Ensemblr 0.3\n\nThe diff now lives in its own **code surface**: unified or split, wrapped or not, with comments on any line.\n\n## What changed\n\n- Changes lists every status, conflicts first.\n- Checks follows the pull request while its tab shows.\n- Merging takes two steps and closes the issue out.\n\n```rust\nlet rows = diff_rows::diff(&hunks, texts, layout, &expanded, &notes);\n```\n\nSee [the phase notes](../plan/phase-10.md) for the rest.\n";

/// The notes as a file the daemon read.
pub(crate) fn notes_content() -> Content {
    let lines = Lines::new(Arc::from(NOTES));
    Content::File {
        answer: Box::new(TextAnswer {
            hash: ContentHash::from_bytes([0x77; 20]),
            text: Some(NOTES.to_owned()),
            bytes: u64::try_from(NOTES.len()).unwrap_or(0),
            lines: lines.len(),
            truncated: false,
            outside: true,
            resolved: Some("/home/ada/notes/release-0.3.md".into()),
        }),
        lines: Some(lines),
        root: None,
    }
}

/// A pasted picture as a file the daemon read: binary, no text.
pub(crate) fn picture_content() -> Content {
    Content::File {
        answer: Box::new(TextAnswer {
            hash: ContentHash::from_bytes([0x88; 20]),
            text: None,
            bytes: 67_482,
            lines: 0,
            truncated: false,
            outside: false,
            resolved: None,
        }),
        lines: None,
        root: None,
    }
}

/// The source each diff scene reads.
pub(crate) const SOURCE: DiffSource = DiffSource::AllChanges;
