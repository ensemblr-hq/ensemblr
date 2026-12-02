# Linear's Work on issue opens a Workspace through the CLI

Linear's desktop app can hand an issue to a local program: **Work on issue → Custom script** runs the command in `~/.linear/coding-tools.json` under the key `openIssue` (`path`, optional `args` with `{{variable}}` templates, and `env`, a list of the `LINEAR_*` variables to pass). Linear passes the issue's identifier, its suggested branch, the folder the user picked (`LINEAR_WORK_DIR`), a prompt it wrote, and a few more. The user wants that menu item to open the issue in Ensemblr, the way dragging it out of the Backlog does.

## Decision

**The `ensemblr` CLI is the script.** `ensemblr linear open` reads `LINEAR_ISSUE_IDENTIFIER` and `LINEAR_WORK_DIR` (or `--issue` and `--work-dir`) and sends one request, `IntegrationsRequest::OpenLinearIssue`, to this Machine's daemon. The daemon owns everything after that (ADR 0105).

**The daemon finds the issue, then the Project.**

1. It looks the identifier up in every connected Linear account. None or two is a refusal, as the `linear_*` tools refuse (phase 14).
2. A live Workspace already created from that issue is opened again; no second one is made.
3. Otherwise the Project is the one whose checkout, or one of whose Workspaces' worktrees, holds `LINEAR_WORK_DIR`. Without a match, it is the one Project whose `[linear] teams` name the issue's team. None or several is a refusal that names them.
4. The Workspace is created through `SourceRequest::LinearIssue`, so its branch, its name, its team check and its link to the issue are the Backlog's.

**The app opens it with the issue in a draft.** Nothing is sent to an agent. The daemon tells the app over the control subscription, with `ControlUpdate::WorkOnIssue`: `Opened { workspace, seed }` selects the Workspace, raises the window and, for a new Workspace, puts the issue in a new draft (`IssueSeed`), as the Backlog does. `Refused { identifier, failure }` says why in the app, because Linear doesn't show what a script prints. Only this Machine's own apps get it. An app on another Machine of the Fleet follows the same feed, but a Workspace here is no business of its window. When no local app is connected, the daemon keeps the last update for 60 seconds and hands it to the next local app that subscribes. The CLI then starts the app: `open -a` on the bundle on macOS, which also brings a running app forward, and the AppImage or the app binary beside it on Linux. The CLI trusts `APPIMAGE` only when it runs inside that image, and starts the app and the daemon without the AppImage variables or `LD_LIBRARY_PATH`, because the user's Linear port may itself be an AppImage whose variables the CLI inherits.

**Ensemblr writes Linear's file when asked.** A button in Settings › Integrations › Linear and `ensemblr linear setup-script` ask the daemon to write the `openIssue` entry. It keeps every other key in Linear's order and refuses a file that isn't valid JSON. An entry that already matches is left alone. Replacing another program's command asks the user first: the daemon refuses it unless the request says `replace`, and then copies the old file to `coding-tools.json.bak`. Ensemblr's own entries never overwrite that copy, so the user's command stays recoverable. The entry points at this install's CLI with `"args": ["linear", "open"]` and `"env": ["LINEAR_ISSUE_IDENTIFIER", "LINEAR_WORK_DIR"]`. A mounted AppImage writes the image as `path` and `["cli", "linear", "open"]` as `args`. An AppImage running unpacked, on a machine without FUSE, writes `/usr/bin/env` as `path` and `["APPIMAGE_EXTRACT_AND_RUN=1", "NO_CLEANUP=1", <image>, "cli", "linear", "open"]` as `args`: Linear's `env` list can only pass `LINEAR_*` variables, and `NO_CLEANUP` keeps the CLI from deleting the extracted files of an Ensemblr app already running from the same image. Settings shows whether the entry is missing, Ensemblr's, an older Ensemblr's path, someone else's command, or unreadable.

**Ensemblr ignores the rest of what Linear passes.** Its prompt repeats the issue, which the draft already attaches with its details in the per-turn preamble. Its branch name follows the user's Linear settings, while every Ensemblr Workspace follows `git.branchPrefix`. A pull request comment id has nowhere to go yet.

## Considered options

- **Start the agent at once with Linear's prompt**, as Linear's built-in Claude Code and Codex options do. The user chose the draft: they pick the model and press Send.
- **A URL scheme** (`ensemblr://`). Linear's custom script runs a program, not a URL, and a scheme needs registration on both platforms for no gain here.
- **Pass the request through the app's single-instance socket.** That puts behaviour in the app and needs a second path when the app isn't running.
- **Add the folder as a new Project** when nothing matches. The user chose the `[linear] teams` fallback and a refusal.

## Consequences

- `PROTOCOL_VERSION` goes up by one, to 62: `OpenLinearIssue`, `LinearScript`, `SetUpLinearScript { replace }`, `ControlUpdate::WorkOnIssue`, the `Subscribed` answer's held update and six integrations failures are new.
- Linux is supported as fully as macOS. Linear ships no Linux app, but the user runs a Linux port of it that reads the same file and runs the same command. On Linux the app raises its own window when it is already running; a compositor that refuses focus to a window that didn't ask for it may only mark it as wanting attention.
- A developer build that writes the file points Linear at that build's CLI. Settings shows it as another Ensemblr path until the installed app writes it again.
