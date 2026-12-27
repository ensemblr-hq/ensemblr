//! Push branch: `git push`, or with no upstream and `set_upstream_on_push`
//! on, `git push --set-upstream <remote> HEAD:<branch>`. What the remote
//! said when it refused is a code; the monitor is poked after.

use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_core::review::settings;
use ensemblr_protocol::{Failure, PushRejection, ReviewFailure, ReviewGit, ReviewResponse};

use super::facts;
use crate::review::run::{self, Ran};
use crate::shared::Shared;

/// What git says when the remote has commits the branch hasn't.
const NON_FAST_FORWARD: [&str; 3] = ["non-fast-forward", "fetch first", "stale info"];

/// What git or the remote says when a hook refused.
const HOOK: [&str; 2] = ["hook declined", "pre-receive hook"];

/// What git says when the credentials didn't work.
const AUTH: [&str; 5] = [
    "authentication failed",
    "permission denied",
    "could not read username",
    "the requested url returned error: 403",
    "invalid username or password",
];

/// What GitHub says about a protected branch.
const PROTECTED: [&str; 2] = ["protected branch", "gh006"];

/// `Push`: pushes the branch of `workspace` in `shared`, setting its upstream
/// when it has none. Returns whether it set one.
///
/// # Errors
///
/// [`ReviewFailure::NoUpstream`], [`ReviewFailure::NothingToPush`],
/// [`ReviewFailure::PushRejected`], or [`ReviewFailure::Git`].
pub(in crate::review) async fn push(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<ReviewResponse, Failure> {
    let facts = facts::live(shared, workspace)?;
    let config = &shared.config;
    let upstream = run::git(
        config,
        &facts.worktree,
        [
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ],
        ReviewGit::Push,
    )
    .await?
    .succeeded();
    let set_upstream = !upstream;
    if set_upstream && !settings::set_upstream_on_push(&facts.layers.layers()) {
        return Err(Failure::Review(ReviewFailure::NoUpstream));
    }
    let target = format!("HEAD:{}", facts.branch);
    let mut args = vec!["push", "--porcelain"];
    if set_upstream {
        args.extend(["--set-upstream", &facts.remote, &target]);
    }
    let ran = run::git(config, &facts.worktree, args, ReviewGit::Push).await?;
    let pushed = outcome(&ran);
    shared.review.forge.inner.poke(workspace);
    pushed.map(|()| ReviewResponse::Pushed { set_upstream })
}

/// What `git push --porcelain` ending as `ran` means.
fn outcome(ran: &Ran) -> Result<(), Failure> {
    let said = format!("{}\n{}", String::from_utf8_lossy(&ran.stdout), ran.stderr).to_lowercase();
    if ran.succeeded() {
        // Each ref's line has tabs; `=` flags one already up to date.
        let mut refs = said.lines().filter(|line| line.contains('\t')).peekable();
        let up_to_date = refs.peek().is_some() && refs.all(|line| line.starts_with('='));
        return if up_to_date {
            Err(Failure::Review(ReviewFailure::NothingToPush))
        } else {
            Ok(())
        };
    }
    let reason = if NON_FAST_FORWARD.iter().any(|phrase| said.contains(phrase)) {
        PushRejection::NonFastForward
    } else if PROTECTED.iter().any(|phrase| said.contains(phrase)) {
        PushRejection::Protected
    } else if HOOK.iter().any(|phrase| said.contains(phrase)) {
        PushRejection::Hook
    } else if AUTH.iter().any(|phrase| said.contains(phrase)) {
        PushRejection::Auth
    } else if said.contains("[rejected]") || said.contains("[remote rejected]") {
        PushRejection::Other
    } else {
        tracing::warn!(status = ?ran.status, stderr = %ran.stderr.trim(), "git push failed");
        return Err(Failure::Review(ReviewFailure::Git {
            command: ReviewGit::Push,
            status: ran.status,
        }));
    };
    tracing::warn!(?reason, stderr = %ran.stderr.trim(), "the remote refused the push");
    Err(Failure::Review(ReviewFailure::PushRejected { reason }))
}

#[cfg(test)]
mod tests {
    use ensemblr_protocol::{Failure, PushRejection, ReviewFailure, ReviewGit};

    use super::outcome;
    use crate::review::run::Ran;

    fn ran(status: i32, stdout: &str, stderr: &str) -> Ran {
        Ran {
            status: Some(status),
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.to_owned(),
        }
    }

    fn rejected(reason: PushRejection) -> Result<(), Failure> {
        Err(Failure::Review(ReviewFailure::PushRejected { reason }))
    }

    #[test]
    fn a_push_that_moved_the_branch_succeeds_and_one_that_moved_nothing_says_so() {
        let moved = "To /tmp/origin.git\n \tHEAD:refs/heads/me/x\t[new branch]\nDone\n";
        assert_eq!(outcome(&ran(0, moved, "")), Ok(()));
        let fast = "To /tmp/origin.git\n \trefs/heads/me/x:refs/heads/me/x\t1a2b..3c4d\nDone\n";
        assert_eq!(outcome(&ran(0, fast, "")), Ok(()));
        let nothing =
            "To /tmp/origin.git\n=\trefs/heads/me/x:refs/heads/me/x\t[up to date]\nDone\n";
        assert_eq!(
            outcome(&ran(0, nothing, "")),
            Err(Failure::Review(ReviewFailure::NothingToPush))
        );
    }

    #[test]
    fn what_the_remote_said_names_the_rejection() {
        let fetch_first = "To o\n!\trefs/heads/x:refs/heads/x\t[rejected] (fetch first)\nDone\n";
        assert_eq!(
            outcome(&ran(1, fetch_first, "error: failed to push some refs")),
            rejected(PushRejection::NonFastForward)
        );
        let hook =
            "To o\n!\trefs/heads/x:refs/heads/x\t[remote rejected] (pre-receive hook declined)\n";
        assert_eq!(outcome(&ran(1, hook, "")), rejected(PushRejection::Hook));
        let protected = "remote: error: GH006: Protected branch update failed for refs/heads/main.";
        assert_eq!(
            outcome(&ran(1, "", protected)),
            rejected(PushRejection::Protected)
        );
        let auth = "fatal: Authentication failed for 'https://github.com/o/r.git/'";
        assert_eq!(outcome(&ran(128, "", auth)), rejected(PushRejection::Auth));
        let other = "To o\n!\trefs/heads/x:refs/heads/x\t[rejected] (shallow update not allowed)\n";
        assert_eq!(outcome(&ran(1, other, "")), rejected(PushRejection::Other));
        assert_eq!(
            outcome(&ran(
                128,
                "",
                "fatal: 'nowhere' does not appear to be a git repository"
            )),
            Err(Failure::Review(ReviewFailure::Git {
                command: ReviewGit::Push,
                status: Some(128)
            }))
        );
    }
}
