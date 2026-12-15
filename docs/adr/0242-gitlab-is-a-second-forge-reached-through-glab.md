# GitLab is a second forge, reached through `glab`

Amended by ADR 0246 for avatars.

Amends [ADR 0191](0191-an-environment-signs-in-for-itself-and-the-user-can-copy-an-integrations-sign-in-to-another.md) and [ADR 0199](0199-the-daemon-runs-a-vendors-installer-and-sign-in-when-the-user-asks.md) for `glab`.

The user wants everything Ensemblr does with GitHub to work with GitLab, on gitlab.com and on self-managed hosts: cloning, the pull request monitor and the Checks tab, review threads, deployments, merge and close-out, Create and Update pull request, Mark ready, base retargeting, the Board's Backlog, Create from, Quick start, avatars, Setup, the Fleet's Copy sign-in, the policy gate and the text agents read. ADR 0239 gives the daemon a place for a second forge. This ADR says how GitLab fills it.

## Decision

**The daemon talks to GitLab through `glab api`.** Every read and write goes to GitLab's REST API v4 through `glab api --hostname <host>`, with the project's numeric id, so the answers are GitLab's documented objects rather than whatever a `glab` subcommand prints in a given release. The exceptions are `glab auth status --output json` and `glab version` for Setup, and `glab repo clone` for a clone. Agents get `glab` subcommands in their prompts (`glab mr create`, `glab mr update`, `glab ci trace`). The daemon reads HTTP status codes and the `RateLimit-*` and `Retry-After` headers (`glab api --include`), not English error text. Setup requires a minimum `glab` version, the first one with `auth status --output json`, pinned from `glab`'s changelog by the builder.

**Ensemblr never handles a GitLab token, with one exception.** Sign-in is `glab auth login --hostname <host>` run by the user: Setup's row for each GitLab host offers the command to copy and a Run in terminal button, which opens a Dock terminal with the command typed in. The user picks the browser, the device code or a token inside `glab`. The check runs again when that terminal's command ends. A token in the environment counts as signed in (ADR 0240). The exception is Copy sign-in (below).

**Install is Homebrew first.** With Homebrew found, Install runs `brew install glab`. Without it, macOS gets GitLab's release archive only if its signing Team ID has been verified from a real downloaded release and pinned in the code, as `gh`'s `VEKTX9H2N7` is. Explorers saw `W6RC2CZR58` (GitLab Inc.) on v1.138.0; the builder checks it again before pinning. If it can't be verified, the row offers a link to GitLab's install page. Linux keeps links, as ADR 0199 says.

**Copy sign-in covers `glab`, for one host at a time.** The source Environment exports the token `glab` uses for that host: the adopted environment variable when there is one, otherwise `glab`'s stored token. The target signs in with `glab auth login --hostname <host> --stdin`, the token on standard input. The token stays in memory and is never logged or stored by Ensemblr, as ADR 0191 says for `gh`. The dialog says two things `gh` doesn't need: a token from a browser sign-in expires on the target within hours because the target gets no refresh token, and a `GITLAB_TOKEN` in the target's environment takes precedence over the copied one.

**GitLab's states map onto core's pull request types.**

- `state` and `draft` give `PrState`. `detailed_merge_status` gives `MergeStateStatus`:
  - `mergeable` is Clean;
  - `conflict` is Dirty;
  - `need_rebase` is Behind;
  - `draft_status` is Draft;
  - `ci_still_running` and `ci_must_pass` are Unstable;
  - the approval, discussion and policy blocks are Blocked;
  - `checking`, `unchecked`, `preparing` and `approvals_syncing` are Unknown.

  A server too old for `detailed_merge_status` falls back to `merge_status`.
- `has_conflicts` gives `Mergeable`, and only once the status is settled.
- Approvals give `ReviewDecision`. They are a capability, and a host or tier without them shows the approval state as unknown.
- The checks are the jobs and bridges of the merge request's head pipeline, plus the commit's external statuses. A job that failed but was allowed to fail is a warning. A manual job is manual. A job's stage is its group, in the place GitHub's workflow goes.
- Review threads are the merge request's resolvable discussions, read-only as on GitHub. A diff note whose position is for an older head than the merge request's is outdated.
- A deployment is the newest successful one whose commit is the head, with its environment's external URL.

**Merging uses the project's merge method plus a squash toggle.** GitLab fixes the method per project (merge commit, merge commit with semi-linear history, or fast-forward), so the merge dialog names it and offers squash as the project's `squash_option` allows. A merge always sends `auto_merge=false` (`merge_when_pipeline_succeeds=false` on older servers) and the head commit it previewed. GitLab has no administrator bypass, so the dialog doesn't offer to override failing checks. A project with merge trains queues the merge request, which reads as Queued.

**The rest follows GitHub's rules.**

- The Backlog lists each Project's 100 most recently updated open, unassigned issues.
- Create from lists merge requests and issues, finding a typed number by its iid.
- The close-out closes the linked GitLab issue.
- Quick start lists the user's groups and namespaces where they may create a project, creates it private and pushes.
- Avatars come from the `avatar_url` GitLab gives, fetched without credentials; one that needs sign-in shows the initials instead. ADR 0246 amends this: Project and group pictures come through `glab`.
- The branch prefix that uses the GitHub login uses the GitLab username on a GitLab Project.

**The policy gate knows `glab`.**

- Read only and Plan Mode allow a named list of reads, and `glab api` only as GET.
- Read only, Plan Mode and AFK refuse every command that prints a secret: `glab variable` and `glab config get token`, plus `glab auth status --show-token`, which also has the short form `-t`.
- AFK refuses merging (`mr merge` and its alias `mr accept`), approving, commenting, closing, reopening and resolving, through the CLI, the REST API and GraphQL. It also refuses MCP tools named for merging a merge request.

## Considered options

- **The daemon runs `glab auth login --web`, as it does for `gh`.** `glab`'s browser sign-in waits for a callback on localhost and, on a self-managed host, needs an OAuth application an administrator registered. Its device flow needs GitLab 17.9. The user chose the terminal, which works for every host and sign-in method.
- **A token field in Ensemblr.** Ensemblr would hold a credential, against ADR 0125 and ADR 0199.
- **Ensemblr's own HTTP client for GitLab's API.** Ensemblr would then need the token itself.
- **`glab` subcommands with JSON output for the daemon's reads.** They print a different shape per command and per release (`issue list` takes `-O json` where the others take `-F json`), and `glab` ships several releases a week.

## Consequences

- A user who already uses `glab` in a terminal needs nothing new, apart from the minimum version.
- A self-managed host that `glab` hasn't signed in to has no forge until the user signs in or sets `git.forge = "gitlab"` (ADR 0239).
- Free-tier and older servers show unknown approvals, no merge trains and, without `detailed_merge_status`, coarser merge reasons.
- `just ensemblr-test-live-glab` exercises the whole flow against a scratch project named by `ENSEMBLR_LIVE_GLAB_REPO`.
