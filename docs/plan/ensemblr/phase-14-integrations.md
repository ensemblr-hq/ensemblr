# Phase 14: Linear, GitHub issues and Infisical

- Linear: [TSC-326](https://linear.app/theswisscheese/issue/TSC-326)
- Milestone: M5 Integrations and settings
- Depends on: [phase 4](phase-04-daemon-workspaces.md), [phase 7](phase-07-app-shell-and-board.md), [phase 12](phase-12-control-layer.md)
- ADRs: 0104, 0105, 0107, 0108, 0113, 0115, 0116
- Ensemblr 0.2 ADRs, read for behaviour only: 0013, 0018, 0024, 0051, 0052, 0059
- Crates:
  - New shared crate in `crates/`: `ensemblr-secrets`
  - New in `apps/ensemblr/crates/`: `ensemblr-linear`, `ensemblr-infisical`
  - Existing: `ensemblr-daemon`, `ensemblr-app`
  - GitHub issues go through `gh`, inside `ensemblr-daemon`

Read for behaviour, in `~/Ensemblr/repos/ensemblr/apps/desktop/docs/`: `guide/10-integrations.md`, `guide/05-workspaces.md` (the board's Backlog) and `agent-control.md` ("Talking to Linear"). The Linear and Infisical clients are written fresh against those services' public APIs (ADR 0103).

## Goal

The user connects several Linear accounts and several Infisical Machine Identities. Tracker issues fill the board's Backlog. Secrets reach terminals and scripts, but never native chats, the log or the screen.

## Work

- **`ensemblr-secrets` (shared).** One interface for storing secrets. On Linux it uses Secret Service over D-Bus; the macOS Keychain comes in phase 18.
  - Check a library's license before adding it (ADR 0103), or write the D-Bus calls directly.
  - With no keyring, storing a secret is refused. The user can accept a weaker fallback explicitly: a file readable only by the user, holding values encrypted with a key kept beside it. Say plainly in the UI that this is weaker.
  - A keyring that didn't answer isn't given up on: a daemon started with the session often asks before the Secret Service is up. The next call that needs it opens it again, at most every two seconds; a keyring the user left locked is asked at most once a minute, or at once when the user checks a Machine Identity again. A read that finds the keyring's session gone opens it again and reads once more.
  - Secrets are never written to config files, events or logs.
- **Linear (Ensemblr 0.2 ADRs 0024, 0052).**
  - **Sign-in.** OAuth with PKCE, through a loopback callback server on the first free one of five fixed ports. Linear matches a redirect URI exactly, so the five are registered with the OAuth app, whose client id `app.linear.clientId` can override. The daemon serves the callback page.
  - **Accounts.** Tokens go into `ensemblr-secrets`, one per account; identities go into the daemon's store. Accounts are local to each Machine and never travel (ADR 0113).
  - **Several accounts at once.** Their lists are merged. The account is worked out from the entity (issue to organization), and an ambiguous case is refused. If one account fails, results come back narrowed, with a notice.
  - **Team scoping.** `[linear] teams` in `.ensemblr/settings.toml` scopes which issues a repo shows, and a team id pins one organization when two use the same key.
  - **Linear view.** An issue list with persistent filters, an Assignee filter, and an inline editor for title, description, state, assignee and priority. The daemon fetches images with the account's token, so the app never holds one.
  - **Backlog.** Unstarted issues go into the board's Backlog, cached with a stale mark. Dragging one to the right creates the workspace, and Canceled dismisses it locally. Nothing on the board is written back to Linear.
  - **Refresh.** The app asks on activation or entry and every 60 seconds while the main window is active and the Linear view or Board is visible. The daemon refreshes fresh scopes with a bounded delta and full-syncs stale scopes. The toolbar forces a full sync and fetches fresh Linear editor tables. The Integrations feed tells the view about cache changes and which issues Ensemblr wrote. See [ADR 0238](../../adr/0238-refresh-linear-while-it-is-visible.md).
  - **Workspaces from issues.** A workspace created from an issue has the issue attached to its first message, and the issue's details go into the agent's per-turn preamble.
  - **Agent tools.** Swap phase 12's test double for the real service behind the `linear_*` control tools. The port's rules stay as they are.
  - **Close-out.** Connect phase 10's close-out port, so a merge moves the linked issue to its completed state.
- **GitHub issues.**
  - Unassigned open issues come from `gh issue list --json` for each repo. For a fork they come from upstream when **Show upstream issues** is on.
  - A repo with Issues turned off isn't an error, and a refresh from the toolbar always goes to the network.
- **Infisical (Ensemblr 0.2 ADR 0051).**
  - **Client and accounts.** A hand-written REST client authenticating with Universal Auth. A Machine Identity's client id and secret go into `ensemblr-secrets`.
    - It lists Secrets Management projects only, asks for what a folder imports, and on an older instance falls back to `/api/v1/workspace` and `/api/v3/secrets/raw` (whose `include_imports` is off unless asked).
    - A Machine Identity's status is how its last login went, whoever asked for it: Connected, Client credentials refused (Infisical said 401 or 403), Instance unreachable, Keyring unavailable, or Client secret missing. The last two mean Infisical was never asked.
  - **Repo link.** The `[infisical]` block (`project_id`, `environment`, `path`, `project_name`, `site_url`) links a repo. A `.infisical.json` in the repo is shown as **Detected** and can be turned into that link.
  - **Live resolution.** Values are resolved when a terminal or run script launches. The last good values are kept as a fallback, with a notice when it's used.
  - **Never native chats.** Native chat agents never get these values.
- **Output redactor.** It's fed with every resolved secret, and it scrubs terminal output, compute-queue logs and the diagnostics bundle.
- **Secret scopes.** App, repository and workspace scopes, edited in the settings that phase 15 builds.
- **UI.**
  - The Integrations pane (accounts with their status, add, remove), the Linear view, Backlog cards with source facets, and the Secrets pane.
  - New actions (connect an account, refresh, open an issue, create a workspace from an issue) go into the command table so the macOS menu bar stays complete.
- **Benchmark.** A board with 500 cached issues across three Linear accounts and 10 repos stays within the frame budget, and refreshes run off the UI thread.

## Done when

- **Linear tests.** They run against a local fake Linear server. Signing in with PKCE works. Two accounts merge, an ambiguous issue is refused, and a failed account narrows the result.
- **Infisical tests.** They run against a fake Infisical server. Values reach a run script's environment, the fallback is used when the server is down, and the values never reach a native chat's environment.
- **Redaction.** A secret printed in a terminal shows up redacted in its scrollback and in the diagnostics bundle.
- **No network in tests.** No test reaches the real network. A live test against the user's real accounts is a separate recipe, and it doesn't run in `just check`.
- **Shared gates.**
  - `nix develop -c just check` is green for both apps, and `just mac-check` passes on the Mac.
  - Every new action is in the command table and reachable from the menu bar and the palette.
  - `just bench` is within every ADR 0108 budget, with the summary in `docs/plan/ensemblr/bench/phase-14.md`.
- **UI checks.**
  - Every new view went through the `design-taste-frontend` skill, and its findings are fixed.
  - `just ui-snapshots` covers those views at the minimum size, 1280x800, 1440x900, 1920x1080 and 2560x1440, in light and dark, with Linux and macOS chrome.
- **Isolation.** Tests run in temp dirs. Nothing touches `~/Ensemblr`, `~/.config/ensemblr` or Concierge's state.
- **Linear issue.** TSC-326 is In Review, never Done, with a comment listing what's done, the bench numbers, the snapshot paths and the assumptions made.
