# Phase 19: Environments and the Fleet

- Linear: [TSC-408](https://linear.app/theswisscheese/issue/TSC-408)
- Milestone: M8 Environments
- Depends on: [phase 16](phase-16-workspace-sync.md), whose sync it removes, and [phase 18](phase-18-macos.md)
- ADRs: 0105, 0108, 0116, 0125, 0127, 0189, 0190, 0191, 0192, 0193
- Superseded here: ADR 0113, and the Workspace lease and Bundle parts of ADR 0123
- Crates:
  - Ensemblr: `ensemblr-daemon`, `ensemblr-protocol`, `ensemblr-client`, `ensemblr-core`, `ensemblr-app`, `ensemblr-cli`, `ensemblr-bench`
  - Shared: `ensemblr-secrets`. `ensemblr-sync`, `ensemblr-server` and `ensemblr-crypto` stay as they are, for Concierge.
  - The Fleet's connection gets a crate of its own if no existing crate's doc comment covers it.

## Goal

The user sits at one Machine and works in Workspaces on any of their others. They create a Workspace there, drive its Sessions and terminals, review its diff and change that Environment's settings. A Workspace lives on one Environment and moves only when the user asks. Ensemblr no longer uses the Sync server.

## Work

The parts run in this order, and each ends with `just check` green for both apps.

- **A. Remove Workspace sync** (ADR 0189).
  - Remove from the daemon: the Account sign-in, the Workspace lease and its guard on requests (`lease::intercept` in `ops.rs`), Hand-over, idle Bundle parts, Orphaned refs, the push of this Machine's events to the Sync server, and Collaborators. The connection's outbox (`outbox.rs`), which every feed uses, stays.
  - Keep the code that builds and restores a Workspace bundle (`handover/bundle.rs`, `handover/git.rs`) and the code that restores transcripts and `.context/`, which part C needs. Give them a module that isn't named for the Hand-over, and cut their ties to the sync port.
  - Remove the sync types and calls from `ensemblr-protocol` and `ensemblr-client`, and the app's sync views, state and commands, with their rows in the command table.
  - Leave `ensemblr-sync`, `ensemblr-server` and `ensemblr-crypto` untouched. Concierge's sync and Collaborator tests stay green.
  - The user never signed Ensemblr in to a Sync server, so no data migrates. A store that has sync tables drops them in a migration.
  - Remove the bench's sync scenario (`run_sync_move`), and update `AGENTS.md` and the docs that describe the lease.
- **B. Several Environments in the app, over SSH** (ADR 0189, 0190, 0191).
  - **State.** The app holds one connection per Environment. Every Workspace, Session and Project id it keeps is qualified by its Environment: the client, `Prefs`, confirmations, modes, composers, the file and text caches, and notifications.
  - **The SSH route.** The user adds an Environment with a host, a user, and a key or a password. The app reaches the daemon's Unix socket through the login and starts the daemon if it isn't running. The app runs the system's `ssh`, which runs `ensemblr daemon pipe` on the other Machine (ADR 0193), and the client reaches a daemon through a `Dial`, so `UnixStream` stays out of its public types. An Environment is known by an id its daemon mints (ADR 0193). Passwords and passphrases stay in the keyring of the app's Machine.
  - **Unreachable and mismatched.** An Environment the app can't reach is one greyed row. A protocol mismatch says which side is older.
  - **Bytes in place of paths.** Chat pictures and video, image previews in review, avatars, Linear's upload images, Open in icons and the Project mark arrive as bytes. Files the user drops, picks or pastes are uploaded. Folder pickers browse the Environment's disk. This leaves alone the attachments whose `Attachment::path` holds a reference instead of a file, such as a terminal's id (`apps/ensemblr/crates/ensemblr-app/src/model/chat/composer/shell.rs`).
  - **One Project, one Board.** Clones with the same git remote show as one Project. The Board marks each Workspace with its Environment.
  - **New Workspace.** `+` creates the Workspace on the Environment last used for the Project, or on the app's own. The composer of an untouched Workspace has an Environment picker that lists every Environment the app has, by its Machine's name, with unreachable ones greyed. Picking one creates the Workspace there and removes the empty one. A Project that isn't there yet is cloned first: the composer shows one line with a spinner and Cancel while it clones, and why it stopped if it fails. "Create from…" lands in the same composer. Since ADR 0263, Create from… and the Issues view's picker list every Environment too, and clone the Project there before they make the Workspace.
  - **Settings.** Settings names the Environment it is editing beside each pane's title and edits that Environment's own settings, greying the ones only the app reads. "Copy settings to…" writes them to another.
  - **Sign-ins.** Linear's OAuth callback arrives through the app when the Environment is on another Machine. A copy action sends a Linear, Infisical or `gh` sign-in to another Environment. Check first whether Linear rotates a token on refresh, and whether `claude` and `gh` can sign in from a terminal on a headless server.
  - **Open in.** For a Workspace on another Machine it starts the editor on the user's Machine through the editor's SSH mode (VS Code, Cursor, Zed). It is hidden for other editors, and when the app has no SSH details for that Environment and its Fleet member reported neither a hostname nor an IPv4 address; a member learned from the Fleet's list is opened by those, with `ssh`'s own user.
  - **Open :PORT.** For a Workspace on another Machine, the dock's Open :PORT opens the run script's port at the host Open in uses for that Machine, or at `localhost` when the app has no host for it. A dev server that listens only on its own loopback can't be reached that way; forwarding the port to this Machine comes later.
  - **Headless.** A package of the daemon and the CLI without the app, run as the user's service, with its Nix output and module. The "daemon down" screen and the CLI's log tail read a local file today; for another Machine they ask the daemon, or say the Environment can't be reached.
- **C. The Move** (ADR 0189).
  - "Move to…" on a Workspace picks the target Environment. It is refused while a turn, a queued message, a script or a compute-queue job runs there.
  - The source builds the Workspace bundle. The bundle, `.context/` and the Sessions' transcripts travel through the app to the target.
  - The target clones the Project if it is missing, restores the worktree with the WIP as unstaged changes, restores the checkpoint refs, and puts each transcript where its Harness looks for it.
  - The source archives its copy once the target confirms. A Move that fails leaves the source live and removes what the target had started.
  - Before a Move, the app warns when a Session's Harness isn't signed in on the target.
- **D. The Fleet** (ADR 0190).
  - Step 0 writes an ADR for the handshake, its cipher and the port, using crates `deny.toml` accepts.
  - Each Machine has a key in its keyring. Each Environment keeps the list of the Fleet's Machines, and an app and an Environment compare lists when they connect.
  - "Add to my Fleet" on an Environment added over SSH, and removing a Machine from any Machine in the Fleet.
  - An Environment listens once its Machine has joined, on every interface by default. A setting narrows that to chosen addresses or turns it off.
  - An Environment reports the addresses of its interfaces, the user can add a hostname, and the app uses the first address that answers.
  - `ensemblr fleet` in the CLI lists and removes Machines and shows addresses, for a headless Machine.
- **UI.** New actions go into the command table, so the macOS menu bar stays complete.

## Not in this phase

- The phone app, the router that carries its connection, and joining a Fleet by a typed code.
- An agent starting work on another Environment, and the Ensemblr Bridge reaching past its own Machine.
- A window of compatible protocol versions.
- A cache of an unreachable Environment's Workspaces.

## Done when

- **No sync left.** Ensemblr's crates no longer depend on `ensemblr-sync` or `ensemblr-server`, and Concierge's sync and Collaborator suites pass unchanged.
- **Two Environments.** In an integration test, two daemons run in temp dirs and one client reaches both, the second through a forwarded socket. It lists both, creates a Workspace on the second, runs a fake-harness turn there, reads a picture as bytes and uploads an attachment.
- **Picker.** Switching Environment on an untouched Workspace leaves exactly one Workspace, on the Environment picked. After a message the picker is gone.
- **Move.** A fake-harness turn edits files and leaves some uncommitted. After a Move the target has identical files, branch, checkpoint refs and Session, its next turn resumes that Session, and the source's copy is archived. A Move started while a turn runs is refused. A Move that fails halfway leaves the source live.
- **Fleet.** Two Machines join through the SSH route and the app reaches both over the Fleet's connection. A caller with an unknown key is dropped at the handshake, a removed Machine is refused, and a third Machine that joins through one member reaches both.
- **Versions.** An app and a daemon on different protocol versions refuse each other on both routes, and the app names the older side.
- **Headless.** The daemon and CLI package runs with no display and no Secret Service, on the file store the user accepted.
- **Shared gates.**
  - `nix develop -c just check` is green for both apps, and `just mac-check` passes on the Mac.
  - `just bench` is within every ADR 0108 budget, with the summary in `docs/plan/ensemblr/bench/phase-19.md`. The app's budgets hold with two Environments connected.
- **UI checks.**
  - Every new view went through the `design-taste-frontend` skill, and its findings are fixed.
  - `just ui-snapshots` covers those views at the minimum size, 1280x800, 1440x900, 1920x1080 and 2560x1440, in light and dark, with Linux and macOS chrome.
- **Isolation.** Tests run in temp dirs. SSH in tests stays on loopback with keys made for the test, and nothing reads the user's `~/.ssh`, `~/Ensemblr` or `~/.config/ensemblr`.
- **Linear issue.** TSC-408 is In Review, never Done, with a comment listing what's done, the bench numbers, the snapshot paths and the assumptions made.
