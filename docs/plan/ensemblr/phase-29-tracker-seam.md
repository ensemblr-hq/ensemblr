# Phase 29: The Tracker seam, and the Issues view

- Linear: [PS-422](https://linear.app/soldunov-dev/issue/PS-422), a sub-issue of [TSC-312](https://linear.app/theswisscheese/issue/TSC-312)
- Depends on: [phase 14](phase-14-integrations.md), [phase 24](phase-24-languages.md), [phase 26](phase-26-linear-work-on-issue.md), [phase 27](phase-27-forge-seam-and-pr-latency.md), [phase 28](phase-28-gitlab.md)
- ADRs: 0253, with 0104, 0108, 0111, 0113, 0121, 0125, 0148, 0191, 0212, 0238, 0239
- Crates: `ensemblr-core`, `ensemblr-protocol`, `ensemblr-client`, `ensemblr-daemon`, `ensemblr-control`, `ensemblr-policy` (tests only), `ensemblr-cli`, `ensemblr-app`, `ensemblr-ui` (strings only)

## Goal

Linear is the only Tracker account Ensemblr has, and it runs through every layer as its own path: about 12k lines without tests across `ensemblr-linear`, the daemon, the protocol, the client, the CLI and the app. Only two of its seams are traits, and one of those (the control port's `Backend`) speaks Linear's words. Phase 30 adds Kaneo at the same depth. Copying Linear's path would double the code and every later fix.

This phase extracts the seam first (ADR 0253), then moves Linear onto it with no change in behaviour:

1. One daemon seam for what a Tracker account has and a forge doesn't: accounts and their credentials, the cache and its sync, issue reads and search, metadata, comments, create and update, close-out, the agent directive and the Setup check.
2. Linear implements it. Every consumer (the Backlog, create-from, the control tools, close-out, the directive, Setup) calls the seam, not Linear.
3. The Linear view becomes the Issues view, filtered by account, with a new entry point and title in all eleven languages.

Kaneo is not in this phase. After it lands, `Tracker::Kaneo` and the rest of phase 30 are an implementation and a set of enum variants, with nothing left to extract.

## Decisions

The user decided these on 2026-12-20, in the grilling session that produced ADR 0253 and 0254:

1. Kaneo comes at full parity with Linear, in two phases. This one is the seam.
2. Linear's behaviour doesn't change. Its fake server and the tests built on it guard the move.
3. The Linear view becomes the Issues view, filtered by account the way the Board's toolbar filters by source. A filter a tracker can't serve is hidden for its accounts.
4. The seam speaks Ensemblr's words: an issue's state is one of core's issue states (ADR 0148), the team or Kaneo project that numbers an issue is its container, and the Linear or Kaneo organization is its owner.
5. The `ensemblr_linear_*` tools keep their names (ADR 0111). Their guardrails move into the seam's callers so Kaneo's tools reuse them.
6. GitHub and GitLab issues stay outside the seam (ADR 0239). They keep coming through `gh` and `glab`.

Decided without the user (log them in `ASSUMPTIONS.md`):

- The trait is `TrackerAccounts`, with a `TrackerRegistry` that dispatches by account, in a new `ensemblr-daemon` module `integrations/tracker.rs`. `Tracker` is taken by core's enum, the glossary's Tracker is the concept, and `IssueTracker` is a glossary _Avoid_ word.
- Linear's wire tags don't change. The Rust names do, and every new field is `#[serde(default)]`.
- Linear's sign-in, relay and Work on issue script stay Linear's. The seam lists accounts and reaches their data; each tracker's connect flow differs too much to share.
- `TrackerIssue`'s Linear-only fields (`team`, `project_name`, `priority`, `state_name`, `organization_name`) are renamed to the seam's words and keep their serialized form for Linear.

## Contract

Frozen once this phase lands. Phase 30 adds variants and an implementation, and no new seam method.

### Core (`ensemblr-core`)

- `integrations`:
  - `TrackerAccountRef`: one value naming a Tracker account of either tracker, `Linear(LinearAccountId)` for now. It is what the seam's callers pass instead of a Linear account id.
  - `IssueContainer { id, key, name }` for a Linear team (and later a Kaneo project) and `IssueOwner { id, name }` for a Linear organization (and later a Kaneo organization). `TrackerIssue` carries `container` in place of `team` and `owner` in place of `organization_name`, and keeps `project_name`: a Linear project is not the team that numbers issues, and dropping it would change the frozen fixtures.
  - `IssueState` keeps its variants. `of_linear` stays Linear's mapping; the mapping function becomes part of each implementation, not core.
  - `Priority` on `TrackerIssue` stays on Linear's 0 to 4 scale (0 none, 1 urgent, 2 high, 3 medium, 4 low). Phase 30 maps Kaneo's enum onto it.
  - `IssueCapabilities { label_filter, assignee_filter, search, create, update_state, … }`, each a bool the implementation fills. The Issues view hides a control whose capability is off. Linear sets every one.
- `workspace`: `Tracker::Linear` is unchanged. No new variant here.
- `config`: no change. `[linear] teams` still takes Linear's issues.

### Daemon (`ensemblr-daemon`)

- `integrations/tracker.rs`, the trait and its registry:
  - `accounts(shared) -> Vec<AccountInfo>` and `account_for(shared, issue) -> Option<TrackerAccountRef>`, which refuses ambiguity as `linear/reads.rs` does today.
  - `refresh(shared, scope, force)`, `freshness`, and the cache's scopes.
  - `issues(shared, filter) -> Merged { rows, notices }`, `issue(shared, account, id_or_key)`, `search`, `metadata`, `comments`, and `asset` (image fetch with the account's credential).
  - `comment`, `create` and `update`, each answering `ok`, `not-connected`, `not-found`, `refused` or `failed`, as the control ops do today.
  - `close_out(shared, issue) -> CloseOut`, the implementation of `LinkedIssueCloser`.
  - `directive(shared, workspace) -> Option<String>`, built from the cache and never the network.
  - `check(shared) -> Vec<CheckProblem>`, the Setup check.
  - `capabilities() -> IssueCapabilities`.
  - A registry holds the implementations by tracker and dispatches by `TrackerAccountRef` or `Tracker`. It is the one place that knows which trackers exist.
- Linear's implementation in `integrations/linear/` wraps the modules that exist: `accounts`, `tokens`, `call`, `cache`, `sync`, `reads`, `comments`, `assets`, `close_out`, `directive`. Its frozen surface (`linear.rs:12-20`) becomes the implementation's methods.
- The control port's `Backend` trait in `control/ops/workspace/linear.rs` is replaced by the seam. The ops keep Linear's names and their module moves to `control/ops/workspace/trackers/`, with the shared rules once:
  - `list_issues` merges every account; the other ops resolve the account from the issue and refuse ambiguity;
  - `create_issue` needs a prior list by the same caller (`Port.listed`), a known container, a matching account and a backlog, triage or unstarted state;
  - `update_issue` refuses completed, canceled and any state the implementation can't classify (fail closed).
- Consumers call the registry:
  - `trackers.rs`'s `refresh` and `trackers/backlog.rs`'s `compute` (its `linear::backlog` call);
  - `trackers/seed.rs`'s `linear_source` and `link()`;
  - `workspaces/create.rs`'s `SourceRequest::LinearIssue` arm;
  - `sessions/modes.rs`'s directive;
  - `setup/checks.rs`'s `CheckId::Linear`.
- Close-out: `review/merge.rs`'s `closer()` dispatches by tracker through the registry. A `Tracker::Other` issue no longer reaches Linear's closer by falling through the if-chain; it gets a no-op closer, written down as the rule. Linear's closer ignores what isn't a Linear issue, so behaviour is the same.

### Protocol (`ensemblr-protocol`)

- The read and edit requests and answers become tracker-neutral in Rust and keep their wire tags: `LinearIssues`, `LinearIssuesCached`, `LinearSearch`, `LinearIssue`, `LinearMetadata`, `LinearUpdateIssue` and `LinearAsset`. Each gains `account: Option<TrackerAccountRef>` with `#[serde(default)]`, where `None` means every account (reads) or the one Linear account (the rest).
- Sign-in, relay, callback and script requests stay Linear's and keep their names.
- `IntegrationsUpdate::LinearChanged` keeps its tag. The info types lose the `Linear` prefix where they are neutral (`IssueDetail`, `IssueComment`, `IssueMetadata`, `IssueState`), with `#[serde(rename)]` keeping the wire as it was.
- `TrackerSource`, `SourceFreshness` and `SourceProblem` keep their shapes. `IssueCapabilities` rides on the account info.
- `PROTOCOL_VERSION` goes up by one.

### Client and CLI

- `ensemblr-client`'s `integrations/linear.rs` splits: the issue reads and edits move to `integrations/issues.rs`; sign-in and relay stay in `linear.rs` and `relay.rs`.
- `ensemblr-cli`'s `integrations/linear.rs` keeps `open`, `set-up-script`, `connect`, `accounts` and `disconnect`. `integrations/issues.rs` already prints the Backlog across sources and needs no change.

### App (`ensemblr-app`, `ensemblr-ui`)

- `View::Linear` becomes `View::Issues`. The module `src/ui/integrations/linear/` splits into `src/ui/integrations/issues/` (the browser, detail, pickers, strip, account filter) and `src/ui/integrations/linear/` (settings and the Work on issue script). The same split holds for `src/model/linear.rs`, `src/state/linear.rs` and `src/state/linear/refresh.rs`.
- The account filter is a segmented control in the Issues view's strip, built like the Board toolbar's source facets. With one account it is hidden. Controls the account's `IssueCapabilities` turn off are hidden for that account's rows.
- ADR 0238's refresh keeps its rules: the app asks on window activation, on entry to the Issues view or the Board, and every 60 s while either is visible; the daemon decides whether a 5-minute-old full sync is due. The visibility test follows the new view's name.
- The entry point and the title change. In the sidebar and the command palette the view reads "Issues", not "Linear". The command's id and shortcut keep their place in `command::TABLES`. Every message that names the view moves to the catalogue in all eleven languages (ADR 0212), and `catalogue_tests` pass.
- Linear's icon stays on Linear's accounts and rows. The view itself uses a neutral icon. If none in `crates/ensemblr-ui/assets/icons/` fits, the builder adds one under the licence rules the other icons follow.

## As built

- The seam is `TrackerAccounts` and `TrackerRegistry`. Control reads that need the raw workflow state id and `truncated` get them from daemon-internal wrappers (`ReadDepth::{Lookup,Detail}`), so the protocol and core wire forms stay as they were. The trait keeps its 17 contract methods.
- `PROTOCOL_VERSION` went from 76 to 77 for the seam and to 78 for the Issues view, which made `IssueMetadata` neutral in Rust (`containers`, `StateChoice`, `NamedChoice`) with Linear's wire bytes pinned by `issue_metadata_keeps_its_linear_wire_bytes`. `IssueAccountId` and `ContainerId` were type aliases of Linear's ids at the end of this phase; phase 30 replaced them (see its "As built").
- The Issues view's account filter is the house `segmented` control. It is hidden with one account, narrows with two and keeps its layout slot. "Remembered per Environment" is one layout slot for this machine's Environment.
- `LinearScope`, `LinearProblem` and the other Linear-named types the seam shares were renamed in phase 30's Step 0 (`IssueScope`, `TrackerProblem`, `TrackerFilter`, `TrackerAccountState`).

## What each part does

### Seam and Linear's move (daemon)

- Move code by wrapping first. Each Linear module keeps its file and tests; the implementation struct calls them. Only call sites outside `integrations/linear/` change.
- Linear's tokens, cache tables (`linear_accounts`, `linear_metadata`, `linear_issues`, `tracker_sources`), keyring key names and relay stay. No migration.
- `directive.rs`'s text is unchanged. It moves behind `directive()` and the Workspace's `Tracker` picks the implementation. GitHub and GitLab issues still get none.
- `check()` returns the same warning as before and never blocks Setup.
- The `IssueState` mapping and `completed_state` ("Done", else first by position) move into Linear's implementation and out of core's shared helpers, because Kaneo's rules differ.

### Control tools

- Tool names, argument structs (`ensemblr-control/src/args/workspace.rs:255-345`), the playbook text (`playbook/linear_writes.md`) and the policy entries (`PLAN_BLOCKED`, the depth-2 allow-list in `ensemblr-policy/src/control.rs`) don't change in this phase.
- The ops' guardrails are tested against the seam through a double that implements the trait, so phase 30's Kaneo tools inherit the tests. `control/ops/workspace/linear/double.rs` becomes the seam's double.

### The Issues view (app)

- The browser lists the issues of every account by default. The filter narrows to one account and is remembered per Environment.
- A row shows its account's mark (Linear's icon today). The detail pane, the pickers and the editor take their fields from the implementation's metadata (containers, states, labels, people), not from Linear's types.
- A narrowed result after a failure keeps its notice, as the Linear view does now.

## Work

Three packages, in order. The seam has to exist before the consumers can move, and the app follows the protocol.

1. **Seam and Linear's implementation** (core, daemon). Define the trait, the registry and `IssueCapabilities`; wrap Linear; move `closer()`, the directive and the Setup check behind it. Linear's own tests run unchanged against the wrapper.
2. **Consumers, control port, protocol, client and CLI.** Point the Backlog, seed, create-from, the control ops, `sessions/modes.rs` and `setup/checks.rs` at the registry; make the requests neutral in Rust; split the client's module; keep every wire tag. Runs after package 1.
3. **The Issues view** (app, strings). Rename and split the modules, add the account filter and the capability-driven controls, replace the entry point and title in all eleven languages, update the snapshots.

Then, once, from the root Session: `just check` on macOS and on Linux (`just linux-check`), `just bench`, `just ui-snapshots`, and a council review over the whole diff. Builders run only the targeted tests of the crates they changed (the repository's rule). The compute queue holds six unfinished jobs per tree, so a builder re-queues and waits when it is full.

## Done when

- **No behaviour change, proved by the old tests.** Every test that runs on `FakeLinear` passes without edits to its assertions: `apps/ensemblr/crates/ensemblr-daemon/tests/it/integrations_linear.rs`, `tests/it/across.rs`, `tests/integrations_*.rs`, the module tests under `src/integrations/linear/` (audit, paging, relay, work on issue), and the bench's Linear scenario. A test may change its call path, never its expected values. Check the state of `a_graphql_error_on_delta_page_two_preserves_the_cache_and_watermark` (it failed at `integrations/linear/tests/audit.rs:304` during phase 28) before starting, so a failure that existed first isn't blamed on the move.
- **Wire compatibility.** Fixtures of every Linear request, answer and update, written before this phase, decode and re-encode byte for byte. An old client without `account` reads as before. The synced events of a Workspace made from a Linear issue are unchanged.
- **Seam tests.** One suite runs against the trait, parameterized by implementation, and today has Linear's. It covers account resolution with ambiguity refused, a failed refresh narrowing with a notice, the cache's 5-minute rule, comment paging, create's backlog-only rule, update's fail-closed state, the directive reading the cache without the network, and close-out leaving a completed or canceled issue alone.
- **Control tests.** `ensemblr-control`'s `policy_matrix.rs` and `ensemblr-policy/tests/{control,brief,connectors}.rs` pass unchanged. The ops' guardrails have their own tests on the double: list before create, no write to a completed or canceled state, `status` values, one account per call.
- **Close-out.** A Linear, a GitHub, a GitLab and a `Tracker::Other` issue each reach their closer, and the `Other` one reaches the no-op.
- **App tests.** `#[gpui::test]`s for the account filter (hidden with one account, narrowing with two, kept per Environment), for a capability turning a control off, and for ADR 0238's refresh still firing on the Issues view. Catalogue tests in all eleven languages for the new title and entry point.
- **Snapshots.** `just ui-snapshots` renders the Issues view with one account and with two (the second a stand-in implementation in the scene), light and dark, at the usual sizes, with Linux and macOS chrome. The design pass (`design-taste-frontend`) finds nothing left to fix.
- **Shared gates.** `just check` on macOS and Linux, `just bench` within every budget, and `just boundaries`.

## Out of scope

- Kaneo itself: its client crate, its implementation, its enum variants, its tools, its settings, its icon and its Setup check are phase 30.
- A second Tracker account in the Issues view's data. Only Linear exists until phase 30, so the filter is built and tested on a stand-in.
- Linear's "Work on issue" script (ADR 0229). It stays Linear's and keeps its own module, command and strings. Kaneo has no counterpart: nothing in Kaneo's API or app launches a coding tool, so there is no hook to build on.
- GitHub and GitLab issues. They stay outside the seam (ADR 0239).
- Changes to Linear's sign-in, relay, cache layout, keyring names or the `ensemblr_linear_*` tools.
- New `Tracker`, `IssueSource`, `TrackerKey` or `AttachmentKind` variants.

## Risks

- **The size of the move.** Linear's path is about 12k lines without tests. Wrapping before moving keeps each step reviewable, and the old tests catch drift. A package that can't stay green stops and says why.
- **`TrackerIssue` carries Linear's shapes.** Its optional fields and the 0 to 4 priority scale are Linear's. The seam keeps the scale and renames the fields, so phase 30 maps onto them. If a Kaneo mapping later needs a field that doesn't fit, that is a phase 30 contract change and an ADR amendment, not a quiet extra field.
- **Names collide.** `Tracker` is core's enum, the glossary's concept and a module. The trait gets its own name, and the builder checks `just boundaries` and the glossary's _Avoid_ words (no "Linear view", no "Issue source" in prose or identifiers).
- **The Issues view hides what one account can't do.** A filter hidden for the wrong reason would look like a bug in Linear's view. The capability bools have a test per control.
- **Rollback.** No local table or synced event changes, so a daemon can roll back across this phase. Note it in the release notes anyway, because the protocol version moves.

## Test strategy

`FakeLinear` is the guard. The daemon's integration tests run the real code against the in-process server, so a regression in OAuth, paging or the cache shows in an unchanged assertion. The seam suite is written once against the trait and gets a second implementation in phase 30 for free. Wire fixtures written before the change are compared byte for byte after it. The app gets view-model tests with `#[gpui::test]` and snapshot scenes for each state of the filter.
