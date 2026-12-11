//! The Checks tab's rows (plan §1.7, ADR 0150): the pull request's title
//! and description, the editor, Git status, the conflicts, the checks
//! failing first, the comments unresolved first, then the todos. Its one
//! question is "can this be merged, and if not, what is in the way?", so
//! the band pinned over these rows leads with the pull request's state
//! and its next action.

use ensemblr_client::{ChecksView, ReviewView};
use ensemblr_core::forge::Forge;
use ensemblr_core::review::pr::{Approvals, Check, CheckState, PrPill, PrState, awaiting_push};

use crate::command::review::ReviewCommand;
use crate::model::work_state::Busy;

/// A section of the tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Section {
    /// The checks.
    Checks,
    /// The comments, Ensemblr's and GitHub's.
    Comments,
    /// The user's todos.
    Todos,
    /// Git status: the branch against its upstream and base.
    Branch,
    /// The files that conflict.
    Conflicts,
}

/// The next thing to do with the pull request: the header's one primary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Next {
    /// The repository isn't on GitHub: nothing.
    NotGithub,
    /// No pull request yet.
    Create,
    /// The last was closed unmerged: archive the Workspace. Continue isn't
    /// offered, which forks from the base and would leave the closed pull
    /// request's commits behind (ADR 0156); a fresh pull request sits in
    /// the menu.
    Closed,
    /// It was merged: the work is done, so archive the Workspace (Ensemblr
    /// 0.2 offers it rather than doing it while archive-on-merge is off),
    /// or continue it on a new branch from the updated base (ADR 0156).
    Archive,
    /// Uncommitted files the pull request doesn't have yet: the agent
    /// commits and pushes them (ADR 0159).
    CommitPush,
    /// Commits made but not pushed: the daemon pushes them, no agent.
    Push,
    /// A draft: take it out of draft first.
    MarkReady,
    /// Its checks still run: wait, or merge anyway from the dialog.
    Wait,
    /// A check failed: ask the agent to fix it.
    Fix,
    /// It conflicts with its base: resolve that first.
    Resolve,
    /// Ready to merge: the one blue (DL §2.3).
    Merge,
}

/// One row of the tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ChecksRow {
    /// The pull request's title, description, branches and merge summary.
    Pull,
    /// The title and description editor.
    Editor,
    /// A section's heading.
    Heading(Section),
    /// A check, by its index in the snapshot's checks.
    Check(usize),
    /// One of Ensemblr's comments, by its index in the review.
    Comment(usize),
    /// One of GitHub's threads, by its index in the review.
    Github(usize),
    /// A todo, by its index.
    Todo(usize),
    /// Where a new todo is written.
    NewTodo,
    /// The branch: uncommitted, unpushed, upstream, ahead and behind.
    Branch,
    /// A conflicted file, by its index in the in-progress list then the
    /// against-base list.
    Conflict(usize),
    /// The deployment preview's link.
    Preview,
    /// A section with nothing in it, with its one sentence.
    Empty(Section),
    /// A count that stands for rows folded under it: passed checks, or
    /// resolved threads.
    Fold(Fold),
    /// A GitLab stage's heading, over the checks of that stage.
    Stage(String),
    /// A check under a stage's heading, by its index in the snapshot's
    /// checks: it doesn't name its stage again.
    Staged(usize),
    /// The line under the Checks heading that says these checks are the
    /// previous run's, while the forge hasn't reported the pushed head.
    Previous,
}

/// What a fold holds, and how many.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fold {
    /// Passed and skipped checks.
    Passed(usize),
    /// Resolved threads.
    Resolved(usize),
}

/// Which folds the user opened: closed, the tab leads with what still
/// needs work.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Opened {
    /// The passed checks.
    pub(crate) passed: bool,
    /// The resolved threads.
    pub(crate) resolved: bool,
}

/// How a pull request's checks stand.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Tally {
    /// Failed or cancelled.
    pub(crate) failing: u32,
    /// Queued or running.
    pub(crate) running: u32,
    /// Passed.
    pub(crate) passed: u32,
    /// Skipped.
    pub(crate) skipped: u32,
    /// Failed but allowed to (GitLab's `allow_failure`).
    pub(crate) warning: u32,
    /// Waiting for someone to start them (GitLab's manual jobs).
    pub(crate) manual: u32,
}

/// `checks`, tallied.
pub(crate) fn tally(checks: &[Check]) -> Tally {
    checks.iter().fold(Tally::default(), |mut tally, check| {
        match check.state {
            CheckState::Fail | CheckState::Cancelled => tally.failing += 1,
            CheckState::Pending => tally.running += 1,
            CheckState::Pass => tally.passed += 1,
            CheckState::Skipped => tally.skipped += 1,
            CheckState::Warning => tally.warning += 1,
            CheckState::Manual => tally.manual += 1,
        }
        tally
    })
}

/// The order checks show in: failing first, then running, warnings,
/// manual, passed, skipped; by name within each.
pub(crate) fn ordered(checks: &[Check]) -> Vec<usize> {
    let rank = |state: CheckState| match state {
        CheckState::Fail | CheckState::Cancelled => 0,
        CheckState::Pending => 1,
        CheckState::Warning => 2,
        CheckState::Manual => 3,
        CheckState::Pass => 4,
        CheckState::Skipped => 5,
    };
    let mut order: Vec<(usize, &Check)> = checks.iter().enumerate().collect();
    order.sort_by(|(_, a), (_, b)| {
        rank(a.state)
            .cmp(&rank(b.state))
            .then_with(|| a.name.cmp(&b.name))
    });
    order.into_iter().map(|(index, _)| index).collect()
}

/// The forge `checks` are on: the Project's, or GitHub where only the older
/// flag says so; `None` when the Project has none.
pub(crate) fn forge_of(checks: Option<&ChecksView>) -> Option<Forge> {
    checks.and_then(|checks| checks.forge.or(checks.github.then_some(Forge::Github)))
}

/// Whether `checks` are on a forge at all.
pub(crate) fn on_forge(checks: &ChecksView) -> bool {
    forge_of(Some(checks)).is_some()
}

/// Whether the forge still shows the head from before a push: the checks
/// on show are the previous run's.
pub(crate) fn awaiting(checks: &ChecksView) -> bool {
    checks
        .pr
        .as_ref()
        .is_some_and(|pr| awaiting_push(pr, checks.pushed_head))
}

/// Where a merge request's approvals stand, in the three things a reader
/// needs told apart: done, a count still missing, and not known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ApprovalStanding {
    /// It has every approval it needs.
    Approved,
    /// Approvals are missing; zero means the forge says it isn't approved
    /// without counting.
    Missing(u32),
    /// The forge didn't say how many are missing: shown as unknown, never
    /// as zero.
    Unknown,
}

/// `approvals`' standing.
pub(crate) const fn approval_standing(approvals: Approvals) -> ApprovalStanding {
    match (approvals.approved, approvals.left) {
        (true, _) => ApprovalStanding::Approved,
        (false, Some(left)) => ApprovalStanding::Missing(left),
        (false, None) => ApprovalStanding::Unknown,
    }
}

/// What to do next with `checks`' pull request. Work it doesn't have yet
/// comes first, then conflicts, as [`band_tone`] colours them.
pub(crate) fn next(checks: &ChecksView) -> Next {
    if !on_forge(checks) {
        return Next::NotGithub;
    }
    match (&checks.pr, checks.pill) {
        (None, _) => Next::Create,
        (_, Some(PrPill::Merged)) => Next::Archive,
        (Some(pr), _) if matches!(pr.state, PrState::Merged { .. }) => Next::Archive,
        _ if closed(checks) => Next::Closed,
        _ if checks.git.uncommitted > 0 => Next::CommitPush,
        _ if checks.git.unpushed > 0 => Next::Push,
        (_, Some(PrPill::Draft)) => Next::MarkReady,
        _ if conflicting(checks) => Next::Resolve,
        (_, Some(PrPill::Failing)) => Next::Fix,
        (_, Some(PrPill::Checking)) => Next::Wait,
        _ => Next::Merge,
    }
}

/// Whether the worktree holds work its pull request can't have yet:
/// uncommitted files, or commits not pushed.
fn unshipped(checks: &ChecksView) -> bool {
    checks.git.uncommitted > 0 || checks.git.unpushed > 0
}

/// Whether the branch conflicts with its base: files left conflicted, the
/// merge with the base worked out here, or GitHub's own verdict.
fn conflicting(checks: &ChecksView) -> bool {
    !checks.conflicts.in_progress.is_empty()
        || !checks.conflicts.against_base.is_empty()
        || checks.pill == Some(PrPill::Conflicting)
}

/// What the band's words say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BandWords {
    /// Files aren't committed yet.
    Uncommitted,
    /// Commits aren't pushed yet.
    Unpushed,
    /// The branch conflicts with its base.
    Conflicts,
    /// The pull request's own state.
    Pill(PrPill),
}

/// The band's words for `checks`, in [`band_tone`]'s order: merged wins,
/// then work the pull request doesn't have yet, then conflicts, then the
/// pull request's pill; `None` with no pull request and nothing to say.
pub(crate) fn band_words(checks: &ChecksView) -> Option<BandWords> {
    let pill = checks.pr.as_ref().and(checks.pill);
    if pill == Some(PrPill::Merged) {
        Some(BandWords::Pill(PrPill::Merged))
    } else if checks.git.uncommitted > 0 {
        Some(BandWords::Uncommitted)
    } else if checks.git.unpushed > 0 {
        Some(BandWords::Unpushed)
    } else if conflicting(checks) {
        Some(BandWords::Conflicts)
    } else {
        pill.map(BandWords::Pill)
    }
}

/// Whether `checks`' pull request was closed without being merged.
fn closed(checks: &ChecksView) -> bool {
    checks.pill == Some(PrPill::Closed)
        || checks
            .pr
            .as_ref()
            .is_some_and(|pr| matches!(pr.state, PrState::Closed))
}

/// What the band's action slot shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Primary {
    /// The next action's buttons.
    Act(Next),
    /// A spinner: one of the Workspace's agents is inside a turn, and
    /// nothing merges under it (Ensemblr 0.2).
    AgentsWorking,
    /// A spinner: the Workspace itself is being continued, archived,
    /// restored or deleted, and its commands wait (`model::work_state`).
    Busy(Busy),
}

/// The band's action slot for `next`, while the Workspace's agents are
/// `working` or not and the Workspace is `busy` or not; nothing outside
/// GitHub. The Workspace's own work wins: it is what the user asked for.
pub(crate) const fn primary(next: Next, working: bool, busy: Option<Busy>) -> Option<Primary> {
    match (next, busy) {
        (Next::NotGithub, _) => None,
        (_, Some(busy)) => Some(Primary::Busy(busy)),
        _ if working => Some(Primary::AgentsWorking),
        (next, None) => Some(Primary::Act(next)),
    }
}

/// The PR band's colour, picked as Ensemblr 0.2 picks its header's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BandTone {
    /// Nothing to flag: an open, draft or closed PR, or none yet.
    Neutral,
    /// Amber: checks run, or work isn't committed or pushed yet.
    Pending,
    /// Red: checks fail, or the branch conflicts with its base.
    Blocked,
    /// Green: ready to merge.
    Ready,
    /// Purple: merged.
    Merged,
}

/// The band's colour for `checks`. Merged wins; then uncommitted or
/// unpushed work, which the PR doesn't have yet; then conflicts, found
/// here or by GitHub; then the PR's checks. With no PR, only conflicts
/// colour it.
pub(crate) fn band_tone(checks: &ChecksView) -> BandTone {
    let conflicting = conflicting(checks);
    let Some(pr) = &checks.pr else {
        return if conflicting {
            BandTone::Blocked
        } else {
            BandTone::Neutral
        };
    };
    if checks.pill == Some(PrPill::Merged) || matches!(pr.state, PrState::Merged { .. }) {
        return BandTone::Merged;
    }
    if unshipped(checks) {
        return BandTone::Pending;
    }
    if conflicting {
        return BandTone::Blocked;
    }
    match checks.pill {
        Some(PrPill::Ready) => BandTone::Ready,
        Some(PrPill::Checking) => BandTone::Pending,
        Some(PrPill::Failing | PrPill::Conflicting) => BandTone::Blocked,
        Some(PrPill::Draft | PrPill::Open | PrPill::Closed | PrPill::Merged) | None => {
            BandTone::Neutral
        }
    }
}

/// Whether the PR band shows for `checks`: on GitHub, with a pull request,
/// or with something to make one from (uncommitted files, or commits not
/// on the base or not pushed). A Workspace level with its base shows none.
pub(crate) fn band_shows(checks: &ChecksView) -> bool {
    let git = &checks.git;
    on_forge(checks)
        && (checks.pr.is_some() || git.uncommitted > 0 || git.ahead > 0 || git.unpushed > 0)
}

/// Whether the Workspace holds work its merged pull request doesn't:
/// uncommitted files, or a `HEAD` past the pull request's head. An unread
/// `HEAD` counts as new work, so a fresh pull request stays on offer.
pub(crate) fn new_work(checks: &ChecksView) -> bool {
    checks.git.uncommitted > 0
        || checks
            .pr
            .as_ref()
            .is_none_or(|pr| checks.git.head != Some(pr.head))
}

/// Whether `command` waits while the Workspace's agents work: merging and
/// changing the pull request.
pub(crate) const fn waits_for_agents(command: ReviewCommand) -> bool {
    matches!(
        command,
        ReviewCommand::MergePr
            | ReviewCommand::CreateOrUpdatePr
            | ReviewCommand::CreateDraftPr
            | ReviewCommand::CreatePrManually
            | ReviewCommand::MarkPrReady
    )
}

/// A row of the band's ⋮ menu: what its button doesn't show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Extra {
    /// Update the open pull request.
    Update,
    /// A fresh pull request, after the last was merged.
    Create,
    /// One of the review commands.
    Run(ReviewCommand),
}

impl Extra {
    /// The review command it runs.
    pub(crate) const fn command(self) -> ReviewCommand {
        match self {
            Self::Update | Self::Create => ReviewCommand::CreateOrUpdatePr,
            Self::Run(command) => command,
        }
    }

    /// Whether it waits while the Workspace's agents are `working`.
    pub(crate) fn waits(self, working: bool) -> bool {
        working && waits_for_agents(self.command())
    }
}

/// The band's ⋮ menu for `checks`: what its buttons don't show. The
/// pull request's number opens it on GitHub, so the menu doesn't. A merged
/// pull request offers a fresh one only while there is [`new_work`] to
/// make it from; with nothing in it, the band draws no ⋮.
pub(crate) fn extras(checks: &ChecksView) -> Vec<Extra> {
    let next = next(checks);
    let open = checks
        .pr
        .as_ref()
        .is_some_and(|pr| matches!(pr.state, PrState::Draft | PrState::Open));
    let mut rows = Vec::new();
    if open {
        rows.push(Extra::Update);
        rows.push(Extra::Run(ReviewCommand::ReviewChanges));
        if !matches!(next, Next::Merge | Next::Wait) {
            rows.push(Extra::Run(ReviewCommand::MergePr));
        }
    }
    match next {
        Next::Create => rows.extend([
            Extra::Run(ReviewCommand::CreateDraftPr),
            Extra::Run(ReviewCommand::CreatePrManually),
        ]),
        Next::Closed => rows.extend([
            Extra::Create,
            Extra::Run(ReviewCommand::CreateDraftPr),
            Extra::Run(ReviewCommand::CreatePrManually),
        ]),
        Next::Archive if new_work(checks) => rows.extend([
            Extra::Create,
            Extra::Run(ReviewCommand::CreateDraftPr),
            Extra::Run(ReviewCommand::CreatePrManually),
        ]),
        Next::Archive
        | Next::NotGithub
        | Next::CommitPush
        | Next::Push
        | Next::MarkReady
        | Next::Wait
        | Next::Fix
        | Next::Resolve
        | Next::Merge => {}
    }
    rows
}

/// The tab's rows, for `checks` and `review`, with the folds `open` opened.
pub(crate) fn rows(checks: &ChecksView, review: &ReviewView, open: Opened) -> Vec<ChecksRow> {
    let mut rows = vec![ChecksRow::Pull];
    if on_forge(checks) && editable(checks) {
        rows.push(ChecksRow::Editor);
    }
    rows.extend([ChecksRow::Heading(Section::Branch), ChecksRow::Branch]);
    if checks.deployment.is_some() {
        rows.push(ChecksRow::Preview);
    }
    let conflicts = checks.conflicts.in_progress.len() + checks.conflicts.against_base.len();
    if conflicts > 0 {
        rows.push(ChecksRow::Heading(Section::Conflicts));
        rows.extend((0..conflicts).map(ChecksRow::Conflict));
    }
    if let Some(pr) = &checks.pr {
        pr_checks(
            &pr.checks,
            open,
            forge_of(Some(checks)),
            awaiting(checks),
            &mut rows,
        );
    }
    comments(review, open, &mut rows);
    rows.push(ChecksRow::Heading(Section::Todos));
    rows.extend((0..review.todos.len()).map(ChecksRow::Todo));
    rows.push(ChecksRow::NewTodo);
    rows
}

/// The checks, failing and running first, the passed and skipped folded.
/// On GitLab the loud ones sit under their stage's heading; while the
/// forge shows the head from before a push, a line says they are the
/// previous run's.
fn pr_checks(
    listed: &[Check],
    open: Opened,
    forge: Option<Forge>,
    awaiting: bool,
    rows: &mut Vec<ChecksRow>,
) {
    rows.push(ChecksRow::Heading(Section::Checks));
    if listed.is_empty() {
        rows.push(ChecksRow::Empty(Section::Checks));
    }
    if awaiting && !listed.is_empty() {
        rows.push(ChecksRow::Previous);
    }
    let (quiet, loud): (Vec<usize>, Vec<usize>) = ordered(listed).into_iter().partition(|&index| {
        listed
            .get(index)
            .is_some_and(|check| matches!(check.state, CheckState::Pass | CheckState::Skipped))
    });
    if forge == Some(Forge::Gitlab) {
        staged(listed, &loud, rows);
    } else {
        rows.extend(loud.into_iter().map(ChecksRow::Check));
    }
    folded(
        rows,
        Fold::Passed(quiet.len()),
        open.passed,
        quiet,
        ChecksRow::Check,
    );
}

/// `loud` checks under a heading for each stage, in the order the stages
/// first appear in `listed` (the pipeline's); checks with no stage come
/// last, under no heading.
fn staged(listed: &[Check], loud: &[usize], rows: &mut Vec<ChecksRow>) {
    let stage_of = |index: usize| {
        listed
            .get(index)
            .and_then(|check| check.workflow.as_deref())
    };
    let mut stages: Vec<&str> = Vec::new();
    for stage in listed.iter().filter_map(|check| check.workflow.as_deref()) {
        if !stages.contains(&stage) {
            stages.push(stage);
        }
    }
    for stage in stages {
        let mut members = loud
            .iter()
            .copied()
            .filter(|&index| stage_of(index) == Some(stage));
        if let Some(first) = members.next() {
            rows.push(ChecksRow::Stage(stage.to_owned()));
            rows.push(ChecksRow::Staged(first));
            rows.extend(members.map(ChecksRow::Staged));
        }
    }
    rows.extend(
        loud.iter()
            .copied()
            .filter(|&index| stage_of(index).is_none())
            .map(ChecksRow::Check),
    );
}

/// The one thread opened to its whole body and its actions; every other
/// shows as a compact row. Opening one closes the last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Expanded<T>(Option<T>);

impl<T> Default for Expanded<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T: PartialEq> Expanded<T> {
    /// Opens `thread`, or closes it when it is the open one.
    pub(crate) fn toggle(&mut self, thread: T) {
        self.0 = if self.0.as_ref() == Some(&thread) {
            None
        } else {
            Some(thread)
        };
    }

    /// Whether `thread` is the open one.
    pub(crate) fn is(&self, thread: &T) -> bool {
        self.0.as_ref() == Some(thread)
    }
}

/// A compact thread row's excerpt: the comment's words run together on
/// one line, its line breaks and runs of spaces closed up; the row wraps
/// it to three lines and cuts the rest with an ellipsis.
pub(crate) fn excerpt(body: &str) -> String {
    body.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether the title and description can be written: no pull request
/// yet, or an open one to update.
fn editable(checks: &ChecksView) -> bool {
    checks
        .pr
        .as_ref()
        .is_none_or(|pr| matches!(pr.state, PrState::Draft | PrState::Open))
}

/// The comments: unresolved Ensemblr's, unresolved GitHub's, then the
/// resolved of each, struck through.
fn comments(review: &ReviewView, open: Opened, rows: &mut Vec<ChecksRow>) {
    rows.push(ChecksRow::Heading(Section::Comments));
    let local = |resolved: bool| {
        review
            .comments
            .iter()
            .enumerate()
            .filter(move |(_, view)| view.comment.resolved.is_some() == resolved)
            .map(|(index, _)| ChecksRow::Comment(index))
    };
    let github = |resolved: bool| {
        review
            .github
            .threads
            .iter()
            .enumerate()
            .filter(move |(_, thread)| thread.resolved == resolved)
            .map(|(index, _)| ChecksRow::Github(index))
    };
    let before = rows.len();
    rows.extend(local(false));
    rows.extend(github(false));
    let resolved: Vec<ChecksRow> = local(true).chain(github(true)).collect();
    let count = resolved.len();
    folded(
        rows,
        Fold::Resolved(count),
        open.resolved,
        resolved,
        |row| row,
    );
    if rows.len() == before {
        rows.push(ChecksRow::Empty(Section::Comments));
    }
}

/// `items` under a count row for `fold`, shown only while `open`; nothing
/// when there are none.
fn folded<T>(
    rows: &mut Vec<ChecksRow>,
    fold: Fold,
    open: bool,
    items: Vec<T>,
    row: impl Fn(T) -> ChecksRow,
) {
    if items.is_empty() {
        return;
    }
    rows.push(ChecksRow::Fold(fold));
    if open {
        rows.extend(items.into_iter().map(row));
    }
}

/// How many threads are unresolved: Add all to chat takes ten of them.
pub(crate) fn unresolved(review: &ReviewView) -> usize {
    review
        .comments
        .iter()
        .filter(|view| view.comment.resolved.is_none())
        .count()
        + review
            .github
            .threads
            .iter()
            .filter(|thread| !thread.resolved)
            .count()
}

#[cfg(any(test, feature = "ui-snapshots"))]
#[cfg_attr(
    any(test, feature = "ui-snapshots"),
    expect(clippy::unwrap_used, reason = "literal snapshot fixtures are valid")
)]
pub(crate) mod testing {
    use ensemblr_client::ChecksView;
    use ensemblr_core::BranchName;
    use ensemblr_core::review::CommitId;
    use ensemblr_core::review::pr::{
        Check, CheckState, MergeStateStatus, Mergeable, PrPill, PrRef, PrSnapshot, PrState,
    };

    /// A check called `name` in `state`.
    pub(crate) fn check(name: &str, state: CheckState) -> Check {
        Check {
            name: name.to_owned(),
            state,
            required: None,
            link: Some(format!(
                "https://github.com/ensemblr-hq/ensemblr/actions/runs/1849{}",
                name.len()
            )),
            workflow: Some("CI".to_owned()),
        }
    }

    /// A GitLab job called `name` in `state`, in the pipeline stage `label`.
    pub(crate) fn job(name: &str, state: CheckState, label: &str) -> Check {
        Check {
            name: name.to_owned(),
            state,
            required: None,
            link: Some(format!(
                "https://gitlab.com/ensemblr-hq/ensemblr/-/jobs/{}",
                name.len()
            )),
            workflow: Some(label.to_owned()),
        }
    }

    /// A merge request in `state` with `checks`, its pill `pill`, on GitLab.
    pub(crate) fn gitlab_view(state: PrState, pill: PrPill, checks: Vec<Check>) -> ChecksView {
        let mut shown = view(state, pill, checks);
        shown.github = false;
        shown.forge = Some(ensemblr_core::forge::Forge::Gitlab);
        if let Some(pr) = shown.pr.as_mut() {
            "https://gitlab.com/ensemblr-hq/ensemblr/-/merge_requests/482"
                .clone_into(&mut pr.pr.url);
        }
        shown
    }

    /// A pull request in `state` with `checks`, its pill `pill`.
    pub(crate) fn view(state: PrState, pill: PrPill, checks: Vec<Check>) -> ChecksView {
        ChecksView {
            github: true,
            pr: Some(PrSnapshot {
                pr: PrRef {
                    number: 482,
                    url: "https://github.com/ensemblr-hq/ensemblr/pull/482".to_owned(),
                    head: BranchName::new("phil/review-diff").unwrap(),
                    base: BranchName::new("main").unwrap(),
                },
                state,
                title: "Diff view: split, wrap and inline comments".to_owned(),
                body: "Adds the code surface.".to_owned(),
                head: CommitId::from_bytes([7; 20]),
                mergeable: Mergeable::Mergeable,
                merge_state: MergeStateStatus::Clean,
                review_decision: None,
                checks,
                comments: 3,
                updated_at: 1_792_000_000_000,
                merge_detail: None,
                approvals: None,
            }),
            pill: Some(pill),
            checking: pill == PrPill::Checking,
            ..ChecksView::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{ChecksView, ReviewView};
    use ensemblr_core::RepoPath;
    use ensemblr_core::review::CommitId;
    use ensemblr_core::review::pr::{CheckState, PrPill, PrState};

    use ensemblr_core::forge::Forge;

    use super::testing::{check, gitlab_view, job, view};
    use super::{
        ApprovalStanding, BandTone, BandWords, ChecksRow, Expanded, Extra, Fold, Next, Opened,
        Primary, Section, approval_standing, awaiting, band_shows, band_tone, band_words, excerpt,
        extras, forge_of, new_work, next, on_forge, ordered, primary, rows, tally,
    };
    use crate::command::review::ReviewCommand;
    use crate::model::work_state::Busy;

    #[test]
    fn failing_checks_lead_and_are_tallied() {
        let checks = vec![
            check("lint", CheckState::Pass),
            check("test (linux)", CheckState::Fail),
            check("build", CheckState::Pending),
            check("docs", CheckState::Skipped),
            check("bench", CheckState::Cancelled),
        ];
        assert_eq!(ordered(&checks), [4, 1, 2, 0, 3]);
        let tally = tally(&checks);
        assert_eq!(
            (tally.failing, tally.running, tally.passed, tally.skipped),
            (2, 1, 1, 1)
        );
    }

    #[test]
    fn the_next_action_follows_the_pill() {
        let at = |state, pill| next(&view(state, pill, Vec::new()));
        assert_eq!(at(PrState::Open, PrPill::Ready), Next::Merge);
        assert_eq!(at(PrState::Draft, PrPill::Draft), Next::MarkReady);
        assert_eq!(at(PrState::Open, PrPill::Failing), Next::Fix);
        assert_eq!(at(PrState::Open, PrPill::Checking), Next::Wait);
        assert_eq!(at(PrState::Merged { at: 1 }, PrPill::Merged), Next::Archive);
        assert_eq!(at(PrState::Closed, PrPill::Closed), Next::Closed);
        assert_eq!(next(&ChecksView::default()), Next::NotGithub);
        let none = ChecksView {
            github: true,
            ..ChecksView::default()
        };
        assert_eq!(next(&none), Next::Create);
        let mut conflicting = view(PrState::Open, PrPill::Ready, Vec::new());
        conflicting.conflicts.against_base = vec![RepoPath::parse("a.rs").unwrap()];
        assert_eq!(next(&conflicting), Next::Resolve);
        assert_eq!(at(PrState::Open, PrPill::Conflicting), Next::Resolve);
    }

    #[test]
    fn work_the_pull_request_lacks_comes_first_and_asks_to_commit_or_push_it() {
        let mut uncommitted = view(PrState::Open, PrPill::Ready, Vec::new());
        uncommitted.git.uncommitted = 2;
        let mut unpushed = view(PrState::Open, PrPill::Conflicting, Vec::new());
        unpushed.git.unpushed = 1;
        let mut draft = view(PrState::Draft, PrPill::Draft, Vec::new());
        draft.git.unpushed = 1;
        let mut both = view(PrState::Open, PrPill::Ready, Vec::new());
        both.git.uncommitted = 1;
        both.git.unpushed = 3;
        let expected = [
            (&uncommitted, Next::CommitPush),
            (&unpushed, Next::Push),
            (&draft, Next::Push),
            (&both, Next::CommitPush),
        ];
        for (checks, action) in expected {
            assert_eq!(next(checks), action, "{:?}", checks.git);
            assert_eq!(band_tone(checks), BandTone::Pending, "{:?}", checks.git);
            // Update PR, which also commits and pushes, moves to the menu.
            assert!(extras(checks).contains(&Extra::Update), "{:?}", checks.git);
        }
        assert!(extras(&uncommitted).contains(&Extra::Run(ReviewCommand::MergePr)));
        // Without a pull request, Create PR stays the action.
        uncommitted.pr = None;
        assert_eq!(next(&uncommitted), Next::Create);
    }

    #[test]
    fn the_bands_words_say_what_its_tone_shows() {
        let mut checks = view(PrState::Open, PrPill::Ready, Vec::new());
        assert_eq!(band_words(&checks), Some(BandWords::Pill(PrPill::Ready)));
        checks.conflicts.in_progress = vec![RepoPath::parse("a.rs").unwrap()];
        assert_eq!(band_words(&checks), Some(BandWords::Conflicts));
        checks.git.unpushed = 1;
        assert_eq!(band_words(&checks), Some(BandWords::Unpushed));
        checks.git.uncommitted = 1;
        assert_eq!(band_words(&checks), Some(BandWords::Uncommitted));
        checks.pr = None;
        assert_eq!(band_words(&checks), Some(BandWords::Uncommitted));
        let mut merged = view(PrState::Merged { at: 1 }, PrPill::Merged, Vec::new());
        merged.git.uncommitted = 1;
        assert_eq!(band_words(&merged), Some(BandWords::Pill(PrPill::Merged)));
        let github = view(PrState::Open, PrPill::Conflicting, Vec::new());
        assert_eq!(band_words(&github), Some(BandWords::Conflicts));
        let level = ChecksView {
            github: true,
            ..ChecksView::default()
        };
        assert_eq!(band_words(&level), None);
    }

    #[test]
    fn the_band_is_amber_while_checks_run_or_work_waits_and_red_when_blocked() {
        let at = |state, pill| band_tone(&view(state, pill, Vec::new()));
        assert_eq!(at(PrState::Open, PrPill::Checking), BandTone::Pending);
        assert_eq!(at(PrState::Open, PrPill::Failing), BandTone::Blocked);
        assert_eq!(at(PrState::Open, PrPill::Ready), BandTone::Ready);
        assert_eq!(at(PrState::Open, PrPill::Open), BandTone::Neutral);
        assert_eq!(at(PrState::Draft, PrPill::Draft), BandTone::Neutral);
        assert_eq!(
            at(PrState::Merged { at: 1 }, PrPill::Merged),
            BandTone::Merged
        );
        let mut unpushed = view(PrState::Open, PrPill::Ready, Vec::new());
        unpushed.git.unpushed = 1;
        assert_eq!(band_tone(&unpushed), BandTone::Pending);
        let mut conflicting = view(PrState::Open, PrPill::Ready, Vec::new());
        conflicting.conflicts.against_base = vec![RepoPath::parse("a.rs").unwrap()];
        assert_eq!(band_tone(&conflicting), BandTone::Blocked);
        conflicting.pr = None;
        assert_eq!(band_tone(&conflicting), BandTone::Blocked);
        assert_eq!(
            at(PrState::Open, PrPill::Conflicting),
            BandTone::Blocked,
            "GitHub's own verdict"
        );
    }

    #[test]
    fn the_band_hides_without_a_pr_or_work_to_make_one_from() {
        let level = ChecksView {
            github: true,
            ..ChecksView::default()
        };
        assert!(!band_shows(&level));
        let mut dirty = level.clone();
        dirty.git.uncommitted = 1;
        assert!(band_shows(&dirty));
        let mut ahead = level.clone();
        ahead.git.ahead = 2;
        assert!(band_shows(&ahead));
        let merged = view(PrState::Merged { at: 1 }, PrPill::Merged, Vec::new());
        assert!(band_shows(&merged));
        assert!(!band_shows(&ChecksView::default()));
    }

    #[test]
    fn the_menu_holds_what_the_bands_button_does_not() {
        let ready = view(PrState::Open, PrPill::Ready, Vec::new());
        assert_eq!(
            extras(&ready),
            [Extra::Update, Extra::Run(ReviewCommand::ReviewChanges)]
        );
        let draft = view(PrState::Draft, PrPill::Draft, Vec::new());
        assert!(extras(&draft).contains(&Extra::Run(ReviewCommand::MergePr)));
        let none = ChecksView {
            github: true,
            ..ChecksView::default()
        };
        assert_eq!(
            extras(&none),
            [
                Extra::Run(ReviewCommand::CreateDraftPr),
                Extra::Run(ReviewCommand::CreatePrManually),
            ]
        );
        assert_eq!(extras(&ChecksView::default()), Vec::<Extra>::new());
    }

    /// A merged pull request whose head the worktree still sits on, with
    /// nothing uncommitted: nothing a fresh pull request could hold.
    fn merged_and_clean() -> ChecksView {
        let mut merged = view(PrState::Merged { at: 1 }, PrPill::Merged, Vec::new());
        merged.git.head = merged.pr.as_ref().map(|pr| pr.head);
        merged
    }

    #[test]
    fn a_merged_pr_with_nothing_new_offers_no_fresh_pr() {
        let merged = merged_and_clean();
        assert_eq!(next(&merged), Next::Archive);
        assert!(!new_work(&merged));
        assert_eq!(extras(&merged), Vec::<Extra>::new());
    }

    #[test]
    fn a_closed_pr_archives_and_keeps_a_fresh_pr_in_the_menu() {
        let closed = view(PrState::Closed, PrPill::Closed, Vec::new());
        assert_eq!(next(&closed), Next::Closed);
        assert_eq!(
            extras(&closed),
            [
                Extra::Create,
                Extra::Run(ReviewCommand::CreateDraftPr),
                Extra::Run(ReviewCommand::CreatePrManually),
            ]
        );
        // Not Continue: the daemon refuses it unless merged (ADR 0156).
        assert_eq!(
            primary(Next::Closed, false, None),
            Some(Primary::Act(Next::Closed))
        );
    }

    #[test]
    fn a_merged_pr_offers_a_fresh_pr_for_new_work() {
        let fresh = [
            Extra::Create,
            Extra::Run(ReviewCommand::CreateDraftPr),
            Extra::Run(ReviewCommand::CreatePrManually),
        ];
        let mut uncommitted = merged_and_clean();
        uncommitted.git.uncommitted = 2;
        let mut committed = merged_and_clean();
        committed.git.head = Some(CommitId::from_bytes([9; 20]));
        // A HEAD that couldn't be read may hold work: the rows stay.
        let mut unread = merged_and_clean();
        unread.git.head = None;
        for merged in [uncommitted, committed, unread] {
            assert!(new_work(&merged), "{:?}", merged.git);
            assert_eq!(extras(&merged), fresh, "{:?}", merged.git);
        }
    }

    #[test]
    fn while_agents_work_a_spinner_holds_the_action_and_pr_changes_wait() {
        assert_eq!(
            primary(Next::Merge, false, None),
            Some(Primary::Act(Next::Merge))
        );
        assert_eq!(
            primary(Next::Merge, true, None),
            Some(Primary::AgentsWorking)
        );
        assert_eq!(
            primary(Next::Archive, true, None),
            Some(Primary::AgentsWorking)
        );
        assert_eq!(primary(Next::NotGithub, true, None), None);
        for extra in [
            Extra::Update,
            Extra::Create,
            Extra::Run(ReviewCommand::MergePr),
            Extra::Run(ReviewCommand::CreateDraftPr),
        ] {
            assert!(extra.waits(true), "{extra:?}");
            assert!(!extra.waits(false), "{extra:?}");
        }
        assert!(!Extra::Run(ReviewCommand::ReviewChanges).waits(true));
    }

    #[test]
    fn while_the_workspace_itself_is_busy_its_spinner_holds_the_action() {
        assert_eq!(
            primary(Next::Archive, false, Some(Busy::Continuing)),
            Some(Primary::Busy(Busy::Continuing))
        );
        // What the user asked for wins over the agents' turn.
        assert_eq!(
            primary(Next::Merge, true, Some(Busy::Archiving)),
            Some(Primary::Busy(Busy::Archiving))
        );
        assert_eq!(primary(Next::NotGithub, false, Some(Busy::Deleting)), None);
    }

    #[test]
    fn sections_show_in_order_and_an_empty_one_says_so() {
        let mut checks = view(PrState::Open, PrPill::Ready, Vec::new());
        checks.deployment = Some("https://preview.example".to_owned());
        checks.conflicts.against_base = vec![RepoPath::parse("a.rs").unwrap()];
        let rows = rows(&checks, &ReviewView::default(), Opened::default());
        assert_eq!(
            rows,
            [
                ChecksRow::Pull,
                ChecksRow::Editor,
                ChecksRow::Heading(Section::Branch),
                ChecksRow::Branch,
                ChecksRow::Preview,
                ChecksRow::Heading(Section::Conflicts),
                ChecksRow::Conflict(0),
                ChecksRow::Heading(Section::Checks),
                ChecksRow::Empty(Section::Checks),
                ChecksRow::Heading(Section::Comments),
                ChecksRow::Empty(Section::Comments),
                ChecksRow::Heading(Section::Todos),
                ChecksRow::NewTodo,
            ]
        );
    }

    #[test]
    fn without_a_pull_request_git_status_shows_and_no_checks() {
        let checks = ChecksView {
            github: true,
            ..ChecksView::default()
        };
        let rows = rows(&checks, &ReviewView::default(), Opened::default());
        assert_eq!(
            rows[..4],
            [
                ChecksRow::Pull,
                ChecksRow::Editor,
                ChecksRow::Heading(Section::Branch),
                ChecksRow::Branch,
            ]
        );
        assert!(!rows.contains(&ChecksRow::Heading(Section::Checks)));
    }

    #[test]
    fn a_merged_pull_request_has_no_editor() {
        let checks = view(PrState::Merged { at: 1 }, PrPill::Merged, Vec::new());
        assert!(
            !rows(&checks, &ReviewView::default(), Opened::default()).contains(&ChecksRow::Editor)
        );
    }

    #[test]
    fn passed_checks_and_resolved_threads_fold_under_their_counts() {
        let checks = view(
            PrState::Open,
            PrPill::Open,
            vec![
                check("lint", CheckState::Pass),
                check("test", CheckState::Fail),
                check("docs", CheckState::Skipped),
            ],
        );
        let closed = rows(&checks, &ReviewView::default(), Opened::default());
        assert!(closed.contains(&ChecksRow::Check(1)));
        assert!(closed.contains(&ChecksRow::Fold(Fold::Passed(2))));
        assert!(!closed.contains(&ChecksRow::Check(0)));
        let open = Opened {
            passed: true,
            ..Opened::default()
        };
        let opened = rows(&checks, &ReviewView::default(), open);
        assert!(opened.contains(&ChecksRow::Check(0)) && opened.contains(&ChecksRow::Check(2)));
    }

    #[test]
    fn threads_show_compact_and_open_one_at_a_time() {
        let mut expanded = Expanded::default();
        assert!(!expanded.is(&1) && !expanded.is(&2));
        expanded.toggle(1);
        assert!(expanded.is(&1));
        expanded.toggle(2);
        assert!(expanded.is(&2) && !expanded.is(&1));
        expanded.toggle(2);
        assert_eq!(expanded, Expanded::default());
    }

    #[test]
    fn a_compact_thread_runs_its_lines_together() {
        assert_eq!(
            excerpt("\n  Use the shared Lru here.\n\nAnd   more."),
            "Use the shared Lru here. And more."
        );
        assert_eq!(excerpt(""), "");
    }

    #[test]
    fn warning_and_manual_checks_are_tallied_apart_from_skipped() {
        let checks = vec![
            check("lint", CheckState::Skipped),
            check("flaky", CheckState::Warning),
            check("deploy", CheckState::Manual),
            check("test", CheckState::Fail),
        ];
        let tally = tally(&checks);
        assert_eq!((tally.skipped, tally.warning, tally.manual), (1, 1, 1));
        assert_eq!(ordered(&checks), [3, 1, 2, 0]);
    }

    #[test]
    fn a_gitlab_pipeline_lists_its_loud_checks_under_their_stages() {
        let mut review = gitlab_view(
            PrState::Open,
            PrPill::Failing,
            vec![
                job("compile", CheckState::Pass, "build"),
                job("unit", CheckState::Fail, "test"),
                job("lint", CheckState::Warning, "build"),
                job("e2e", CheckState::Pending, "test"),
            ],
        );
        review.pill = Some(PrPill::Failing);
        let listed = rows(&review, &ReviewView::default(), Opened::default());
        let stages: Vec<&ChecksRow> = listed
            .iter()
            .filter(|row| matches!(row, ChecksRow::Stage(_) | ChecksRow::Staged(_)))
            .collect();
        assert_eq!(
            stages,
            [
                &ChecksRow::Stage("build".to_owned()),
                &ChecksRow::Staged(2),
                &ChecksRow::Stage("test".to_owned()),
                &ChecksRow::Staged(1),
                &ChecksRow::Staged(3),
            ]
        );
        assert!(listed.contains(&ChecksRow::Fold(Fold::Passed(1))));
    }

    #[test]
    fn github_checks_stay_one_flat_list() {
        let review = view(
            PrState::Open,
            PrPill::Failing,
            vec![
                check("a", CheckState::Fail),
                check("b", CheckState::Pending),
            ],
        );
        let listed = rows(&review, &ReviewView::default(), Opened::default());
        assert!(
            listed
                .iter()
                .all(|row| !matches!(row, ChecksRow::Stage(_) | ChecksRow::Staged(_)))
        );
    }

    #[test]
    fn a_gitlab_project_is_on_a_forge_even_without_the_github_flag() {
        let review = gitlab_view(PrState::Open, PrPill::Ready, Vec::new());
        assert!(!review.github);
        assert!(on_forge(&review));
        assert_eq!(forge_of(Some(&review)), Some(Forge::Gitlab));
        assert!(band_shows(&review));
        assert_ne!(next(&review), Next::NotGithub);
        assert_eq!(forge_of(None), None);
    }

    #[test]
    fn unknown_approvals_are_unknown_not_zero() {
        use ensemblr_core::review::pr::Approvals;
        let standing = |approved, left| approval_standing(Approvals { approved, left });
        assert_eq!(standing(true, Some(0)), ApprovalStanding::Approved);
        assert_eq!(standing(false, Some(2)), ApprovalStanding::Missing(2));
        assert_eq!(standing(false, None), ApprovalStanding::Unknown);
    }

    #[test]
    fn checks_wait_on_a_push_the_forge_hasnt_reported_yet() {
        let mut review = view(
            PrState::Open,
            PrPill::Checking,
            vec![check("a", CheckState::Pass)],
        );
        assert!(!awaiting(&review));
        review.pushed_head = Some(CommitId::from_bytes([9; 20]));
        assert!(awaiting(&review));
        let listed = rows(&review, &ReviewView::default(), Opened::default());
        assert!(listed.contains(&ChecksRow::Previous));
        review.pushed_head = review.pr.as_ref().map(|pr| pr.head);
        assert!(!awaiting(&review));
        let settled = rows(&review, &ReviewView::default(), Opened::default());
        assert!(!settled.contains(&ChecksRow::Previous));
    }
}
