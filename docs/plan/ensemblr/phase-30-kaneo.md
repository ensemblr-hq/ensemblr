# Phase 30: Kaneo, at parity with Linear

- Linear: [PS-423](https://linear.app/soldunov-dev/issue/PS-423), a sub-issue of [TSC-312](https://linear.app/theswisscheese/issue/TSC-312)
- Depends on: [phase 29](phase-29-tracker-seam.md), [phase 19](phase-19-environments-and-the-fleet.md), [phase 20](phase-20-install-and-sign-in.md), [phase 24](phase-24-languages.md)
- ADRs: 0254 and 0253, with 0103, 0104, 0107, 0111, 0113, 0121, 0125, 0148, 0191, 0193, 0212, 0238
- Crates: new `ensemblr-oauth` and `ensemblr-kaneo` (both in `apps/ensemblr/crates/`), then `ensemblr-linear` (imports from the first), `ensemblr-core`, `ensemblr-protocol`, `ensemblr-client`, `ensemblr-daemon`, `ensemblr-control`, `ensemblr-policy`, `ensemblr-cli`, `ensemblr-app`, `ensemblr-ui`
- Kaneo reference: `usekaneo/kaneo` at `961b6695` (v2.53.0), its OpenAPI spec `apps/docs/openapi.json` and its docs in `apps/docs/`. Ensemblr's floor is v2.29.3.

## Goal

Everything Ensemblr does with Linear works with Kaneo, on Kaneo's cloud and on instances people host:

- connect a Kaneo account with an API key or a browser sign-in, on any Environment, and copy it to another;
- the Board's Backlog shows Kaneo's Tracker issues, and Create from takes them, the composer's `#` and a pasted link find them;
- a Workspace made from a Kaneo issue gets the directive, and its Linked issue is closed after the merge;
- six `ensemblr_kaneo_*` tools with Linear's guardrails;
- the Issues view reads and edits them;
- `[kaneo] projects` scopes a repository, Setup warns when nothing reaches it, the wizard has one Trackers step, and `ensemblr kaneo` works from the terminal.

Phase 29's seam carries it. This phase writes Kaneo's client, its implementation of the seam and the Kaneo parts of the UI. No new seam method appears; one that is needed stops the work and amends ADR 0253.

## Decisions

The user decided these on 2026-12-20, in the grilling session that produced ADR 0253 and 0254:

1. Full parity with Linear (ADR 0253). The exception is Linear's Work on issue script, which has no Kaneo counterpart.
2. A Kaneo account is one user of one Kaneo instance, and reaches every Kaneo organization that user belongs to (ADR 0254).
3. Sign-in is an API key or the OAuth 2.1 browser sign-in Kaneo serves for MCP clients. Not the device flow.
4. The user enters the address they open Kaneo at, with Kaneo's cloud prefilled and an optional API address. https, except `localhost` and loopback.
5. Ensemblr checks the instance's OpenAPI spec at connect and on every full sync, not its version. The floor is v2.29.3.
6. Kaneo's columns map onto core's issue states by slug (ADR 0254's table). Close-out moves the issue to its Kaneo project's first final column.
7. A repository names Kaneo projects in `[kaneo] projects`, unset meaning every issue the account reaches.
8. Refresh follows ADR 0238 under Kaneo's 100 requests a minute. No WebSocket.
9. A Kaneo account can be copied to another Environment, and a browser sign-in for a remote Environment relays through the app's.
10. Kaneo's mark is its own MIT logo, with the licence notice beside it.

Decided without the user (log them in `ASSUMPTIONS.md`):

- PKCE and the loopback callback move out of `ensemblr-linear` (`src/pkce.rs`, `src/callback.rs`) into a new crate, `apps/ensemblr/crates/ensemblr-oauth/`. Only Ensemblr uses them, so it sits in `apps/ensemblr/crates/`, not in `crates/`, which is for what both apps share (AGENTS.md). Both Ensemblr crates import it; there is no copy. The callback takes its ports as configuration: Linear keeps its fixed `CALLBACK_PORTS` (Linear matches redirect URIs exactly) and Kaneo binds any loopback port, since its dynamic registration accepts one. Linear's callback tests move with the code and are the guard. `apps/ensemblr/crates/` already has its glob in the workspace `members` and its directory in the sources of `nix/concierge.nix` and `nix/concierge-server.nix`, so neither new crate needs that step. Each declares its dependencies once in `[workspace.dependencies]`, sets `license = "Apache-2.0"` and `[lints] workspace = true`.
- Kaneo priority maps onto Linear's 0 to 4 scale: `urgent` 1, `high` 2, `medium` 3, `low` 4, `no-priority` 0.
- The Backlog shows, per Kaneo project, every issue whose column isn't final or `archived` (the user's answer to the Backlog question in the API notes, option c).
- The first sync pages each Kaneo project's `GET /task/tasks/{projectId}` at 100 a page. Labels come from `GET /label/workspace/{id}` and `GET /label/task/{id}`, because the board list carries none.
- Images in descriptions are fetched with the account's credential through `GET /asset/{id}`, within Linear's limits (20 MB, `0600`, LRU past 200 MB), and only when the instance serves them.
- The agent tools never attach a pull request link through `POST /external-link/task/{taskId}`. That is a follow-up.

## Contract

Frozen once the first package lands, so the others build against it in parallel.

### `ensemblr-kaneo` (new, `apps/ensemblr/crates/ensemblr-kaneo/`, Apache-2.0)

A mechanism only (ADR 0104): accounts, the cache, merging and every rule are the daemon's.

- `Endpoints { web, api }`: `Endpoints::new(address, api_address: Option<_>)` checks the scheme (https, or http for `localhost` and loopback), strips a trailing `/api`, and builds `<address>/api`. `Endpoints::cloud()` is `https://cloud.kaneo.app`. `Endpoints::local(base)` is for the fake.
- Credentials:
  - `Credential::ApiKey(Token)`: sent as `Authorization: Bearer <key>`.
  - `Credential::Session(Token)`: the MCP OAuth token, sent the same way, with its expiry.
  - `Token` never appears in `Debug` or logs, as Linear's does.
- Sign-in, `oauth.rs`: `register(endpoints, redirect_uri)` (dynamic registration, a public client), `authorize_url`, `exchange` (PKCE S256, authorization code), and the loopback `Callback` from `ensemblr-oauth`. No refresh and no revoke: the token lasts 30 days.
- `client.rs`: `get`, `post`, `patch`, `put`, `delete` over ureq, errors as JSON `{ message, code }`. `KaneoError` separates `Unauthorized` (a refused key or token), `RateLimited { retry_after }`, `NotFound` (Kaneo answers 404 for an organization you don't belong to), `SpecMismatch { missing, floor }` and the transport errors.
- `spec.rs`: `REQUIRED: &[Operation]` and `check(spec) -> Result<(), SpecMismatch>`, which reads `GET /api/openapi` and requires each operation by method and path. The list is what the daemon calls and nothing more:
  - `GET /user/me`, `GET /workspace`, `GET /workspace/{id}/members`, `GET /project`, `GET /column/{projectId}`;
  - `GET /label/workspace/{id}`, `GET /label/task/{id}`, `PUT` and `DELETE /label/{id}/task`;
  - `GET /task/tasks/{projectId}`, `GET /task/{id}`, `GET /task/{id}/description`, `GET /task/by-ticket-id/{ticket}`, `POST /task/{projectId}`, `PATCH /task/{id}`, `GET /search`;
  - `GET /comment/{taskId}`, `POST /comment/{taskId}`, `GET /asset/{id}`.
  `GET /task/assigned` is not on the list: it arrived in v2.31.0 and would raise the floor past v2.29.3, and the per-project list covers the Backlog. `FLOOR: &str = "v2.29.3"` goes in the refusal's notice.
- `model.rs`: serde shapes for `User`, `Organization`, `KaneoProject`, `Column { slug, name, position, is_final }`, `Task` and `BoardTask` (with `description_deferred`), `Label`, `Member`, `Comment`, the board page and its `pagination`.
- `pacing.rs`: `Pacer` follows the window in the instance's `X-RateLimit-*` headers, keeps a fifth of the limit out of a sync's reach, and answers "wait this long" or "stop for now" (ADR 0257). Without headers it counts 100 requests for an API key and starts over after a quiet minute. A session token has no local limit. `Retry-After` holds for both.
- `fake.rs` (feature `fake`): `FakeKaneo::start()`, in-process like `FakeLinear`. It serves `/api/openapi` (editable, so a test can drop an operation), `/api/mcp/{register,authorize,token}`, the REST routes in `REQUIRED`, the board shape and pagination, ticket-id lookup that needs `workspaceSlug` when keys collide, a fixed window with rate headers (or a sliding one without them), `429` and `Retry-After`, `/api/config`, and a clock. Its handles match Linear's: `seed(Organization)`, `sign_in_to`, `browse(authorize_url)`, `archive`, `fail(Failure)` and `heal`, `advance(Duration)`, `requests()`, `describe`, `comment_on`, `column_of`, `drop_operation`, `expire_tokens`.

### Core (`ensemblr-core`)

- `integrations`:
  - `KaneoAccountId`, `KaneoOrganizationId`, `KaneoProjectId` and `KaneoIssueId`;
  - `KaneoIssueRef { organization, issue, key, project }`, where `key` is the ticket id such as `KAN-12`;
  - `IssueSource::Kaneo`, `TrackerKey::Kaneo { organization, key }`, and `TrackerAccountRef::Kaneo(KaneoAccountId)`.
- `workspace`: `Tracker::Kaneo(Box<KaneoIssueRef>)`. It names the organization, never an account (ADR 0113). Tag `kaneo`.
- `attachment`: `AttachmentKind::KaneoIssue`, wire `kaneo_issue`.
- `setup`: `CheckId::Kaneo`, `CheckProblem::KaneoNotConnected` and `KaneoUnreachable { project }`. Warning only, never a block.
- `config` and `settings`: `kaneo_projects: Vec<KaneoProjectClaim>` from `[kaneo] projects`, each an entry that is a key (case-insensitive) or an id. `team_claims` and `takers` grow a Kaneo arm.
- `message`: the composer's `ReferenceKind::KaneoIssue`.
- `KaneoStates`: the slug-to-state map of ADR 0254 (`planned` backlog, `to-do` unstarted, `in-progress` and `in-review` started, `done` completed, `archived` canceled, any other column completed when final and started otherwise), and the directive's targets (`in-progress`, else the first started column by position; `in-review` where the project has it). Pure functions with their tests.
- Link parsing in `kaneo_links`: from an instance's web address, `<web>/<organization slug>/task/<KEY-N>[/<title>]` and `<web>/dashboard/workspace/<id>/project/<id>/task/<id>`, ignoring query and fragment. A link whose address matches no connected account stays an `IssueLink` (`Tracker::Other`).
- Schemas: `[kaneo] projects` in `apps/ensemblr/schemas/settings.schema.json`, new to the copy from 0.2 (ADR 0107, as `git.forge` was in phase 27).

### Protocol (`ensemblr-protocol`)

Every new field is `#[serde(default)]`, and every new variant is one an older peer never receives unless it asked for it. `PROTOCOL_VERSION` goes up by one for each additive step (see "As built").

- `IntegrationsRequest`: `KaneoConnect { address, api_address, key }`, `KaneoSignIn { address, api_address, relay }`, `AwaitKaneoSignIn`, `CancelKaneoSignIn`, `BindKaneoCallback`, `AwaitKaneoCallback`, `CancelKaneoCallback`, `FinishKaneoSignIn`, `KaneoSignOut`. The phase 29 read and edit requests take `TrackerAccountRef::Kaneo` with no new variant.
- `KaneoAccountInfo { id, address, api_address, instance_name, user, organizations, state, expires_at, capabilities }` (`instance_name` is optional), `KaneoAccountState { Connected, ReconnectRequired, Unreachable, SpecRefused { missing, floor } }`. Kaneo's problems are variants of the shared `TrackerProblem` (`SpecRefused` among them); there is no `KaneoProblem`.
- `TrackerSource::Kaneo { account }`, `SourceFacet` on the app side, and `SourceRequest::KaneoIssue { account, issue }`. `IntegrationsRequest::ResolveKaneoLink { account, link }` turns a Kaneo web address into an issue reference. Setup gains the problems `CheckProblem::KaneoReconnect` and `CheckProblem::KaneoSpecRefused`.
- `IssueDetail.due_date`, optional and omitted when `None`, and `IssueDetail.labels`.
- `SignInRef::Kaneo { account }` and `SignInExport::Kaneo { address, api_address, credential: SecretValue }`, with `SignInExported` saying whether it was an API key or a session token and when the token expires. This extends the ADR 0191 copy, which Linear never had.
- Notices (`codes.rs`): `KaneoAddressInvalid`, `KaneoSpecRefused`, `KaneoUnauthorized`, `KaneoUnreachable`, `KaneoRateLimited`, `KaneoSignInTimedOut`, `KaneoSignInDenied`, `KaneoSignInCanceled`, `KaneoPortsBusy`, `KaneoAssetHostRefused`, `KaneoNarrowed`, `KaneoCloseOutSkipped`, `KaneoProjectKeyAmbiguous`, `KaneoSyncPaused`.

### Daemon (`ensemblr-daemon`)

- `integrations/kaneo.rs` and `integrations/kaneo/`, the seam's second implementation, modules as Linear's:
  - `accounts.rs`: `kaneo_accounts`, one row per instance and user, with the credential's kind and expiry. Local, never synced, like `linear_accounts`.
  - `tokens.rs`: the credential from the keyring (ADR 0125). A `401` or an expired token marks the account Reconnect required. Nothing refreshes.
  - `sign_in.rs` and `relay.rs`: the browser sign-in and its relay for a remote Environment (ADR 0191, 0193), registering a client per sign-in.
  - `connect.rs`: validate the address, read `GET /user/me` and `GET /workspace`, run the spec check, read the instance's name from `GET /config`, upsert the account. A refused spec leaves the account out with a notice naming the missing operation and `v2.29.3`.
  - `call.rs`, `pacing`: Kaneo as one account, paced by the instance's window, one retry on `429` after `Retry-After` when the wait is short.
  - `cache.rs` and `sync.rs`: `kaneo_issues`, `kaneo_metadata` and `tracker_sources` rows `kaneo:<account>`. The full sync lists each claimed Kaneo project in turn, 100 a page, and pauses when the pacer says to, resuming at the next refresh from where it stopped. The read reports `SyncPaused` as the account's failure, and no notice is posted (ADR 0257). A delta refresh reads the project lists and boards and applies only the boards whose `pagination.revision` moved; members, labels and known columns wait for the next full sync (ADR 0257).
  - `reads.rs`, `comments.rs`, `assets.rs`, `close_out.rs`, `directive.rs`, `port.rs`: as Linear's, on `KaneoStates`.
  - `problem.rs`.
- Close-out (ADR 0254): move the Linked issue to its Kaneo project's first final column by position. An issue already in a final column is left alone. No account gives the `KaneoCloseOutSkipped` notice. Ensemblr doesn't ask whether Kaneo's own integration is on.
- The directive tells the agent to read the issue first, move it to `in-progress` (or the first started column), take it, comment when settled and move it to `in-review` where the project has that column.
- Seam consumers gain a Kaneo arm only where they match on the enums: `trackers/backlog.rs` (`started()`, takers, `KaneoProjectKeyAmbiguous`), `trackers/seed.rs` (`kaneo_source`, refused when `[kaneo] projects` doesn't take the issue; `link()` to `AttachmentKind::KaneoIssue`), `workspaces/create.rs` (`SourceRequest::KaneoIssue`), `review/merge.rs`'s `closer()`, `setup/checks.rs`, and the CLI's `issues` printer.
- `integrations/local.rs` and `keyring.rs`: the new tables and key names.
- `main.rs`: Kaneo's `Endpoints::cloud()` for the default.

### Control (`ensemblr-control`, `ensemblr-policy`)

- `Op::KaneoListIssues`, `KaneoGetIssue`, `KaneoGetMetadata`, `KaneoCreateComment`, `KaneoCreateIssue`, `KaneoUpdateIssue`, and the MCP names `ensemblr_kaneo_list_issues`, `ensemblr_kaneo_get_issue`, `ensemblr_kaneo_get_metadata`, `ensemblr_kaneo_create_comment`, `ensemblr_kaneo_create_issue` and `ensemblr_kaneo_update_issue`.
- `args/workspace.rs`: Kaneo's argument structs, with the same limits as Linear's. A Kaneo issue is named by its ticket id and organization, since keys are unique per organization only.
- `playbook/kaneo_writes.md`: never move an issue to a final or archived column; list before create.
- `ensemblr-policy/src/control.rs`: `PLAN_BLOCKED` gains `kaneoCreateIssue` and `kaneoUpdateIssue`, and the depth-2 allow-list gains the four reads and `kaneoCreateComment`. No writes in Plan Mode, only reads and comments at depth 2.
- The guardrails live once, in phase 29's trackers ops. The Kaneo ops pass `KaneoStates` and the container rules to them.

### Client, CLI and app

- `ensemblr-client`: `integrations/kaneo.rs` and its relay, as Linear's.
- `ensemblr-cli`: `ensemblr kaneo connect|accounts|disconnect`. `connect` takes `--address` and `--api-address`, and reads a key from standard input or a prompt, never from an argument. `ensemblr issues` lists Kaneo sources, and `workspace create` accepts a Kaneo issue link.
- `ensemblr-app`: Settings, the wizard, the Issues view, the Board and the composer, below.

## What each part does

### `EVENT_FORMAT` and rollback (ADR 0254's open item)

`Tracker::Kaneo` is a new variant inside `Source::Issue`, which is synced in the event log (ADR 0113). The daemon's `EVENT_FORMAT` is 3 (`apps/ensemblr/crates/ensemblr-daemon/src/lib.rs:128`). The package that adds the variant:

1. Reads the event codec and writes down whether an older daemon decodes an unknown `Tracker` tag, skips it or fails on it. A test feeds it a `kaneo` event.
2. If the older daemon fails or loses the event, bumps `EVENT_FORMAT` to 4, so the store refuses to roll back below this release, and the release notes say so, as phase 27 did for its migration.
3. If the older daemon tolerates it, leaves the format alone, and adds the byte-for-byte fixture of the new event.

Either way the decision and the test result go in `ASSUMPTIONS.md`.

### Connecting (daemon, app)

- The connect dialog has one address field, prefilled with `https://cloud.kaneo.app`, and an optional API address field for an instance that serves the API apart from the web app. Ensemblr needs the web address to open issues in the browser and to recognise pasted links; an instance doesn't publish it (`GET /api/config` carries no client URL).
- Below it, two ways: paste an API key (created in Kaneo under Settings → Account → API Keys), or Sign in with the browser. Addresses use https except `localhost` and loopback. Certificates are checked against the system's trust store.
- The browser sign-in binds a loopback port, registers a client, opens `/api/mcp/authorize` and waits up to five minutes. A remote Environment's sign-in relays through the app's Environment, the verifier never leaving the one that signs in.
- Copy to another Environment is offered for both kinds, since neither rotates. A session token's copy shows its expiry date.
- A refused key or token turns the account's row to Reconnect required with the same button as Linear's.

### Reads and the Backlog

- Kaneo lists issues per Kaneo project and returns a board object, not a flat list. The sync flattens it, maps each column slug through `KaneoStates` and keeps the column's name as the state name.
- There is no label filter and no cross-project list, so `IssueCapabilities.label_filter` is false for Kaneo accounts, and the Issues view hides the label filter for them. A list filtered by label for several accounts shows Linear's rows only, with the filter's absence explained in a tooltip.
- A key matches case-insensitively, and an id pins one Kaneo project when two share a key (`KaneoProjectKeyAmbiguous` otherwise).
- Looking up a pasted link or `KAN-12` uses `GET /task/by-ticket-id/{ticket}` with the organization's slug, which is why the floor is v2.29.3.

### Setup, the wizard and Settings (app)

- Setup: `CheckId::Kaneo` is a warning when `[kaneo] projects` is set and no connected account reaches any named project, as `CheckId::Linear` is for `[linear] teams`. A refused spec or a Reconnect-required account shows its own message.
- The wizard's Linear step becomes one Trackers step, still optional and still in `GATED`. It lists both trackers with a Connect button each and passes when either is connected or the user skips.
- Settings → Integrations lists Tracker accounts of both kinds with each one's state, Copy, Reconnect and Disconnect.

### Issues view, Board, picker and composer (app)

- The account filter from phase 29 gains Kaneo accounts. Rows draw Kaneo's mark.
- Board cards, the toolbar's source facets (`SourceFacet::Kaneo`), "Open in Kaneo", the Create-from picker and the composer's `#` chips (`ReferenceKind::KaneoIssue`, `AttachmentKind::KaneoIssue`) each get their Kaneo arm.
- The detail pane shows Kaneo's fields: column, priority, one assignee, labels, due date, and the Markdown description, fetched separately when `description_deferred` is set.

### The icon

- `crates/ensemblr-ui/assets/icons/kaneo.svg`, from `apps/web/public/logo-light.svg` in Kaneo's MIT repository, redrawn in one colour like the other icons and registered in `crates/ensemblr-ui/src/assets.rs`. Simple Icons has no Kaneo mark.
- Kaneo's licence notice goes beside it as `LICENSE-KANEO`, the way `LICENSE-LOBE-ICONS` sits beside Claude's and Codex's marks.

### Words

- Every message in the catalogue that names Kaneo is a literal id through `msg`, `tr` or `tr_with`, in all eleven languages. The new `integrations-kaneo.ftl` follows `integrations-linear.ftl`'s layout, and the messages in `control_calls.ftl`, `onboarding.ftl`, `setup.ftl`, `chat-composer.ftl` and `integrations-trackers.ftl` that name Linear get a Kaneo twin or take a tracker select.
- Kaneo's own terms stay in the text: a "Kaneo organization" and a "Kaneo project". The UI doesn't say "Kaneo task" or "Kaneo workspace". The tracker's word for its issues is the glossary's Tracker issue.

## As built

- **Names.** Step 0 renamed `LinearScope`, `LinearProblem`, `LinearFilter` and `LinearAccountState` to `IssueScope`, `TrackerProblem`, `TrackerFilter` and `TrackerAccountState`. `IntegrationsFailure::Tracker` carries `TrackerProblem`. ADR 0255 amends ADR 0253: shared account fields carry either tracker's id, Linear's scalar wire form stays, and Kaneo selectors are tagged. `IssueAccountId` aliases `TrackerAccountRef`; `ContainerId` and `KaneoProjectClaim` are opaque strings.
- **Rollback.** An older daemon fails on a Kaneo Workspace event, so `EVENT_FORMAT` is 4. The store's migration 25 adds the Kaneo accounts; the release notes say a daemon older than this release can't reopen the store.
- **Pacing and names (ADR 0257).** Pacing follows the instance's headers, a delta reads project lists and boards only, a paused sync pushes nothing that would start another, and an account is called by its instance's name or its host.
- **Protocol.** `PROTOCOL_VERSION` is 80 with the account's `instance_name`. The phase shipped as 79, one step above master's 78: the Kaneo contracts, the extended `TrackerProblem`, `IssueDetail.labels`, the two Setup problems and `IssueDetail.due_date` are one version. While the branch was built the number climbed to 84 in six steps; merging master (phases 21 and 31, protocol 78) folded them into 79.
- **Sign-in.** `KaneoConnect` also carries a defaulted `kind` and `expires_at`, so a copied browser session isn't imported as a non-expiring API key. A cancel, a timeout and a denial each have a notice and share the `PermissionDenied` failure code.
- **Backlog.** With no repository claim, every reachable project counts; a claim narrows it. Final and archived are read from the cached column's final flag.
- **Agent tools.** `teamId` stays the numbering-project field of the shared request, and the organization is required on all six tools. `getLinkedIssue` stayed Linear-only here; phase 33 made it a tool for Linear, Kaneo, GitHub and GitLab (ADR 0275).
- **Issues view.** It has had no label filter since phase 29, so the label-filter clause of the Issues item's first acceptance line wasn't built. Kaneo-only pickers hide the Linear project menu.
- **Live check.** It ran read-only against `kaneo.almostalways.dev` and passed 19 of 19 required operations. The spec check compares the HTTP method and literal path segments, because Kaneo's pinned spec spells four parameters differently from the list above.

## Work

First, a short spike on a real instance, as an acceptance check and not a gate. The browser sign-in's token reaching REST routes is verified in Kaneo's source: `apps/api/src/utils/authenticate-api-request.ts:106-123` tries the bearer token as an API key, `apps/api/src/utils/verify-api-key.ts:107-108` returns `null` for an unknown key, and the request then falls to the better-auth session lookup, which the session rows the MCP token endpoint writes satisfy (`apps/api/src/mcp/oauth.ts:172-181`). The first builder starts a throwaway instance (Kaneo's `compose.yml` with Docker on BigTasty, in a run folder of its own, or Kaneo's cloud with the user's own account), signs in through the browser flow, calls `GET /user/me` with the session token, and checks that `GET /api/openapi` lists the operations in `REQUIRED`. The result goes in `.context/kaneo/live-check.md`. A failure is a bug to report and fix, and it doesn't remove the feature.

Then five packages. The first two run alone, in order; the others run in parallel after them, each in its own child worktree cut from the second package's commit.

1. **`ensemblr-kaneo`.** The two crates (`ensemblr-oauth`, with Linear moved onto it and its tests green, then `ensemblr-kaneo`), `FakeKaneo`, the spec check, the pacer, `LICENSE-KANEO` and the icon file. No daemon code.
2. **Core, protocol and the seam implementation.** The core types and the protocol additions above, then `integrations/kaneo/` on the seam, the `EVENT_FORMAT` check, and the Kaneo arms in the daemon's consumers. Linear's tests keep passing.
3. **Control, policy and agent text.** The six ops and tools, their args, the playbook, the policy entries and fixtures, the shipped skill's references.
4. **CLI, client and settings.** `ensemblr kaneo`, the client's Kaneo module and relay, `[kaneo] projects` in `settings.toml` and its schema, Setup's check.
5. **App.** Settings, the connect dialog, the wizard's Trackers step, the Issues view's Kaneo parts, the Board, the picker, the composer, the strings in eleven languages, the snapshots and a `docs/guide/ensemblr/` page for connecting Kaneo.

Then, once, from the root Session: merge the child worktrees back, `just check` on macOS and Linux, `just bench`, `just ui-snapshots`, and a council review over the whole diff. Builders run only the targeted tests of what they changed. The compute queue holds six unfinished jobs per tree, so a builder re-queues and waits when it is full.

## Done when

- **Client tests** (`ensemblr-kaneo`, on `FakeKaneo`):
  - an address with a trailing `/api`, without a scheme, with http on a non-loopback host, and with a path;
  - a key and a session token both sent as a Bearer header, neither in `Debug` or in a captured log;
  - the registration, authorize and token exchange with PKCE, and a callback that times out, is denied or is cancelled;
  - the spec check with every operation present, one dropped (the notice names it and `v2.29.3`), and an unreadable spec;
  - the pacer following a fixed window and its reset, a `429` with `Retry-After`, the share a sync leaves the user, and steady polling that never pauses;
  - the board page and its pagination, a deferred description, and a ticket-id collision resolved by organization slug.
- **Daemon tests**, on `FakeKaneo` and `FakeLinear` together:
  - a connect with a key and a connect with a browser sign-in, an instance on a second address, a refused spec, an unreachable instance and an expired token (Reconnect required);
  - the seam suite from phase 29, parameterized by implementation, now running on Kaneo too;
  - a full sync that stops at the pacer and resumes at the next refresh without losing rows, and a delta refresh of only the projects whose revision moved;
  - `KaneoStates` over every slug in ADR 0254's table, a project with a custom final column, and a project with no `in-review`;
  - the Backlog with `[kaneo] projects` set, unset, and with a key shared by two projects (ambiguous notice, then pinned by id);
  - a Workspace from a Kaneo issue: the seed, the directive's moves, the Linked issue, and a close-out to the first final column, one already final left alone, and no account giving the notice;
  - the relay for a remote Environment, and Copy sign-in for both kinds, with no credential in logs (a test greps the captured logs);
  - the `Tracker::Kaneo` event as the `EVENT_FORMAT` step decides, with its fixture;
  - every existing Linear, GitHub and GitLab test passing unchanged.
- **Control and policy tests:** the six tools' arguments and limits, `status` values, list-before-create, no write to a final or archived column, Plan Mode refusing `kaneoCreateIssue` and `kaneoUpdateIssue`, and depth 2 allowing only the reads and a comment. New rows in `ensemblr-policy/tests/{control,brief,connectors}.rs` and `ensemblr-control/tests/policy_matrix.rs`.
- **CLI tests** in `ensemblr-cli/tests/it/cli.rs`: `connect` reads its key from standard input, refuses an argument-borne key and a non-https address, and `accounts` and `disconnect` work.
- **Core tests:** link parsing in both forms and for an address matching no account, `[kaneo] projects` parsing, the schema, serde round trips of every new type, and the events written before this phase decoding unchanged.
- **App tests:** `#[gpui::test]`s for the connect dialog's validation (address, https rule, the optional API address), the wizard's Trackers step passing on either tracker, Setup's warning and its two refusal messages, the Issues view hiding the label filter for a Kaneo account, and the Board's Kaneo facet. Catalogue tests in all eleven languages.
- **Snapshots:** `just ui-snapshots` renders the connect dialog, a Kaneo account row in each state, the Trackers step, the Issues view with Linear and Kaneo accounts, a Kaneo card and chip, light and dark, at the usual sizes, with Linux and macOS chrome. The design pass finds nothing left to fix.
- **Shared gates:** `just check` on macOS and Linux, `just bench` within every budget, `just boundaries` and `cargo deny` for the new crate and its licence.
- **By hand**, against Kaneo's cloud and against a self-hosted instance on another address:
  - connect with a key, then with the browser sign-in;
  - the Backlog shows an issue, and Create from makes a Workspace;
  - an agent moves the issue, comments and moves it to in review;
  - merge, and the issue lands in the final column;
  - Copy to another Environment;
  - a pasted `KAN-12` link becomes a chip.

## Out of scope

- Linear's Work on issue script (phase 26, ADR 0229). Kaneo has no counterpart: nothing in Kaneo launches a coding tool, so there is no hook to build on.
- Kaneo's per-project WebSocket (undocumented messages), webhooks (an app behind NAT can't receive them) and its own MCP server as the agents' tools (the gate would see opaque calls).
- Attaching a pull request link to a Kaneo issue through its external-link resource, and Kaneo's relations, subtasks, custom fields, recurrence and time entries.
- `GET /task/assigned`, a label filter and any cross-project list. Kaneo's per-project list is what the Backlog uses.
- The device flow, with an `ensemblr` client id or as `kaneo-cli`.
- Asking whether Kaneo's own GitHub or GitLab integration is on. Whichever of the two runs second finds the issue done.
- A live Kaneo test recipe in the justfile. The by-hand pass and the live check stand in for one; adding `just ensemblr-test-live-kaneo` is a follow-up if the user wants it.
- A third tracker. It is an implementation of the seam and its enum variants.

## Risks

- **A real instance may still disagree with the source.** The browser sign-in's path is read from Kaneo's code (`apps/api/src/utils/authenticate-api-request.ts:106-123`, `apps/api/src/utils/verify-api-key.ts:107-108`, `apps/api/src/mcp/oauth.ts:172-181`), and Kaneo changes fast. The spike and the by-hand pass sign in against real instances; a refusal there is a bug to fix against that release.
- **Instances run many releases.** The API has no version in its paths, and the spec's own `info.version` never changes. The spec check at connect and at every full sync keeps an old instance from failing feature by feature, but an operation that exists with a changed shape passes the check and fails later. The fake's shapes come from the committed OpenAPI file of the pinned release. Decode errors name the operation.
- **The rate limit.** An API key allows 100 requests a minute. Current releases use a fixed window and say so in their headers; the floor release sends none and slides its window from the last request, so a steady stream never resets it (ADR 0257). A big organization's first sync takes several refreshes. The pacer pauses the sync, the read reports it as the account's failure, and a later refresh resumes it. A user who wants it faster can sign in with the browser, whose token Kaneo doesn't count.
- **A 30-day token with no refresh.** A browser sign-in lapses and needs the user again. The account row shows the expiry date, and Reconnect required is the same state a refused key reaches.
- **The web address isn't discoverable.** A wrong address still connects, because the API works, but links open in the wrong place and pasted links don't match. The dialog says what the field is for and the account row shows neither address: it has the instance's name or host, who is signed in, the state and a browser session's expiry (ADR 0257).
- **Labels cost calls.** The board list has none, so labels come from two more endpoints per organization. They are fetched on demand for the detail pane and in bulk once per full sync, inside the budget.
- **`TrackerIssue` carries Linear's shapes** (phase 29). A Kaneo field that doesn't fit is an amendment to ADR 0253, not a quiet extra field.
- **The `EVENT_FORMAT` step may block rollback.** If the format moves, a daemon can't roll back past this release. The release notes say so.
- **Conflicts between packages.** The seam consumers in the daemon are package 2's alone. `locales/*/` is package 5's alone, except `control_calls.ftl`, which package 3 appends to at the end of the file.

## Test strategy

`FakeKaneo` is to this phase what `FakeLinear` is to phase 14: an in-process server that speaks the REST subset Ensemblr uses, so the daemon's tests run the real client, the real pacer and the real sync. Its board shape, pagination, errors and rate window come from the OpenAPI file committed in Kaneo's repository at the pinned release, and a test can drop an operation to exercise the spec check. The seam suite from phase 29 runs on both trackers. Paused tokio time covers the pacer's window and the 5-minute staleness rule, never real sleeps. Wire fixtures written before the change are compared byte for byte after it. The live check and the by-hand pass are the only places a real Kaneo is involved.
