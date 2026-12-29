# Kaneo is reached through its REST API, with an API key or a browser sign-in

Amends [ADR 0191](0191-an-environment-signs-in-for-itself-and-the-user-can-copy-an-integrations-sign-in-to-another.md) for Kaneo accounts and [ADR 0107](0107-ensemblr-0-2s-files-on-disk-keep-working.md) for the `[kaneo]` block.

Amended by [ADR 0278](0278-a-repositorys-issue-links-are-picked-in-the-app-and-shared-with-the-fleet.md): Kaneo projects can be picked in the app, and a pick wins over `[kaneo] projects`.

Amended by [ADR 0308](0308-triage-closes-an-issue-that-needs-no-work.md): a custom column whose slug has the word `triage` is triage, not started, so an issue waiting there is untouched.

Kaneo (`usekaneo/kaneo`, MIT) is an open-source project manager. It runs as Kaneo's cloud at `cloud.kaneo.app` or as an instance someone hosts. Every instance serves a REST API under `<address>/api`, with no version in its paths, and publishes its own OpenAPI spec. There is no OAuth-app registration for third parties: no client id and secret, no scopes, no refresh tokens. ADR 0253 makes Kaneo a Tracker account. This ADR says how Ensemblr reaches it.

## Decision

**A Kaneo account is one user of one Kaneo instance.** Its credential reaches every Kaneo organization that user belongs to, so an Environment has one account per instance, not one per organization as with Linear.

**The user connects with an API key or a browser sign-in.** An API key is created in Kaneo under Settings → Account → API Keys and pasted into Ensemblr. The browser sign-in uses the OAuth 2.1 endpoint Kaneo serves for MCP clients (`/api/mcp/register`, `/authorize`, `/token`), with dynamic registration, PKCE and a loopback redirect. That endpoint issues an ordinary session token, which Kaneo's REST middleware accepts once it has ruled out an API key (Kaneo's `apps/api/src/utils/authenticate-api-request.ts`). The token lasts 30 days and can't be refreshed. A refused key or token marks the account Reconnect required. Both kinds go in the keyring (ADR 0125).

**The user enters the address they open Kaneo at.** Kaneo's cloud is prefilled, and the API is `<address>/api`. An optional second field takes the API's own address when an instance serves the two apart. Ensemblr needs the web address to open issues in the browser and to recognise pasted issue links, and an instance doesn't publish it. Addresses use https, except `localhost` and loopback addresses. Certificates are checked against the system's trust store.

**Ensemblr checks the instance's API spec, not its version.** Only an instance admin can read Kaneo's version. At connect and on every full sync, the daemon reads `/api/openapi` and requires each operation it uses. If one is missing, the account is refused with a notice that names it and the first release that has them all: v2.29.3, which added lookup by issue key on 2026-09-29.

**Kaneo's columns map onto core's issue states by slug.** `planned` is backlog, `to-do` is unstarted, `in-progress` and `in-review` are started, `done` is completed and `archived`, `canceled`, `cancelled` and `duplicate` are canceled, even when marked final. Any other column is completed when Kaneo marks it final. Otherwise it is triage when its slug has the word `triage` between dashes (`needs-triage`, say), and started when it doesn't. A triage column is never where work starts. The directive moves an issue to `in-progress` when work starts, or else to the first started column by position, and to `in-review` when the work is ready, skipping that step where a Kaneo project has no such column.

**Close-out moves the Linked issue to its Kaneo project's first final column that isn't Canceled or Duplicate.** An issue already completed or canceled is left alone. Kaneo's own GitHub and GitLab integration may move the issue on the same merge. Whichever runs second finds it done and does nothing, so Ensemblr doesn't ask whether that integration is on.

**A repository names its Kaneo projects in `[kaneo] projects`** in `.ensemblr/settings.toml`, the way `[linear] teams` names teams. A key matches case-insensitively, and an id pins one Kaneo project when two share a key. When unset, the repository takes every issue the account reaches. The block is new to the schema copied from 0.2.

**Refresh follows ADR 0238, under Kaneo's rate limit.** An API key allows 100 requests a minute, on a window that slides from the last request. Kaneo lists issues per Kaneo project, 100 to a page. A sync paces itself under the limit, and one that would go over stops with a notice and continues at the next refresh. Ensemblr doesn't use Kaneo's per-project WebSocket, whose messages are undocumented. [ADR 0257](0257-kaneo-is-paced-by-the-instances-own-window-and-an-account-is-named-after-its-instance.md) replaces the sliding window with the instance's own, drops the notice for a sync that pauses, and says what a delta reads and what an account is called.

**A Kaneo account can be copied to another Environment**, whichever way it signed in, because neither credential rotates. A browser sign-in started for a remote Environment relays through the app's Environment, as Linear's does.

**Kaneo's mark is its own logo**, taken from its MIT repository and drawn in one colour like the other icons, with Kaneo's licence notice kept beside it. Simple Icons, where Linear's mark comes from, has no Kaneo icon.

## Considered options

- **The device flow with an `ensemblr` client id.** A clean identity, but it works only on instances whose operator has allow-listed it, the cloud included. The default list is `kaneo-cli` and `kaneo-mcp`.
- **The device flow as `kaneo-cli`.** Works today, but Ensemblr would pose as Kaneo's CLI.
- **An API key only.** Simplest, but there would be no browser sign-in like Linear's.
- **Kaneo's own MCP server as the agents' tools.** Nothing to build, but the gate would see opaque calls, with no guardrails and no directive.
- **Defer close-out to Kaneo when its integration links the repository.** One more call, plus a guess about whether Kaneo's branch rule matches the Workspace's branch.
- **Live updates over Kaneo's WebSocket.** Instant, but it depends on a message format Kaneo doesn't document.

## Consequences

- `Tracker::Kaneo` is a new variant in a Workspace's synced source (ADR 0113). Phase 30 settles what that does to `EVENT_FORMAT` and to rolling a daemon back past the release that adds it.
- Self-hosted instances run many releases. The spec check is what keeps an old one from failing feature by feature.
