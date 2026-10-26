//! AFK's history deny list (the plan's §1.2): `gh pr merge` and the merge,
//! auto-merge and review-thread GraphQL mutations, `gh pr
//! review|comment|close|reopen`, a forced or deleting `git push`, `git
//! commit --amend`, `git rebase`, `git filter-branch`/`filter-repo`, `git
//! pull`, and `git merge` but `--abort`. It lexes tolerantly and recurses
//! into `bash -c`, `sh -c` and `nix develop -c`.

use super::Denial;

/// The rule `command` breaks while AFK is on, if any.
#[must_use]
#[expect(
    clippy::unimplemented,
    reason = "phase 11 step 0: Builder A implements"
)]
pub fn afk_denial(command: &str) -> Option<Denial> {
    let _ = command;
    unimplemented!("phase 11, Builder A")
}
