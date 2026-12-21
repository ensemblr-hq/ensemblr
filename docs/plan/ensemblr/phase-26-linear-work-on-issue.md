# Phase 26: Open Linear's "Work on issue" in Ensemblr

- Linear: [TSC-419](https://linear.app/theswisscheese/issue/TSC-419)
- Depends on: [phase 12](phase-12-control-layer.md), [phase 14](phase-14-integrations.md), [phase 15](phase-15-settings-and-onboarding.md), [phase 24](phase-24-languages.md)
- ADRs: 0229, with 0105, 0107, 0115, 0212
- Crates: `ensemblr-protocol`, `ensemblr-client`, `ensemblr-daemon`, `ensemblr-cli`, `ensemblr-app`
- Linear's own description: <https://linear.app/docs/open-issues-with-custom-scripts>

## Goal

Linear's desktop app (and the user's Linux port of it) can run a local command for **Work on issue → Custom script**. The command lives in `~/.linear/coding-tools.json` under `openIssue`: `path` (absolute), `args` (optional, `{{variable}}` templates), `env` (optional list of `LINEAR_*` names Linear then sets: `LINEAR_PROMPT`, `LINEAR_ISSUE_IDENTIFIER`, `LINEAR_ISSUE_BRANCH_NAME`, `LINEAR_WORK_DIR`, `LINEAR_PROJECT_NAME`, `LINEAR_PULL_REQUEST_COMMENT_ID`, `LINEAR_TOOL_COMMAND`).

After this phase that command is Ensemblr's CLI, and picking the menu item opens the issue in Ensemblr the way dragging it out of the Backlog does: a Workspace, selected, the window in front, the issue in a draft. macOS and Linux both, app running or not.

## Decisions

The user decided these on 2026-12-02 in Workspace `cherubini`:

1. The app opens the Workspace with the issue in a draft. Nothing is sent to an agent; Linear's prompt is ignored.
2. A button in Settings › Integrations › Linear and `ensemblr linear setup-script` write Linear's file.
3. Linear's folder picks the Project; without a match, the one Project whose `[linear] teams` take the issue; none or several is a refusal shown in the app.
4. Linux is supported as fully as macOS.

Decided without the user (logged in `ASSUMPTIONS.md`): a live Workspace already made from the issue is reopened instead of a second one; the path-matched Project's `[linear] teams` still apply (`issue_not_taken`); `LINEAR_ISSUE_BRANCH_NAME`, `LINEAR_PROJECT_NAME`, `LINEAR_PULL_REQUEST_COMMENT_ID` and `LINEAR_TOOL_COMMAND` are ignored.

## Contract

Frozen once step A lands; both builders work against it.

### Protocol (`ensemblr-protocol`)

- `IntegrationsRequest::OpenLinearIssue { identifier: String, work_dir: Option<PathBuf> }` answers `IntegrationsResponse::LinearIssueOpened { workspace: WorkspaceId, created: bool, shown: bool }`. `shown` is whether a connected app got the update. A refusal answers the `Failure` and is also sent to the app as `WorkOnIssue::Refused`.
- `IntegrationsRequest::LinearScript` reads the state; `IntegrationsRequest::SetUpLinearScript { replace: bool }` writes the entry (`replace` defaults to `false`). Both answer `IntegrationsResponse::LinearScript { state: LinearScriptState }`.
- `LinearScriptState { path, kind }`, `kind` a `LinearScriptKind`: `Missing` (no file, or no `openIssue`), `Ensemblr` (this install's command), `OtherEnsemblr { path }` (an Ensemblr command at another path: a moved app, a developer build), `Other { path }` (someone else's command), `Unreadable` (not valid JSON, or `openIssue` isn't an object). Plus the file's `path`, for the Settings row.
- New `IntegrationsFailure` codes: `linear_issue_not_found { identifier }`, `linear_issue_ambiguous { identifier }` (in two connected accounts), `no_project_for_issue { identifier }`, `several_projects_for_issue { identifier, projects: Vec<ProjectId> }`, `linear_script_unreadable { path }`, `linear_script_other_command { path }` (another program's command is there and `replace` was false). Reuse `not_connected` and `issue_not_taken` where they fit.
- `ControlUpdate::WorkOnIssue { update: WorkOnIssue }`, with `WorkOnIssue::Opened { workspace: WorkspaceId, seed: bool }` and `WorkOnIssue::Refused { identifier: String, failure: Failure }`.
- `ControlResponse::Subscribed` gains `work_on_issue: Option<WorkOnIssue>` (`#[serde(default)]`): the update no app was connected to receive, held at most 60 s, handed to the next subscriber once.
- `PROTOCOL_VERSION` goes up by one, to 62.

### Client (`ensemblr-client`)

`Client::open_linear_issue(identifier, work_dir)`, `Client::linear_script()`, `Client::set_up_linear_script(replace)`; the control subscription's events carry `WorkOnIssue`.

### CLI (`ensemblr-cli`)

- `ensemblr linear open [--issue ID] [--work-dir DIR]`: the flags default to `LINEAR_ISSUE_IDENTIFIER` and `LINEAR_WORK_DIR`; an empty variable is absent, and a relative folder is made absolute first. It sends `OpenLinearIssue`, then brings the app forward: on macOS `open -a` on the `.app` bundle holding the CLI (always, which also raises a running app); on Linux, only when `shown` is false, the AppImage (`$APPIMAGE`, no arguments, trusted only when the CLI runs inside its `APPDIR`, so a Linear AppImage's variables never count) or the `ensemblr-app` beside the CLI, detached, without the AppImage variables or an inherited `LD_LIBRARY_PATH`. The daemon the CLI starts gets the same clean environment. Exit 0 when opened, 1 with the reason on stderr when refused.
- `ensemblr linear setup-script [--replace]`: sends `SetUpLinearScript` and prints the file's path and what it now holds. Without `--replace` it refuses to replace another program's command.

### Daemon (`ensemblr-daemon`)

`OpenLinearIssue`, in order:

1. Find the issue by identifier in every connected account, through the same lookup the `linear_*` control tools use (`control/ops/workspace/linear.rs` `find_issue`; move it where both reach it).
2. A live Workspace whose `Source::Issue` tracker is this Linear issue: answer it, `created: false`, and send `Opened { seed: false }`.
3. The Project, among this Machine's live Projects: the one whose checkout holds `work_dir` (canonicalized), or whose Workspace's worktree does. Else the Projects whose `[linear] teams` name the issue's team (a Project without `[linear] teams` doesn't count here): exactly one wins.
4. Create through `SourceRequest::LinearIssue { account, issue }` (`workspaces/create.rs`, `integrations/trackers/seed.rs`), then send `Opened { seed: true }`.
5. Any refusal: send `Refused` and answer the failure.

Sending goes through the control feed's `broadcast` (`control/feed.rs`) to this Machine's own apps only: a Fleet app never gets it, never counts toward `shown` and never takes the hold. With no local follower, the update waits in a one-slot hold for the next local `Subscribe`.

`LinearScript` / `SetUpLinearScript` own `~/.linear/coding-tools.json` (the home directory is injectable, so tests never touch the real one):

- The entry: `{"path": <CLI>, "args": ["linear", "open"], "env": ["LINEAR_ISSUE_IDENTIFIER", "LINEAR_WORK_DIR"]}`. For a mounted AppImage, `path` is the AppImage file and `args` start with `"cli"` (`packaging/appimage/AppRun.ensemblr`). For an AppImage running unpacked (no FUSE), `path` is `/usr/bin/env` and `args` are `["APPIMAGE_EXTRACT_AND_RUN=1", "NO_CLEANUP=1", <image>, "cli", "linear", "open"]`, so the CLI neither needs FUSE nor deletes a running app's extraction; the older `--appimage-extract-and-run` form reads as Ensemblr's, to be updated. Otherwise `path` points to the CLI beside the daemon: `Contents/MacOS/ensemblr-cli` in the Mac bundle (ADR 0231), or `ensemblr` in a Nix or developer build. Find how the updater already knows the AppImage's path and reuse it.
- An Ensemblr command is one whose `args` start with `linear open` or `cli linear open`, or one of the FUSE-free forms above.
- Writing keeps every other key and every other field order Linear wrote (`serde_json`'s `preserve_order`, declared on the daemon), writes nothing when the entry already matches, copies the old file to `coding-tools.json.bak` only when it replaces another program's command, refuses that without `replace`, creates `~/.linear/` when missing, writes atomically (temp file and rename), and refuses `Unreadable` with `linear_script_unreadable`.

### App (`ensemblr-app`)

- `WorkOnIssue::Opened`: select the Workspace once it is live in the store (the feed may bring it after the update), unfold its Project, raise the window (`cx.activate(true)` and the main window's activation; open the main window if none is open), and with `seed` call `issue_seed` and `seed_draft` as `state/trackers.rs` `create_issue` does. A held update from `Subscribed` goes the same way.
- `WorkOnIssue::Refused`: raise the window and show the reason as the app shows other refusals, worded per failure code, in all eleven languages.
- Settings › Integrations › Linear: a row, **Work on issue from Linear**. Its prose says that Linear's **Work on issue → Custom script** opens the issue here, and that **Custom script** must be turned on in Linear's settings (a link to `https://linear.app/settings/account/code-and-reviews/coding-tools`). Its state and button by `LinearScriptState`: Missing → **Set up**; Ensemblr → set up, **Set up again**; OtherEnsemblr → **Update**; Other → **Replace**, after a confirmation naming the other command and the backup; Unreadable → the reason, no button. A path shows in the row's plain prose; the row has no command box. **Replace** asks first, and only its accepted confirmation sends `replace: true`. Every other write (the other buttons) goes out with `replace: false`; a `linear_script_other_command` answer re-reads the row and asks the same question.
- No command of its own: the first version had **Set Up Linear Work on Issue…** in the command table, and **Integrations…**, which opens the pane holding the row, replaced it with **Connect Linear…** and **Add Infisical Machine Identity…** once Kaneo came (2026-12-21).
- `WorkOnIssue` from another Environment's feed is ignored: only this Machine's daemon opens a Workspace here.
- Every word through the Fluent catalogues, eleven languages; new scenes in `just ui-snapshots` for each row state.

### Docs

- `docs/guide/ensemblr/integrations.md`: a **Work on issue from Linear** section under Linear: setting it up (both ways, and Linear's own toggle), what happens, how the Project is chosen, what a refusal looks like, Linux.
- `docs/guide/ensemblr/cli.md`: `ensemblr linear open` and `ensemblr linear setup-script` in the Integrations section.

## Work

- **Step A (Codex, contract):** the protocol and client types above, compiling, with serde round-trip tests; `PROTOCOL_VERSION` bumped. Committed alone.
- **Step B (Codex, non-UI):** the daemon's handling and the file writer, the CLI commands, their tests.
- **Step C (Claude, UI):** the app's handling of `WorkOnIssue`, the Settings row and the command, the strings, the snapshot scenes, the guide's two pages.
- **Review:** a council (Claude and Codex) over the whole diff, fixed until both are satisfied.

## Done when

- **Daemon tests**, against the fake Linear server and temporary homes: the issue found and the Workspace created and seeded; reopened when one is live; the folder match, by checkout and by worktree; the teams fallback with one, none and several; not connected, not found and in two accounts; the hold handed to the next subscriber and dropped after 60 s; the file missing, Ensemblr's, another Ensemblr's, someone else's (replaced, backup kept, other keys kept) and not valid JSON (refused, untouched).
- **CLI tests**: the flags and their environment defaults, an empty variable as absent, the exit codes.
- **App tests**: `#[gpui::test]`s for an `Opened` before and after the Workspace is live, with and without `seed`, and a `Refused`; the Settings row in each state.
- **Shared gates:** `just check` on Linux (`just linux-check`) and macOS; `just ui-snapshots` for the new scenes; every catalogue test.
- **By hand:** **Work on issue → Custom script** in Linear opens the issue in Ensemblr with the app running and with it quit, on macOS and on Linux.
