# Phase 27: The forge seam, and pull request status without the wait

- Linear: [TSC-420](https://linear.app/theswisscheese/issue/TSC-420), a sub-issue of [TSC-312](https://linear.app/theswisscheese/issue/TSC-312)
- Depends on: [phase 10](phase-10-review-and-prs.md), [phase 14](phase-14-integrations.md), [phase 19](phase-19-environments-and-the-fleet.md), [phase 20](phase-20-install-and-sign-in.md)
- ADRs: 0239, 0240, 0241, with 0105, 0113, 0115, 0121, 0150, 0155, 0191, 0199, 0212
- Crates: `ensemblr-core`, `ensemblr-protocol`, `ensemblr-client`, `ensemblr-daemon`, `ensemblr-policy` (the brief's input only), `ensemblr-app` (state and compile arms only)
- Inventory: `.context/gitlab/inventory.md` in Workspace `assessing-gitlab-glab` (the GitHub integration, file by file)

## Goal

Two things, in one package that lands before any GitLab work:

1. The forge seam (ADR 0239). The daemon decides each Project's forge from its `origin`, `glab`'s hosts and the `git.forge` setting, reaches GitHub through a forge-neutral monitor, and every core, protocol and event type GitLab needs exists. Phase 28's packages then build against a frozen contract in parallel.
2. Pull request status that keeps up (ADR 0241): probes between refreshes, local signals, a refresh after restart, lanes instead of two processes, and a Checks feed that fetches only what is on screen. GitHub gets it here; GitLab inherits it in phase 28.

Apart from latency, GitHub behaves as it does today. The forge CLIs also get the login shell's forge variables (ADR 0240), which fixes `GH_TOKEN` and is what `glab` with `GITLAB_TOKEN` needs.

## Decisions

The user decided these on 2026-12-11 in Workspace `assessing-gitlab-glab`:

1. Scope is full parity with GitHub, on gitlab.com and self-managed hosts (phase 28).
2. The latency fixes go in this phase, so both forges inherit them. The painful cases: (a) checks and merge state lag on an idle pull request; (b) stale after an app or daemon restart; (c) conflicts show late when the base moves; (d) after a failed CI run, a push takes a while to show checks running.
3. The daemon must see the environment the user's shell gives `glab` and `gh`, and an environment token counts as signed in.
4. Classify a host from `glab`'s signed-in hosts with a per-Project override setting; no network probe.
5. Synced events and the wire change only by addition; local tables are renamed only where a migration is cheap.
6. The UI says "merge request" and "MR" on GitLab through a Fluent `$forge` select.

Decided without the user (logged in `ASSUMPTIONS.md`): the constants below; ETags in memory only; `github_threads` and `pr_snapshots` keep their names; `AttachmentKind::MergeRequest` is a kind of its own; GitHub stays `github.com` only.

## Contract

Frozen once this phase lands. Phase 28's packages build against it and add no core, protocol or event types of their own.

### Core (`ensemblr-core`)

- `forge` module:
  - `Forge { Github, Gitlab }`, serde `github` and `gitlab`.
  - `ForgeRepo { forge, host, path, web_url }`, where `path` holds every namespace segment.
  - `ForgeSetting { Auto, Github, Gitlab, None }` for `git.forge`.
  - `classify(origin_key, setting, gitlab_hosts) -> Option<(Forge, host, path)>`: the rules of ADR 0239, pure.
  - URL functions: `change_url(repo, number)`, `issue_url(repo, number)`, `new_change_url(repo, base, head)` (GitHub's compare page with `expand=1`; GitLab's `/-/merge_requests/new?merge_request[source_branch]=…&merge_request[target_branch]=…`).
  - Parsers: `parse_change_url(url)` and `parse_issue_url(url)`, which accept `/pull/N`, `/-/merge_requests/N`, `/issues/N`, `/-/issues/N`, `/-/work_items/N`, nested groups, and ignore the query and fragment.
  - `Capability { Supported, Unsupported, Unknown }` and `ForgeCapabilities { approvals, merge_trains, detailed_merge_status, auto_merge_param, deployments, external_status_checks }`, each a `Capability`.
- `review::pr`:
  - `PrRef::belongs_to` takes a `&ForgeRepo`.
  - `TierFacts.github` becomes `forge: bool`, and `TierFacts` gains `awaiting_head: bool`.
  - New `awaiting_push(snapshot, pushed_head) -> bool`.
  - `checking` counts `awaiting_head`, and so does the `pill`.
  - `CheckState` gains `Warning` (failed but allowed to fail) and `Manual`.
  - `Check.workflow` is documented as the check's group: the workflow on GitHub, the stage on GitLab.
  - `PrSnapshot` gains, `#[serde(default)]`:
    - `merge_detail: Option<MergeDetail>`. `MergeDetail` is `NeedsRebase`, `Draft`, `ChecksRunning`, `ChecksMustPass`, `NotApproved`, `ChangesRequested`, `DiscussionsUnresolved`, `Policy`, `Conflict`, `Checking`, `Mergeable` or `Other(String)`.
    - `approvals: Option<Approvals { approved: bool, left: Option<u32> }>`.
  - Rename the Rust types `GithubThread` and `GithubComment` to `ForgeThread` and `ForgeComment`. The serialized shape is unchanged. `ForgeComment.login` keeps its name.
- `review::merge`: `ProjectMergeMethod { MergeCommit, SemiLinear, FastForward }` and `SquashOption { Never, Always, DefaultOn, DefaultOff }`, for GitLab's merge preview.
- `integrations`: `TrackerKey::Gitlab { repo, iid }`, where `repo` is `host/path`.
- `workspace`: `Tracker::Gitlab { iid }`.
- `attachment`: `AttachmentKind::GitlabIssue` (wire `gitlab_issue`) and `AttachmentKind::MergeRequest` (wire `merge_request`).
- `setup`:
  - `CheckId::GlabInstalled` and `CheckId::GlabSignedIn`; both are Optional.
  - `CheckProblem::GlabMissing`, `GlabOld { minimum }` and `GlabSignedOut { hosts }`.
  - `Program::Glab`.
  - `Way::Terminal`: a Dock terminal with the command typed in.
  - `Fact::Accounts(Vec<HostAccount { host, user, source: TokenSource { Stored, Environment { variable } } }>)`.
- `config` and `layers`:
  - The settings.toml key `git.forge`, with personal-layer override, added to Ensemblr's schema the way `[linear] teams` was.
  - `BranchPrefixSource::GithubUsername` keeps its config value `github-username`. On a GitLab Project it means the GitLab username.

### Protocol (`ensemblr-protocol`, `PROTOCOL_VERSION` 70 → 71)

Every new field is `#[serde(default)]`, and every new variant is one an older peer never receives unless it asked for it.

- `ProjectInfo.forge: Option<ForgeInfo { forge, host, path, web_url, capabilities }>`.
- `ChecksView`:
  - `forge: Option<Forge>`, with `github: bool` kept equal to `forge == Some(Github)`;
  - `pushed_head: Option<CommitId>`, set while waiting for the forge to report a pushed head;
  - `merge_policy: Option<GitlabMergePolicy { method: ProjectMergeMethod, squash: SquashOption }>`.
- `ReviewRequest`:
  - `SubscribeChecks` gains `want: ChecksWant { threads, deployment }`, which defaults to both true for older clients.
  - New `SetChecksWant { workspace, want }`.
  - New `AppVisibility { workspace: Option<WorkspaceId>, active: bool }`. The existing `AppFocused` is read as `AppVisibility { active: true }`.
- `MergePreview` gains `merge_policy` (as above) and `override_available: bool` (false on GitLab).
- Failures:
  - `ReviewFailure::{GlabUnavailable, GlabNotAuthenticated { host }, GlabRateLimited { retry_after_s }, GlabFailed}` and `RefreshProblem`'s `Glab*` twins;
  - `GlabCommand` and `Failure::GlabFailed { command, status }`;
  - `SourceProblem::{GlabMissing, GlabNotAuthenticated, GlabRateLimited, GlabFailed}`;
  - `PublishProblem::GlabSignedOut`.
- Integrations:
  - `TrackerSource::Gitlab { project, repo }` and `IssueSource::Gitlab`;
  - `SignInRef::Glab { host }`, `SignInExport::Glab { host, token: SecretValue }` and `IntegrationsRequest::ImportGlabToken { host, token }`;
  - `SignInExported` says whether the token came from the environment and whether it was a browser (OAuth) sign-in.
- Settings:
  - `ListForgeOwners { forge, host }` → `ForgeOwners { owners: Vec<ForgeOwner { path, name, kind: User | Group, blocked }> }`;
  - `ListForgeRepositories { forge, host, owner }` → `ForgeRepositories { Vec<ForgeRepoInfo { path, description, visibility: Private | Internal | Public, updated_at }> }`;
  - `CreateProject` gains `forge: Option<ForgeTarget { forge, host }>`, which defaults to GitHub;
  - `ForgeAvatar { forge, host, owner }`;
  - `RepoSetting::Forge(ForgeSetting)`.
  - The existing `ListGhOwners`, `ListGhRepositories` and `GhAvatar` stay as GitHub's.
- `SourceRequest::Issue { repo }` takes a `host/path` repo on GitLab. `PullRequestInfo` and `IssueInfo` gain `forge`.

### Daemon (`ensemblr-daemon`)

- `forge` module:
  - `resolve(shared, project) -> Option<ForgeRepo>` runs core's `classify` over the `origin` key, the `git.forge` setting and the GitLab host list. The host list comes from `glab auth status --all --output json` (and `GITLAB_HOST`). It is read at start, after Setup's Check again and after a sign-in ends, and cached in memory.
  - `ForgeCli { Gh, Glab }` dispatch with the runner for each.
  - `glab::api(config, host, method, path, fields, etag) -> ApiAnswer { status, etag, rate: RateHeaders, body }` over `glab api --include --hostname <host>`. Status codes are read from the answer; English stderr is never parsed. `gh::api` is the same shape for GitHub's probes.
  - `Config.glab`, default `glab`.
  - `spawn::QUIET` gains `GLAB_NO_PROMPT=1`, `GLAB_CHECK_UPDATE=false` and `GLAB_SEND_TELEMETRY=false`.
- Forge environment (ADR 0240): `adopt_login_agent` becomes `adopt_login_environment`. It keeps the SSH agent and the forge variables as secret values and sets them in `spawn::command`. It re-reads on request (at most once per `LOGIN_REREAD` = 10 s), and diagnostics list the names only.
- `review/github/` becomes `review/forge/`:
  - `monitor`, `queue`, `refresh`, `store`, `view`, `actions`, `push` and `facts` are forge-neutral;
  - `github/{fetch,parse}` move under it;
  - `gitlab/{fetch,parse}` exist as stubs that answer `NotGithub` (`shortcut:` marker, filled in phase 28).
- Local store migration:
  - new `forge_repo(project PK, forge, host, path, project_id, web_url, merge_methods JSON, merge_policy JSON, capabilities JSON, fetched_at)`, filled from `repo_github`, which is then dropped;
  - `github_issues` gains `forge TEXT NOT NULL DEFAULT 'github'`.
- Latency (ADR 0241), constants in `review/forge/monitor.rs` unless noted:

| Name | Value | Replaces |
| --- | --- | --- |
| `REPO_PROBE` | 15 s | nothing (only the 120 s tier) |
| `CHECKS_PROBE` | 10 s | the 30 s tier while checking |
| `SHOWN_PROBE` | 5 s | nothing |
| `GITHUB_PROBES_PER_MIN` | 300 | |
| `GITLAB_REQUESTS_PER_MIN` | 120 per host | |
| `RATE_FLOOR` | 10% of the limit | |
| `STARTUP_STAGGER` | 400 ms | no refresh at start |
| `RECONNECT_STALE` | 60 s | |
| `AFTER_PUSH_OPEN` | 3, 8, 15, 30 s | nothing for an open pull request |
| `AFTER_BASE_MOVE` | 5, 15, 30 s | nothing |
| `AFTER_COMMAND` | 2, 10, 30 s after the call ends | 10, 30 s after it starts |
| `BACKGROUND_LANES` | 4 per host | `GH_AT_ONCE` 2 for the daemon |
| `INTERACTIVE_LANES` | 2 per host | |
| `READ_PATIENCE` (`review/run.rs`) | 45 s | `GH_PATIENCE` 2 min, kept for writes |

  `FAST` (30 s), `SLOW` (120 s), `CHECKS_EXPECTED_MS`, `CARRY_MERGEABLE_MS`, `ROUND` (tiers only), `DEDUPE` and `BACKOFF_MAX` stay.

  The GitHub probes:
  - repository: `gh api --include --method GET -H 'If-None-Match: <etag>' 'repos/{o}/{r}/pulls?state=all&sort=updated&direction=desc&per_page=50'`;
  - checks: `repos/{o}/{r}/commits/{sha}/check-suites?per_page=100` and `repos/{o}/{r}/commits/{sha}/status`, both conditional.

  ETags are kept in memory per URL. The GitLab probes are phase 28's; this phase gives them the scheduler, the budget and the `ApiAnswer` they return.
- Policy input: the per-turn brief's input (`ensemblr-policy`'s `brief`) gains `forge: Option<Forge>`, which the daemon fills from the Workspace's Project. The GitHub text is unchanged; phase 28 adds GitLab's.
- Signals:
  - the watcher's base-ref moves go to `review::base_moved(project, base)`;
  - Harness tool calls and terminal lines are matched by a real argv parse (`gh [global flags] pr <verb>`, `gh api … pulls…` with a write method, and MCP tool names containing pull or merge request plus create, merge, edit or ready), and they poke on the tool result;
  - `AppVisibility` is kept per connection.

### Client and app

- Client: `set_checks_want`, `app_visibility`, and `subscribe_checks(workspace, want)`.
- App (state only, no new views):
  - the Checks feed's `want` follows whether the Checks tab or the review surface is visible;
  - `AppVisibility` is sent on window activation and deactivation and on a Workspace switch;
  - every new variant gets an arm that renders as its GitHub twin does today. Phase 28's UI package words them, so each arm carries a `shortcut:` marker.

### Fakes for phase 28

- `tests/support/fake-glab`:
  - the state-folder contract of `fake-gh`;
  - it logs each call's arguments to `glab/log` and the variables of ADR 0240 that are set (names only) to `glab/env`;
  - it answers `version`, `auth status --all --output json` from `auth-status.json`, and `api` from `api/<METHOD>/<path with / as _>.json` with an optional `.status` and `.headers`;
  - anything else goes to `glab/more`.
- `Fixture::write_glab` and `Config.glab` in `tests/support/mod.rs`.
- `fake-gh` answers `api --include` with `.status`, `.etag` and `If-None-Match` handling for the probes.

## Latency sources and their fixes

| # | Source (inventory §3.4) | Fix here |
| --- | --- | --- |
| 1 | Polling only; an idle PR waits for 120 s | Repository probe every 15 s, free when nothing changed |
| 2 | No timer without a remote-tracking ref | The repository probe matches pull requests by head branch for every live Workspace |
| 3 | No refresh at daemon start | Staggered refresh at start, and of stale Workspaces on a new connection |
| 4 | Two `gh` for the daemon, held through a whole refresh | Four background and two interactive lanes per host, held per call; calls after `pr view` in parallel |
| 5 | A stalled `gh` holds a permit 2 min | 45 s for reads |
| 6 | Failure backoff to 10 min | Kept; a failure in the shown Workspace still answers Refresh at once (interactive lane) |
| 7 | Narrow command sniffing; poke before the command ends | Argv parse, API and MCP forms, poke on the result; the repository probe catches the rest |
| 8 | A moving base triggers nothing | `base_moved` from the watcher and from merges the probe sees, with extras |
| 9 | Threads of hidden Workspaces refresh only on count changes | Kept for hidden Workspaces; the shown one is probed every 5 s and its threads read while Checks or review shows |
| 10 | No ETags or batching | Conditional probes; batching stays a follow-up |
| 11 | The shown Workspace's Checks feed always fetches threads and deployments | `ChecksWant`: the band gets the snapshot, threads and deployments only while their views show |

The user's (d), a push after failed CI, is the `awaiting_head` state with `AFTER_PUSH_OPEN`. Their (c), the base moving, is #8.

## Work

One package, alone (`.context/gitlab/work-packages.md`, package 1, in the planning Workspace), then the shared gates. Phase 28 starts from its commit.

## Done when

- **Core tests:** `classify` over github.com, gitlab.com, a signed-in self-managed host, an unknown host, each setting value, and the `evilgithub.com` and `github.com.evil` refusals; every URL builder and parser, nested groups and `work_items` included; `pill` and `tier` with `awaiting_head`; serde round trips of every new type and of the events written before this phase (byte-for-byte fixtures).
- **Protocol tests:** round trips for every new request, answer and variant; an old `SubscribeChecks` without `want` reads as wanting everything; `AppFocused` reads as `AppVisibility`.
- **Daemon tests**, with the fake `gh` and paused tokio time:
  - each row of ADR 0241's target table, from the fake's change to the hub's update, with deadlines asserted;
  - the repository probe's 304 costs no refresh, and a 200 refreshes only the changed Workspaces;
  - the budget stretches intervals and `RATE_FLOOR` pauses them;
  - the start stagger and the reconnect refresh;
  - lanes: a hung background call doesn't delay an interactive refresh;
  - `ChecksWant`: no thread or deployment calls while unwanted;
  - the forge environment: a login-shell `GITLAB_TOKEN` reaches the fake `glab` and the fake `gh` sees `GH_TOKEN`, and neither value appears in logs or diagnostics;
  - the migration from a store with `repo_github` rows;
  - every existing review, close-out, Backlog and create-from test still passes unchanged.
- **App tests:** the Checks feed's `want` follows the visible tab; `AppVisibility` on activation and switch.
- **Shared gates:** `just check` on macOS and on Linux (`just linux-check`), `just bench` within every budget, and `just ensemblr-test-live-gh`. The live test was planned to assert that a check finishing shows within 15 seconds, but `tests/review_live_gh.rs` has no such assertion yet; that deadline test is open.
- **By hand:** on a real repository, a CI run finishing and a merge on github.com show within the target table's times with the app in front.

## Deviations from this plan

Logged in `ASSUMPTIONS.md` (2026-12-11):

- `git.forge` is `PersonalSetting::Forge`, and the committed layer wins over the personal one. ADR 0239 now says so.
- The `gh repo view` fallback for a checkout with no forge URL stays.
- Probes cover GitHub only; GitLab's probe is a `shortcut:` for phase 28.
- Reads give up after 45 s (`READ_PATIENCE`); writes keep 2 minutes.
- `ForgeCli`, `ApiAnswer::not_modified` and `retry_after`, and `Hosts::accounts` were dropped as unused.
- Latency tests: the schedule, lane, budget, signal and probe-plan tests run on paused time; the end-to-end rows of ADR 0241's table (fake `gh` timeline to hub update) are covered by the unit tests of each stage, not by a daemon-level test. `just ensemblr-test-live-gh` runs the same flows against github.com but asserts no deadline.

## Risks

- **`gh api` and 304.** If `gh` exits non-zero on a 304, the probe reads the status from `--include` output instead. The live test pins which one happens.
- **GitHub's secondary rate limits** count requests per minute, 304s included. `GITHUB_PROBES_PER_MIN` keeps the daemon under them; the live test logs the headers.
- **Mergeability after a base move** is computed lazily by the forge, so the target depends on the forge. The extras cover 30 seconds; the tier covers the rest.
- **The migration blocks rollback** across this phase's daemon. Note it in the release notes.
- **The size of the package.** It touches the monitor, the store and the protocol at once. The builder runs each crate's tests as it goes and `just check` only at the end (one heavy build at a time).

## Test strategy

Paused tokio time for every schedule assertion, never real sleeps. The fake `gh` gains a scripted timeline (state files swapped at given instants) so one test plays "CI finishes at t=40 s" and asserts the hub's update by t=52 s. Wire fixtures written before the change are compared byte for byte after it. The live test against a real GitHub repository stays the one place real timing is checked.
