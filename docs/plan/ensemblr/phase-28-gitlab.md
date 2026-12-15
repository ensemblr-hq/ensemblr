# Phase 28: GitLab, at parity with GitHub

- Linear: [TSC-421](https://linear.app/theswisscheese/issue/TSC-421), a sub-issue of [TSC-312](https://linear.app/theswisscheese/issue/TSC-312)
- Depends on: [phase 27](phase-27-forge-seam-and-pr-latency.md), [phase 19](phase-19-environments-and-the-fleet.md), [phase 20](phase-20-install-and-sign-in.md), [phase 24](phase-24-languages.md)
- ADRs: 0242 and 0244, with 0239, 0240, 0241, 0121, 0191, 0199, 0212
- Crates: `ensemblr-daemon`, `ensemblr-core` (prompts only), `ensemblr-cli`, `ensemblr-policy`, `ensemblr-control`, `ensemblr-app`, `ensemblr-ui`
- glab reference: `glab-mapping.md` (glab 1.138) and `glab.md` (glab 1.133) in the planning Workspace's `.context/gitlab/`

## Goal

Everything Ensemblr does with GitHub works with GitLab, on gitlab.com and on self-managed hosts:

- open a GitLab project, by clone or Quick start;
- the pull request monitor with phase 27's latency, the Checks tab with pipelines, review threads and deployments;
- merge with the project's method and a squash toggle, then the close-out;
- Create, Update and Fix pull request through an agent, Mark ready, and base retargeting;
- the Board's Backlog of GitLab issues, and Create from merge requests and issues;
- attached links, avatars, the branch prefix, Setup's install and sign-in rows, and the Fleet's Copy sign-in;
- the policy gate for `glab`, and the text agents read.

Each forge's words show on screen: merge request and MR on GitLab.

## Decisions

The user decided these on 2026-12-11 in Workspace `assessing-gitlab-glab`:

1. Full parity, on gitlab.com and on self-managed hosts.
2. Sign-in is `glab auth login` for each host, in a Dock terminal or as a command to copy. Ensemblr never handles a token, except in the Fleet copy.
3. A host is GitLab when `glab` is signed in to it, or when the Project's `git.forge` setting says so. Ensemblr sends no request to find out.
4. Wording comes from a Fluent `$forge` select.
5. Merging uses the project's merge method plus a squash toggle, and always sends `--auto-merge=false` semantics, as on GitHub today.
6. Install is Homebrew first. The release archive goes in only with a Team ID the builder verified from a real downloaded release; otherwise the row offers a link.
7. The Fleet's Copy sign-in includes `glab`, with the token in memory only, never logged or stored. The environment-token case is handled.
8. The Backlog uses GitHub's rule.
9. Capability detection, with an explicit unknown state for what a self-managed tier or version lacks.
10. The live test is `just ensemblr-test-live-glab` against a scratch project named by `ENSEMBLR_LIVE_GLAB_REPO`. The user's `glab` is signed in as `psoldunov` on gitlab.com through `GITLAB_TOKEN`, and git over SSH works.

Decided without the user (logged in `ASSUMPTIONS.md`):

- the daemon uses `glab api` REST for reads and writes;
- the glab Setup rows show only when `glab` is installed or a Project is on GitLab;
- threads are resolvable discussions only;
- avatars are fetched without credentials (ADR 0246 later moved Project and group avatars through `glab`);
- the GitLab logo comes from Simple Icons (CC0) with a trademark note.

## Contract

Phase 27's, unchanged. No package of this phase adds a core, protocol or event type; one that needs to stops and asks.

## What each part does

### Review (daemon)

- **Repository.** Read `projects/<url-encoded path>` once, then key on its numeric `id`. Cache `path_with_namespace`, `web_url`, `merge_method`, `squash_option`, `only_allow_merge_if_pipeline_succeeds`, `issues_enabled` and `merge_trains_enabled` in `forge_repo`.
- **Capabilities.** Ask `GET /version` (through `glab api`) per host once a day. An endpoint that answers 403 or 404 marks its capability `Unsupported`, and one never asked stays `Unknown`.
- **The merge request for a branch.** `GET projects/:id/merge_requests?source_branch=<b>&state=all&order_by=updated_at&sort=desc`, keeping those whose `source_project_id` is the project's (a fork's merge request isn't ours), and the newest whose `sha` is in the branch's history, as GitHub's rule does. Then `GET projects/:id/merge_requests/:iid` for the snapshot.
- **Field map:**
  - `iid` → number, `web_url` → url, `source_branch` → head, `target_branch` → base;
  - `state` and `draft` → `PrState`, with `merged_at` for Merged;
  - `sha` → the snapshot's head;
  - `detailed_merge_status` → `MergeStateStatus` and `merge_detail` (ADR 0242's table), falling back to `merge_status`;
  - `has_conflicts` → `Mergeable`, only once the status is settled;
  - `user_notes_count` → the comments count;
  - approvals → `approvals` and `ReviewDecision`, where the capability allows.
- **Checks.** The MR's `head_pipeline`:
  - `GET projects/:pid/pipelines/:id/jobs?per_page=100` and `/bridges`, with the pipeline's own project id, which may be the source project's;
  - plus `GET projects/:id/repository/commits/:sha/statuses` for external CI;
  - `status` → `CheckState`: success → Pass; failed → Fail, or Warning when `allow_failure`; running, pending, created, preparing, waiting_for_resource and scheduled → Pending; manual → Manual; canceled and canceling → Cancelled; skipped → Skipped;
  - `stage` → the check's group, and `web_url` → its link.
- **Threads.** `GET projects/:id/merge_requests/:iid/discussions?per_page=100`, paginated:
  - keep discussions with a resolvable note and drop system notes;
  - `position.new_path` or `old_path` → path; `new_line` → line on the new side, otherwise `old_line` on the old side, made 0-based;
  - resolved when every resolvable note is;
  - outdated when `position.head_sha` isn't the MR's `diff_refs.head_sha`;
  - the URL is `<web_url>#note_<id>` and the author is `author.username`.
- **Deployments.** `GET projects/:id/deployments?order_by=id&sort=desc&status=success&per_page=50`, the first whose `sha` is the head, then `GET projects/:id/environments/:env` for `external_url`. Fetched only while the Checks tab shows (phase 27's `ChecksWant`).
- **Probes** (phase 27's scheduler and budget):
  - repository: `GET projects/:id/merge_requests?state=all&order_by=updated_at&sort=desc&updated_after=<last − 60 s>&per_page=50`;
  - checks and shown: `GET projects/:id/merge_requests/:iid` (head pipeline status, `detailed_merge_status`, `sha`, `updated_at`);
  - read `RateLimit-Remaining` and `Retry-After`.
- **Merge.**
  - `PUT projects/:id/merge_requests/:iid/merge` with `sha` (the previewed head), `squash` (the toggle) and `auto_merge=false`, or `merge_when_pipeline_succeeds=false` when the server lacks `auto_merge`. `should_remove_source_branch` is never set; Ensemblr never deletes the remote branch.
  - Answers: 405 not mergeable, 409 the head moved, 422 conflicts, 401 and 403 permissions. A merge request still open after a success with merge trains on is `Queued`.
  - `MergeMethod::Rebase` is refused on GitLab. The preview carries `merge_policy` and `override_available: false`.
- **Mark ready:** `PUT …/merge_requests/:iid` with `title` minus its `Draft:` prefix, or with `draft=false` where the server takes it (capability).
- **Retarget:** `PUT …/merge_requests/:iid` with `target_branch`.
- **Close-out:** a GitLab `LinkedIssueCloser`. `GET projects/:id/issues/:iid` with state `closed` means done; otherwise `PUT … state_event=close`. The issue URL is parsed by core's `parse_issue_url`.
- **Agent prompts** (`ensemblr-core`'s `review/prompts.rs`, GitLab variants):
  - Create MR: `glab mr create --source-branch <b> --target-branch <base> --title … --description … --yes [--draft] -R <web_url>`.
  - Update MR: `glab mr update <iid> --title … --description … --yes`, finding the iid with `glab mr list --source-branch <b> -R … --output json`.
  - Fix errors: `glab ci get --merge-request <iid> --with-job-details --output json`, then `glab ci trace <job>`.
  - Resolve conflicts: as on GitHub (rebase and `--force-with-lease`).
- **Command sniffing:** `glab mr create|merge|accept|update|close|reopen|note|approve|rebase`, `glab api` writes on `merge_requests`, and MCP tool names with "merge request".
- **`just ensemblr-test-live-glab`**, in the justfile, AGENTS.md's command table and `.ensemblr/settings.toml`'s run scripts. Against `ENSEMBLR_LIVE_GLAB_REPO` (`host/path`; gitlab.com when no host), it runs `review_live_glab.rs`:
  1. clone;
  2. create a Workspace and commit;
  3. push;
  4. `glab mr create`;
  5. refresh and preview;
  6. squash-merge with `auto_merge=false`;
  7. delete the branch with `git push origin --delete`;
  8. assert that the base fast-forwarded.

  It also asserts that a pipeline's status shows within 15 seconds of GitLab reporting it, when the scratch project has CI.

### Everything else (daemon, CLI)

- **`glab` basics:**
  - Clone: `glab repo clone <host>/<path> <dest> -- --progress` with `GITLAB_HOST`, refusing a leading `-`.
  - Create from: merge requests via `GET projects/:id/merge_requests` (`state`, `search`, `order_by=updated_at`, and `iids[]=<n>` when the search is a number) and issues via `GET projects/:id/issues` (the same).
  - `GET user` for the username, cached per host.
- **Backlog:** `GET projects/:id/issues?state=opened&assignee_id=None&order_by=updated_at&sort=desc&per_page=100`; labels are strings, author `username`. A project with issues off has no issues and no failure. Its rows go in `github_issues` with `forge = 'gitlab'`, sources keyed `gitlab:<project>` and dismissals keyed `gitlab:<host>/<path>`. Show upstream issues reads `forked_from_project`.
- **Setup:**
  - `glab version` checks `GlabInstalled` and the minimum version.
  - `glab auth status --all --output json` checks `GlabSignedIn`: hosts that matter are those of GitLab Projects. With no GitLab Project, a signed-in account on any host passes. A host signed in through the environment counts (ADR 0240). Each forge's pair is shown only when it is relevant (ADR 0244).
  - Fixes: on macOS `brew install glab` with Homebrew; the archive (`glab_<v>_darwin_<arch>.tar.gz`, `checksums.txt`, the pinned Team ID) only if verified, otherwise the link. Sign-in is one `Fix::SignIn { Program::Glab }` per signed-out host, with ways `Terminal` and the copy `glab auth login --hostname <host>`.
  - After a sign-in, when git has no global identity, set `user.name` from `name` and `user.email` from `commit_email` (else `public_email`, else nothing, with a note).
- **Copy sign-in:**
  - Export: the adopted `GITLAB_TOKEN` (or `GITLAB_ACCESS_TOKEN`, `OAUTH_TOKEN`) when its host matches; otherwise `glab config get token --host <host>`, and when that is empty (keyring) the token line of `glab auth status --hostname <host> --show-token`, parsed in memory. Verify each against the real `glab` and record which works.
  - Import: `glab auth login --hostname <host> --stdin`, the token on standard input.
  - Never log any of it.
- **Quick start:**
  - owners from `GET namespaces` and `GET groups?min_access_level=30&all_available=false`, blocked where `project_creation_level` is above the user's access;
  - repositories from `GET projects?membership=true&order_by=updated_at`;
  - publish with `POST projects` (`namespace_id`, `name`, `visibility=private`), then `git remote add origin` with `glab`'s `git_protocol` for the host, then `git push -u origin HEAD`.
- **Avatars (ADR 0246):** a Project shows its own picture, else its namespace's, else the tinted initial; owners show their own. `avatar_url` is fetched without credentials first; a Project's or group's picture that yields no image is then read with `glab api` from `GET projects/:id/avatar` and `GET groups/:id/avatar`, so private ones show; a user's picture only ever comes from `avatar_url` without credentials. A Project's cache file holds only its own picture; its namespace's is the owner file, cached and refreshed on its own, and never copied into the Project's. A definitive "none" removes that subject's cached file, a failure keeps it. A Project's avatar carries its forge's badge.
- **Branch prefix and diagnostics:** the GitLab username on GitLab Projects, redacted in the bundle as `<gitlab-login>`.
- **CLI:** `project add --clone` takes GitLab paths and URLs, `workspace create --mr N` is an alias of `--pr`, `issues` lists GitLab sources, and `review` words its failures for GitLab.

### Policy and agent text

- **`ensemblr-policy` Read only and Plan Mode:**
  - a `GLAB_READS` table: `mr view|list|diff`, `mr approvers`, `issue view|list`, `ci list|status|get|trace`, `repo view`, `release list|view`, `auth status` (refusing `-t` and `--show-token`), and `version`;
  - `glab api` as GET only, with `glab`'s own value-taking flags;
  - refused: `ci view` (an interactive view that can run, retry and cancel jobs), `mr checkout`, `variable *` and `config get token`.
- **AFK:**
  - refuses `mr merge`, `mr accept`, `mr approve`, `mr revoke`, `mr note`, `mr close`, `mr reopen`, and `mr update --auto-merge`;
  - refuses `glab api` on `…/merge_requests/<iid>/(merge|approve|unapprove|notes|discussions)` with a write method, and the GraphQL mutations `mergeRequestAccept`, `discussionToggleResolve` and `createNote`;
  - `merge_named` takes `mr`, `mrs`, `mergerequest(s)` and the pair merge plus request.
- **Fixtures:** rows for all of these in `tests/fixtures/plan-bash.tsv` and `afk-bash.tsv`.
- **Agent text:**
  - `brief/delivery.md` gets the GitLab commands, chosen by the Workspace's forge;
  - the playbook's `workspace.md` and `tools.md`, and the shipped skill's references, name `gitlab_issue` and `merge_request` links and the `glab` commands that read them.

### App (Claude)

- **Words:** every message in `locales/*/` that names GitHub or says pull request or PR takes `$forge` (`github`, `gitlab`, `other`), in all eleven languages. The catalogue tests pass.
- **Logo:** a GitLab logo in `crates/ensemblr-ui/assets/icons/gitlab.svg` (Simple Icons, CC0 1.0), with `LICENSE-SIMPLE-ICONS` noting the licence and GitLab's trademark, as `LICENSE-LOBE-ICONS` does for Claude and Codex. It is drawn wherever `IconName::Github` is drawn for a forge.
- **Checks tab:**
  - stages as groups;
  - Warning and Manual checks;
  - approvals, with unknown shown as unknown;
  - the previous run's checks dimmed while `pushed_head` waits;
  - "Open on GitLab".
- **Merge dialog:** the project's method named, a squash toggle per `SquashOption`, no override, and Queued for merge trains.
- **Projects:**
  - one "Open project" dialog taking a URL, `owner/name` or `host/group/sub/name`, offering `github.com` and the signed-in GitLab hosts (ADR 0244);
  - Quick start's one Owner select, grouped by host;
  - a `git.forge` row in the repository's settings.
- **Setup and onboarding:** the glab rows with a Run in terminal fix per host, each forge's rows shown only when relevant; one onboarding step, "Connect a forge", passed by either CLI (ADR 0244).
- **Copy sign-in:** a host field, the browser-sign-in expiry note and the environment-token note.
- **Board, composer and Create from:** the GitLab source, `gitlab_issue` and `merge_request` chips, and a "Merge requests" tab.
- **Snapshots and design:** GitLab scenes for each of these in `just ui-snapshots`, and the GPUI Kit design guides' pass.
- **Guide:** `docs/guide/ensemblr/` pages for GitLab: signing in, self-managed hosts and the setting, merge methods, what is unknown on older servers.

## Work

Four packages in parallel, each in its own child worktree cut from phase 27's commit. They are listed in `.context/gitlab/work-packages.md` in the planning Workspace:

- 2, GitLab review: Codex.
- 3, GitLab outside review: Codex.
- 4, policy and agent text: Claude.
- 5, all app and UI work: Claude.

Then:

1. Merge the four back.
2. Run `just check` on macOS and Linux.
3. Run both live tests.
4. Run `just bench` and `just ui-snapshots`.
5. Run a council review over the whole diff.

## Done when

- **Daemon tests** run on the fake `glab`, with paused time for the schedules:
  - every review scenario `review_pr.rs` and `review_closeout.rs` run on GitHub, on GitLab, with one parameterized fixture;
  - a self-managed host (`GITLAB_HOST=git.example.test`) with a nested group `a/b/c`;
  - an older server without `detailed_merge_status` or approvals, which shows unknown;
  - merge trains;
  - the environment token reaching `glab` and counting as signed in;
  - Copy sign-in, including no token in logs (a test greps the captured logs);
  - the Backlog with issues off;
  - Quick start into a group.
- **Policy tests:** every new fixture row, and the old ones unchanged.
- **App tests:** `#[gpui::test]`s for the merge dialog's squash rules, the Checks tab's unknown approvals and the forge select in a sample of messages; catalogue tests in all eleven languages.
- **Shared gates:** `just check` on macOS and Linux, `just bench`, `just ui-snapshots` with the new scenes, `just ensemblr-test-live-gh` and `just ensemblr-test-live-glab`.
- **By hand**, on gitlab.com with the user's account:
  - open a project;
  - an agent opens a merge request;
  - its pipeline shows within the targets;
  - merge with squash;
  - the issue closes;
  - Copy sign-in to another Environment.

## Risks

- **`glab` changes fast.** Several releases a week, so the daemon keeps to `glab api` and `auth status --output json`, and Setup names a minimum version.
- **Self-managed servers vary.** Unknown capabilities must read as unknown. Without a self-managed instance at hand, the fake covers the old-server shapes; a real one is a follow-up for user QA.
- **Copy sign-in for keyring-stored tokens.** If neither `glab config get token` nor `auth status --show-token` gives the stored token, export works only for environment and plaintext tokens, and the dialog says so. The builder records what the real `glab` does in `ASSUMPTIONS.md`.
- **The Team ID.** If the builder can't download and verify a release, Install on macOS without Homebrew is a link.
- **rate limits on gitlab.com.** The 120-per-minute budget is a guess at a safe share; the live test logs `RateLimit-*` so it can be tuned.
- **Conflicts between packages.** `review/prompts.rs` is package 2's alone; `tests/support/mod.rs` is touched by packages 2 and 3, each adding its own helpers at the end of the file; the app is package 5's alone.

## Test strategy

The fake `glab` answers `glab api` from files named after the method and path, so each test writes the REST objects it needs. Its objects start from shapes captured once from gitlab.com with the live account and committed as fixtures; `GITLAB_TOKEN` and anything personal are stripped before committing. A self-managed and an old-server variant are hand-edited copies. The policy gets table tests. The app gets snapshot scenes for every GitLab state. Real timing and real GitLab behaviour are checked by the live test and the by-hand pass.


## P2 implementation notes (2026-12-11)

The phase 27 `Repo` contract has no fields for `issues_enabled` or
`only_allow_merge_if_pipeline_succeeds`. P2 preserves that contract and reads
required-pipeline policy on demand rather than adding a core or protocol type.
REST pagination fails explicitly on a repeated page or after 100 pages.
The existing lane wrapper spans a fetch operation; several GitLab operations
make multiple sequential REST calls within that lane.

The ignored live test and its recipe are present; the P2 builder does not run
live writes. Integration owns the live test, shared gates and by-hand pass.


Public read-only fixtures cover draft status, jobs, bridges (empty), discussions
(non-resolvable), approvals, deployments and an environment. Missing transitions,
positional discussions and nonempty bridges are synthesized, with provenance in
`apps/ensemblr/crates/ensemblr-daemon/tests/fixtures/gitlab/README.md`.
P3's issue-source dispatch has now landed: `SourceRequest::Issue` produces
`Tracker::Gitlab`, which the existing close-out selector routes to the GitLab
closer. No additional Rust wiring is needed. P2 tests the closer's REST behavior
directly; the combined issue-source scenario remains for integration testing.

The shared GitLab review fixture is included locally by `tests/review_pr.rs`
and `tests/review_closeout.rs`, reusing their existing review helper. It is not
a global module in `tests/support/mod.rs`; that would load the same helper twice
and fail Clippy's duplicate-module check.

P2's core tests (522) and both crates' Clippy checks pass. The daemon's full
run had 1,539 passes and five failures; both P2 fixture failures pass after
correction. Two unrelated failures pass serially; Linear's existing
`a_graphql_error_on_delta_page_two_preserves_the_cache_and_watermark` still
fails at `integrations/linear/tests/audit.rs:304` and remains for integration.
P2's report records every queue job and its result.

## P3 implementation notes (2026-12-11)

The outside-review daemon and CLI paths now dispatch GitLab clone, issue sources, Backlog, Quick start, avatars, branch usernames, Setup and Fleet credential transfer through glab. The minimum is 1.122.0, pinned from its release notes. The observed authentication JSON is a hosts array; failed accounts are excluded.

macOS offers Homebrew or the installation page; no archive installer is enabled because a release binary’s signing Team ID was not independently verified. Real read-only token lookups were compared in memory. Live import was not attempted because the builder’s brief forbids sign-in changes. Explicit Check again handles git identity after a terminal sign-in; passive startup never writes identity.

Avatar caching lacks single-flight and retry backoff, recorded at its `shortcut:` marker. Lists retain the existing dialog bounds (1000 repositories/namespaces, 200 merge requests, 100 issues). P3’s targeted daemon and CLI nextest/clippy jobs are recorded in its `.context/gitlab/reports/p3.md`; full gates and live flows remain the integration step’s responsibility.

## P4 implementation notes (2026-12-11)

Policy and agent text for `glab`, and the Continue and branch notes. The choices are logged in `ASSUMPTIONS.md` (2026-12-11, phase 28, P4).

- **Deviations from the plan:**
  - `mr update --auto-merge` doesn't exist in glab 1.133; the AFK rule stays as a guard for a later release.
  - `glab api` on variables and token paths, and `glab ci get --with-variables`, are refused too; AFK also refuses `variable *`, `config get token` and `--show-token`.
  - `mr unapprove` and `mr delete` join AFK's list.
- **Added by the user (ADR 0243):** the per-turn brief tells a Session when Continue moved its Workspace onto a successor branch, and every turn the worktree's `HEAD` is on another branch than the Workspace's Owned branch. `BriefFacts` gains `continued` and `mismatch`; no core, protocol or event type changes.

## Council round 1 changes (2026-12-11)

The user added two requirements after the first council review of this branch. ADR 0244 records them.

- **Either `gh` or `glab` alone is enough.** A forge CLI counts only when a Project uses that forge, or when neither is set up. The daemon decides: `Check.relevant` and `SetupReport.forge_ready` in `ensemblr-core`, filled in `report_of`, read by the app and by `ensemblr setup`. Onboarding has one forge step, gated on Git and `forge_ready`, in place of the GitHub, GitLab or Both choice. The GitLab sign-in check needs a named host only for GitLab Projects.
- **One Open project flow.** One command and one dialog replace Open GitHub project and Open GitLab project. Quick start has one Owner select grouped by host, and "This computer only" when no host has owners. Onboarding, Create from and the Board carry no per-forge split. The daemon detects the forge from the address.
- **Unknown hosts clone with plain git.** An explicit URL whose host no forge claims, or whose CLI is missing or signed out, runs `git clone`. The Project has no forge until the user sets `git.forge`, whose repository Forge row is now always shown and reads both layers from the repository settings answer.
- **Forge hosts keep their port.** `project_key::authority_and_path` keeps `host:port` for `https://` origins; the Project key still drops it.
- **Agent environment.** The login shell's forge variables reach the daemon's own tools only, not an archive script or a queued job (ADR 0240).
- **Policy.** AFK and Read only refuse `glab api` on `pipeline_schedules`. AFK also refuses an MR write that reads its body from a file, a GraphQL call that does, `mergeRequestUpdate`, a `gh api` write to `pulls/<n>` with a `state` field or a file body, and `alias set` and `alias import` for both CLIs.
- **Notes.** The Continue note is spent when the turn reaches the Harness, not when it is composed. The forge a Workspace's brief speaks comes from its review remote.

These replace the deviations below that name the Open GitLab project dialog, the onboarding words for both forges and the hidden Forge row.

## Deviations from this plan (package 5, the app)

All logged in `ASSUMPTIONS.md` (2026-12-11, phase 28):

- Menu and palette labels, command reasons, control-call lines and every message read through a `const Msg` say "pull or merge request" instead of selecting on `$forge`.
- The Git forge row in the repository's settings is built but hidden: the protocol's `RepoKey` has no `Forge`, so the view can't read the setting.
- The Open GitLab project dialog clones through `https://host/path`; the daemon package routes it to `glab`.
- GitLab owners show their avatar, as GitHub's do, and Open project's GitLab rows show the repository's (ADR 0246). The picker rows have no forge badge: their dialog names the forge.
- A GitLab sign-in terminal rechecks Setup by polling `list_terminals`, since the protocol has no terminal-finished callback with the host.
- A Backlog with issues off shows no banner.


## Forge parity follow-up (2026-12-11)

ADR 0245 amends ADR 0244's relevance rule: a ready forge remains relevant beside Projects on the other forge. Diagnostics and Settings → Git show both forges; unused, unready forges are quiet, and onboarding folds only unready ones. Both installed checks provide executable, version and optional global git protocol facts. GitHub sign-in uses host accounts with token source, matching GitLab. Bundles include both forges' safe facts and redact their logins. Protocol 75 protects the new tagged fact from older peers.
