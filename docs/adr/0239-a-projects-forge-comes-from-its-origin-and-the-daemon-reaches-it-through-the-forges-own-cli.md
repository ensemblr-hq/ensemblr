# A Project's forge comes from its origin, and the daemon reaches it through the forge's own CLI

ADR 0271 amends it for the Backlog: an issue is its forge's own id, and its page until one is known.

Ensemblr has known one forge so far. A Project counts as GitHub when its `origin` points at `github.com` (`ensemblr-daemon`'s `projects::github_repository`), and any other Project has no pull requests, no Checks and no Backlog. GitLab support (ADR 0242) adds a second forge, on gitlab.com and on self-managed hosts, and needs one place where the daemon decides which forge a Project is on and how to reach it.

## Decision

**A forge is GitHub or GitLab.** `ensemblr-core` holds `Forge { Github, Gitlab }` and `ForgeRepo { forge, host, path, web_url }`. `path` keeps every namespace segment, so `group/sub/project` is one path and `owner/repo` is a path of two. Each forge's URL rules sit beside these types as pure functions: a pull request's page (`/pull/N` on GitHub, `/-/merge_requests/N` on GitLab), an issue's (`/issues/N`; `/-/issues/N` and `/-/work_items/N`), and the page that starts a new pull request. `PrRef::belongs_to`, the Backlog's issue URL parser, the close-out's issue parser and the compare link all go through them.

**A Project's forge is decided from four sources, strongest first:**

1. The Project's `git.forge` setting: `auto` (the default), `github`, `gitlab` or `none`. The committed `.ensemblr/settings.toml` wins over the user's personal value, as for every other repository setting (`layers::forge`; a personal value under a committed one is stored but shadowed). This corrects the first version of this ADR, which had it the other way round.
2. `github.com` is GitHub. No other host is GitHub, as before this ADR.
3. `gitlab.com` is GitLab. So is any host `glab auth status` reports, and the host `GITLAB_HOST` names (ADR 0240).
4. Any other host has no forge.

The daemon sends no request to an unknown host to find out what it runs. The `origin` key (`project_key::normalize`) already holds the host and the full path, so no synced event gains a field for this.

**The daemon reaches each forge through the user's own CLI**: `gh` for GitHub, `glab` for GitLab. The pull request monitor, its queue and tiers, the Checks view and the merge flow work on `ForgeRepo` and core's snapshot types; only each forge's fetch and parse modules know its commands and its JSON. The daemon dispatches with a `match` over the two forges, not a trait object. Tests fake each CLI as a program on `PATH`, the way the fake `gh` works today, so a Rust interface would add indirection without making anything easier to test.

**Core's pull request types carry both forges.** `PrSnapshot`, `PrState`, `Mergeable`, `MergeStateStatus`, `ReviewDecision` and `Check` stay, and GitLab's states map into them (ADR 0242). New fields are optional. In code a GitLab merge request is a pull request; on screen each forge keeps its own word through a Fluent `$forge` select (ADR 0212).

**Synced events and the wire change only by addition.** New variants (`Tracker::Gitlab`, `AttachmentKind::GitlabIssue` and `MergeRequest`, `CheckId::GlabInstalled` and `GlabSignedIn`, the `Glab*` failures) and `#[serde(default)]` fields. No serde tag is renamed, and `ProjectEvent::Registered.remote` keeps meaning GitHub's `owner/repo`, so events written by a daemon before this ADR read the same.

**Local tables change where a migration is cheap.** `repo_github` becomes `forge_repo`, keyed by Project, with the forge, the host, the path, the project's numeric id on GitLab, its merge settings and its capabilities. `github_issues` gains a `forge` column and holds both forges' Backlog issues. `pr_snapshots` and `github_threads` keep their names and shapes, because a Move carries them to an Environment that may run an older daemon.

**A forge host has capabilities, and some are unknown.** A self-managed GitLab can be older than an API field or lack a paid feature such as approval rules or merge trains. `Capability { Supported, Unsupported, Unknown }` records what the daemon found for each host and project. The app shows an unknown capability as unknown, never as passing.

## Considered options

- **A `Forge` trait behind `dyn`.** It hides the differences between the forges, which are many, behind one signature each, and the tests fake programs anyway.
- **Neutral names for the wire tags and tables** (`change_request`, `review_threads`). A Fleet peer or a Move target on an older daemon could no longer read them, and the migration would block rolling the daemon back for nothing a user sees.
- **Asking an unknown host for `/api/v4/version`** to recognise a GitLab. That sends requests to hosts the user never named. The user chose the signed-in hosts plus the setting.
- **GitHub Enterprise Server through `gh`'s signed-in hosts.** The same seam would take it, but nobody asked for it. GitHub stays `github.com` only.

## Consequences

- GitHub Projects behave as before, apart from the faster status of ADR 0241.
- The local store migration moves the daemon's store version forward, so a daemon update past it can't roll back to an older build.
- A GitLab host the user hasn't signed in to with `glab` is a Project without a forge until they sign in or set `git.forge = "gitlab"`; Setup then offers the sign-in for that host.
- Every message on screen that names GitHub or says "pull request" gets a `$forge` select in all eleven languages.
