//! Bundle parts in git (plan §2.5.1, §2.5.3, §2.5.4).
//!
//! The writer commits the worktree's files, uncommitted and untracked ones
//! included, `.context/` and ignored files not, through a temporary index
//! (`git::cli::snapshot`, so the user's index is never touched), points
//! `refs/ensemblr/wip/<ws>` at it, and bundles the Owned branch, that WIP
//! commit and the Workspace's checkpoint, Orphaned and archive refs, with
//! what origin has (the Base branch's and the branch's remote tips) and,
//! for a part after part 0, what the part before held left out.
//!
//! The reader fetches what a part needs from origin, by branch and then
//! by commit, checks the bundle, takes its objects in and creates its
//! refs, never moving one that exists, and puts the newest part's branch
//! and files into the worktree: the WIP comes back as unstaged changes,
//! new files untracked again.

use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, BufRead as _, BufReader, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{DateTime, Utc};
use ensemblr_core::sync::{BundleBase, BundleRecord, BundledRef, GitOid, REF_ROOT};
use ensemblr_core::{BranchName, MachineId, WorkspaceId};
use ensemblr_sync::files::disk;
use ensemblr_sync::files::parts::Staged;
use sha2::{Digest as _, Sha256};

use super::git::Git;
use super::{HandoverError, PREFIX, blocking, disk_failed};
use crate::git::{WorkspaceGit, cli};

/// After how many parts since the last part 0 the next is a part 0 again,
/// so a claimer never applies a long chain.
pub(super) const REWRITE_AFTER: usize = 16;

/// How much of a bundle's start its header may take.
const HEADER_MOST: u64 = 16 * 1024 * 1024;

/// How long a fetch from origin may take before a part is applied.
const FETCH_PATIENCE: Duration = Duration::from_secs(30);

/// How many Orphaned refs one second may make before the next is refused.
const ORPHANS_A_SECOND: u32 = 100;

/// The ref of `workspace`'s WIP commit.
pub(super) fn wip_ref(workspace: WorkspaceId) -> String {
    format!("{REF_ROOT}wip/{workspace}")
}

/// The refs a part of `workspace` carries besides its branch and WIP:
/// its checkpoints and Orphaned refs, and its archive ref when it is being
/// archived.
fn prefixes(workspace: WorkspaceId, archived: bool) -> Vec<String> {
    let mut prefixes = vec![
        format!("{REF_ROOT}checkpoints/{workspace}/"),
        format!("{REF_ROOT}orphaned/{workspace}/"),
    ];
    if archived {
        prefixes.push(format!("{REF_ROOT}archived/{workspace}"));
    }
    prefixes
}

/// Whether `name` is a ref a part of `workspace` may create: under its
/// checkpoints or Orphaned refs, or its archive ref, made of plain names.
pub(super) fn allowed(workspace: WorkspaceId, name: &str) -> bool {
    let Some(rest) = name.strip_prefix(REF_ROOT) else {
        return false;
    };
    if rest == format!("archived/{workspace}") {
        return true;
    }
    let plain = |part: &str| {
        !part.is_empty()
            && !part.starts_with('.')
            && !part
                .rsplit_once('.')
                .is_some_and(|(_, suffix)| suffix.eq_ignore_ascii_case("lock"))
            && !part.contains("..")
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    };
    ["checkpoints", "orphaned"].iter().any(|kind| {
        rest.strip_prefix(&format!("{kind}/{workspace}/"))
            .is_some_and(|tail| tail.split('/').all(plain))
    })
}

/// What a worktree holds now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Now {
    /// `HEAD`.
    pub(super) head: GitOid,
    /// A WIP commit of its files, on `head`.
    pub(super) wip: GitOid,
    /// The WIP's tree.
    pub(super) tree: GitOid,
    /// The Workspace's refs a part carries.
    pub(super) refs: Vec<BundledRef>,
    /// What tells this state from another: `head`, the WIP's tree, the
    /// branch and the refs.
    pub(super) digest: Vec<u8>,
}

/// What `workspace`'s worktree at `place` holds now, on `branch`, with its
/// archive ref when `archived`.
pub(super) async fn now(
    git: Git<'_>,
    place: &WorkspaceGit,
    workspace: WorkspaceId,
    branch: &BranchName,
    (archived, staging): (bool, &Path),
) -> Result<Now, HandoverError> {
    let head = git
        .resolve("HEAD")
        .await
        .ok_or_else(|| HandoverError::Failed("the worktree has no HEAD".to_owned()))?;
    let mut staged = Staged::default();
    let index = staged.add(disk::temporary_in(staging, PREFIX));
    let mut lock = index.clone().into_os_string();
    lock.push(".lock");
    staged.add(lock.into());
    let message = format!("ensemblr: uncommitted work in {workspace}");
    let wip = cli::snapshot(
        git.config,
        &place.worktree,
        &place.git_dir,
        &index,
        &message,
    )
    .await
    .map_err(|failure| HandoverError::Failed(failure.to_string()))?;
    let wip = GitOid::parse(&wip)
        .map_err(|_| HandoverError::Failed("git printed no commit".to_owned()))?;
    let tree = git.tree(&wip).await?;
    let refs = git.refs(&prefixes(workspace, archived)).await?;
    let digest = digest(&head, &tree, branch, &refs);
    Ok(Now {
        head,
        wip,
        tree,
        refs,
        digest,
    })
}

/// `now` with `workspace`'s refs read again, after one was made.
pub(super) async fn refreshed(
    git: Git<'_>,
    (workspace, branch): (WorkspaceId, &BranchName),
    now: Now,
) -> Result<Now, HandoverError> {
    let refs = git.refs(&prefixes(workspace, false)).await?;
    Ok(Now {
        digest: digest(&now.head, &now.tree, branch, &refs),
        refs,
        ..now
    })
}

/// The digest of a state.
fn digest(head: &GitOid, tree: &GitOid, branch: &BranchName, refs: &[BundledRef]) -> Vec<u8> {
    let mut hasher = Sha256::new();
    for field in [head.as_str(), tree.as_str(), branch.as_str()] {
        hasher.update(field);
        hasher.update([0]);
    }
    for bundled in refs {
        hasher.update(&bundled.name);
        hasher.update(" ");
        hasher.update(bundled.tip.as_str());
        hasher.update([0]);
    }
    hasher.finalize().to_vec()
}

/// A bundle written into the staging directory, and its record without
/// its chunks.
#[derive(Debug)]
pub(super) struct Written {
    /// The part.
    pub(super) record: BundleRecord,
    /// The bundle.
    pub(super) file: PathBuf,
}

/// Every commit `record` points at.
fn tips(record: &BundleRecord) -> impl Iterator<Item = &GitOid> {
    [&record.head, &record.wip]
        .into_iter()
        .chain(record.refs.iter().map(|bundled| &bundled.tip))
}

/// Whether the clone holds everything `record` brings, so applying it adds
/// nothing.
pub(super) async fn holds(git: Git<'_>, record: &BundleRecord) -> bool {
    for tip in tips(record) {
        if !git.has(tip).await {
            return false;
        }
    }
    true
}

/// What origin has of `place`'s Base branch and of `branch`: the Base
/// branch with its tip, and the branch's remote tip.
async fn origin(
    git: Git<'_>,
    place: &WorkspaceGit,
    branch: &BranchName,
) -> (Option<BundleBase>, Option<GitOid>) {
    let remote = &place.remote;
    let mut base = None;
    if let Some(branch) = &place.base {
        let tracking = format!("refs/remotes/{remote}/{}", branch.bare(remote));
        base = git.resolve(&tracking).await.map(|tip| BundleBase {
            branch: branch.clone(),
            tip,
        });
    }
    let upstream = git
        .resolve(&format!("refs/remotes/{remote}/{branch}"))
        .await;
    (base, upstream)
}

/// Writes the next part of `workspace` as `now` holds it, after `chain`,
/// the parts since the last part 0: part 0 when there is none, when there
/// are [`REWRITE_AFTER`], or when this clone lacks what the last brought.
pub(super) async fn write(
    git: Git<'_>,
    (place, workspace, branch): (&WorkspaceGit, WorkspaceId, &BranchName),
    now: &Now,
    chain: &[BundleRecord],
    (staging, staged): (&Path, &mut Staged),
) -> Result<Written, HandoverError> {
    git.set_ref(&wip_ref(workspace), &now.wip).await?;
    let (base, upstream) = origin(git, place, branch).await;
    let previous = match chain.last() {
        Some(last) if chain.len() < REWRITE_AFTER && holds(git, last).await => Some(last),
        _ => None,
    };
    let mut exclude: Vec<GitOid> = base.iter().map(|base| base.tip.clone()).collect();
    exclude.extend(upstream);
    exclude.extend(previous.into_iter().flat_map(tips).cloned());
    let mut include = vec![wip_ref(workspace)];
    let local = format!("refs/heads/{branch}");
    if git.resolve(&local).await.is_some() {
        include.push(local);
    }
    include.extend(now.refs.iter().map(|bundled| bundled.name.clone()));
    let made = create(git, &include, &exclude, (staging, staged)).await?;
    Ok(Written {
        record: BundleRecord {
            part: previous.map_or(0, |last| last.part.saturating_add(1)),
            head: now.head.clone(),
            branch: branch.clone(),
            base,
            wip: now.wip.clone(),
            prerequisites: made.prerequisites,
            refs: now.refs.clone(),
            chunks: Vec::new(),
            size: made.size,
        },
        file: made.file,
    })
}

/// Writes a part that carries only the Orphaned ref `name` at `commit`,
/// leaving out what origin has and what `latest`, the newest part, held,
/// where this clone has it.
pub(super) async fn write_orphan(
    git: Git<'_>,
    (place, branch): (&WorkspaceGit, &BranchName),
    (name, commit, head): (&str, &GitOid, &GitOid),
    latest: Option<&BundleRecord>,
    (staging, staged): (&Path, &mut Staged),
) -> Result<Written, HandoverError> {
    let (base, upstream) = origin(git, place, branch).await;
    let mut exclude: Vec<GitOid> = base.iter().map(|base| base.tip.clone()).collect();
    exclude.extend(upstream);
    if let Some(latest) = latest
        && holds(git, latest).await
    {
        exclude.extend(tips(latest).cloned());
    }
    let made = create(git, &[name.to_owned()], &exclude, (staging, staged)).await?;
    Ok(Written {
        record: BundleRecord {
            part: 0,
            head: head.clone(),
            branch: branch.clone(),
            base,
            wip: commit.clone(),
            prerequisites: made.prerequisites,
            refs: vec![BundledRef {
                name: name.to_owned(),
                tip: commit.clone(),
            }],
            chunks: Vec::new(),
            size: made.size,
        },
        file: made.file,
    })
}

/// A bundle made, and what its header asks for.
struct Made {
    file: PathBuf,
    prerequisites: Vec<GitOid>,
    size: u64,
}

/// `git bundle create` of `include` without `exclude`, the list on
/// standard input, into the staging directory.
async fn create(
    git: Git<'_>,
    include: &[String],
    exclude: &[GitOid],
    (staging, staged): (&Path, &mut Staged),
) -> Result<Made, HandoverError> {
    let list: String = include
        .iter()
        .map(|name| format!("{name}\n"))
        .chain(exclude.iter().map(|oid| format!("^{oid}\n")))
        .collect();
    let revisions = staged.add(disk::temporary_in(staging, PREFIX));
    let file = staged.add(disk::temporary_in(staging, PREFIX));
    let written = revisions.clone();
    blocking(move || {
        disk::create_private(&written)
            .and_then(|mut out| out.write_all(list.as_bytes()))
            .map_err(|error| disk_failed(&error, &written))
    })
    .await??;
    git.run_with_input(
        [
            OsStr::new("bundle"),
            OsStr::new("create"),
            OsStr::new("--quiet"),
            file.as_os_str(),
            OsStr::new("--stdin"),
        ],
        &revisions,
    )
    .await?;
    let read = file.clone();
    let (prerequisites, size) = blocking(move || {
        let size = std::fs::metadata(&read)?.len();
        Ok::<_, io::Error>((prerequisites(&read)?, size))
    })
    .await?
    .map_err(|error| disk_failed(&error, &file))?;
    Ok(Made {
        file,
        prerequisites,
        size,
    })
}

/// The commits the bundle at `path` needs, from its header: its `-<oid>`
/// lines before the blank line that starts its pack.
fn prerequisites(path: &Path) -> io::Result<Vec<GitOid>> {
    let invalid = |what: &str| io::Error::new(io::ErrorKind::InvalidData, what.to_owned());
    let mut reader = BufReader::new(File::open(path)?.take(HEADER_MOST));
    let mut line = String::new();
    reader.read_line(&mut line)?;
    if !matches!(line.as_str(), "# v2 git bundle\n" | "# v3 git bundle\n") {
        return Err(invalid("not a git bundle"));
    }
    let mut needed = Vec::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Err(invalid("the bundle's header doesn't end"));
        }
        let text = line.trim_end_matches('\n');
        if text.is_empty() {
            return Ok(needed);
        }
        if let Some(rest) = text.strip_prefix('-') {
            let oid = rest.split(' ').next().unwrap_or_default();
            needed.push(GitOid::parse(oid).map_err(|_| invalid("a prerequisite isn't an oid"))?);
        }
    }
}

/// The commits among `oids` the clone lacks.
async fn missing(git: Git<'_>, oids: &[GitOid]) -> Vec<GitOid> {
    let mut missing = Vec::new();
    for oid in oids {
        if !git.has(oid).await {
            missing.push(oid.clone());
        }
    }
    missing
}

/// Fetches from `remote` what `part` needs and the clone lacks: its Base
/// branch and its branch first, then each commit still missing by its id.
///
/// # Errors
///
/// [`HandoverError::BaseMissing`] naming a commit that is still missing.
pub(super) async fn fetch_missing(
    git: Git<'_>,
    remote: &str,
    part: &BundleRecord,
) -> Result<(), HandoverError> {
    let lacking = missing(git, &part.prerequisites).await;
    if lacking.is_empty() {
        return Ok(());
    }
    let mut branches = vec![part.branch.as_str()];
    branches.extend(part.base.as_ref().map(|base| base.branch.bare(remote)));
    for branch in branches {
        if let Err(failed) = cli::fetch(git.config, git.dir, remote, branch, FETCH_PATIENCE).await {
            tracing::debug!(?failed, branch, "couldn't fetch what a part needs");
        }
    }
    for oid in missing(git, &lacking).await {
        git.fetch_commit(remote, &oid).await;
    }
    match missing(git, &lacking).await.into_iter().next() {
        Some(oid) => Err(HandoverError::BaseMissing(oid.to_string())),
        None => Ok(()),
    }
}

/// Takes in the part of `workspace` at `file`, which `part` describes:
/// checks it, puts its objects in the clone and creates its refs. A ref
/// that exists already must have the same tip: nothing is overwritten.
pub(super) async fn apply(
    git: Git<'_>,
    workspace: WorkspaceId,
    part: &BundleRecord,
    file: &Path,
) -> Result<(), HandoverError> {
    if let Some(bundled) = part
        .refs
        .iter()
        .find(|bundled| !allowed(workspace, &bundled.name))
    {
        tracing::warn!(name = %bundled.name, %workspace, "a part names a ref it may not");
        return Err(HandoverError::Failed(
            "a part names a ref it may not".to_owned(),
        ));
    }
    for step in ["verify", "unbundle"] {
        git.run([OsStr::new("bundle"), OsStr::new(step), file.as_os_str()])
            .await?;
    }
    for bundled in &part.refs {
        match git.resolve(&bundled.name).await {
            Some(tip) if tip == bundled.tip => {}
            Some(_) => {
                tracing::error!(name = %bundled.name, %workspace, "a ref a part carries points elsewhere here");
                return Err(HandoverError::Failed(
                    "a ref a part carries points elsewhere here".to_owned(),
                ));
            }
            None => git.create_ref(&bundled.name, &bundled.tip).await?,
        }
    }
    if holds(git, part).await {
        Ok(())
    } else {
        Err(HandoverError::Failed("a part lacks its commits".to_owned()))
    }
}

/// Puts `branch` at `head` into `worktree` and `wip`'s files into it,
/// unstaged: ignored files stay, `.context/` with them.
pub(super) async fn check_out(
    worktree: Git<'_>,
    branch: &BranchName,
    head: &GitOid,
    wip: &GitOid,
) -> Result<(), HandoverError> {
    worktree.run(["clean", "-f", "-d", "-q"]).await?;
    worktree
        .run([
            "checkout",
            "--quiet",
            "--force",
            "-B",
            branch.as_str(),
            head.as_str(),
        ])
        .await?;
    worktree
        .run(["read-tree", "-u", "--reset", wip.as_str()])
        .await?;
    worktree.run(["reset", "--quiet"]).await.map(|_| ())
}

/// The Orphaned ref `workspace`'s changes on `machine` get at `at`:
/// `refs/ensemblr/orphaned/<workspace>/<machine>/<yyyymmddThhmmssZ>`.
pub(super) fn orphan_name(workspace: WorkspaceId, machine: MachineId, at: DateTime<Utc>) -> String {
    format!(
        "{REF_ROOT}orphaned/{workspace}/{machine}/{}",
        at.format("%Y%m%dT%H%M%SZ")
    )
}

/// Creates the Orphaned ref `name` at `commit`, or `name-<n>` when it is
/// taken: never over another. The name it got.
pub(super) async fn create_orphan(
    git: Git<'_>,
    name: &str,
    commit: &GitOid,
) -> Result<String, HandoverError> {
    for n in 0..ORPHANS_A_SECOND {
        let candidate = if n == 0 {
            name.to_owned()
        } else {
            format!("{name}-{n}")
        };
        if git.resolve(&candidate).await.is_none() {
            git.create_ref(&candidate, commit).await?;
            return Ok(candidate);
        }
    }
    Err(HandoverError::Failed(
        "too many Orphaned refs in one second".to_owned(),
    ))
}

#[cfg(test)]
mod tests {
    use ensemblr_core::WorkspaceId;

    use super::allowed;

    #[test]
    fn a_part_creates_only_its_own_workspaces_refs_made_of_plain_names() {
        let workspace = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
        let other = WorkspaceId::from_uuid(uuid::Uuid::now_v7());

        for name in [
            format!("refs/ensemblr/checkpoints/{workspace}/12"),
            format!("refs/ensemblr/orphaned/{workspace}/machine/20261026T120000Z-1"),
            format!("refs/ensemblr/archived/{workspace}"),
        ] {
            assert!(allowed(workspace, &name), "{name}");
        }
        for name in [
            format!("refs/ensemblr/checkpoints/{other}/12"),
            format!("refs/heads/{workspace}"),
            format!("refs/ensemblr/wip/{workspace}"),
            format!("refs/ensemblr/checkpoints/{workspace}/"),
            format!("refs/ensemblr/checkpoints/{workspace}/../x"),
            format!("refs/ensemblr/orphaned/{workspace}/a/.hidden"),
            format!("refs/ensemblr/orphaned/{workspace}/a.lock"),
            format!("refs/ensemblr/orphaned/{workspace}/a b"),
            format!("refs/ensemblr/archived/{workspace}/x"),
        ] {
            assert!(!allowed(workspace, &name), "{name}");
        }
    }
}
