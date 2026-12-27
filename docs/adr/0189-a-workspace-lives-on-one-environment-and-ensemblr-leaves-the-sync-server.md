# A Workspace lives on one Environment, and Ensemblr leaves the Sync server

Supersedes ADR 0113 and the Ensemblr half of ADR 0123, and amends ADR 0105. Amended by [ADR 0287](0287-removing-a-repository-removes-every-clone-the-app-is-connected-to.md): the app removes every clone behind a repository's row.

Phase 16 let a Workspace follow the user from Machine to Machine through the Sync server. One Machine held its lease, and the code crossed as Bundle parts (ADR 0113, 0123). On 2026-11-14 the user asked for something else: to start a Workspace on another computer from the one they sit at, mostly to run heavy work on a server, and to configure that computer from any of the others. They never set up a Sync server for Ensemblr, so nothing has to migrate.

## Decision

**An Environment is one Ensemblr daemon and the Projects and Workspaces it holds.** A Machine is one computer, and it runs an Environment, the app, or both. A laptop runs both, a headless server only an Environment, and later a phone only the app. A Machine with two Channels installed hosts two Environments. The desktop app always has an Environment of its own.

**A Workspace lives on one Environment, and nothing replicates.** Its worktree, Sessions, terminals and history stay with that Environment's daemon. The app on another Machine connects to that daemon and drives the Workspace live. When an Environment can't be reached, the app shows it as one unreachable row and lists none of its Workspaces. It keeps no copy of their names or transcripts.

**The app holds one connection per Environment.** The Environment on its own Machine is one of them, over the Unix socket as before (ADR 0105). Every Workspace and Session id the app keeps is qualified by its Environment. Daemons never talk to each other, so an agent stays inside its Environment, and the Ensemblr Bridge still reaches only the Environment on Concierge's Machine (ADR 0180). ADR 0190 says how an app reaches an Environment on another Machine.

**The app shows one Project and one Board across Environments.** Clones with the same git remote are one Project in the app. The Board holds the Workspaces of every Environment the app reaches, each marked with its Environment. A Project with no remote exists on one Environment only.

**A new Workspace starts on the Environment last used for its Project.** The first time, and whenever that Environment can't be reached, it starts on the app's own. `+` still creates the Workspace at once, so its setup script starts before the user types. While the Workspace is untouched, with no message sent and no file changed, its composer has an Environment picker. Picking another Environment creates the Workspace there and removes the empty one. If the Project isn't on that Environment yet, its daemon clones it from the remote first. After the first message the picker is gone.

**A Workspace changes Environment only by a Move the user asks for.** The source builds a Workspace bundle: the commits origin doesn't have, a WIP commit of the uncommitted and untracked files, and the checkpoint refs. The bundle, `.context/` and the Sessions' transcripts travel through the app, which is connected to both Environments. A Move is refused while a turn, a queued message, a script or a compute-queue job runs in the Workspace. Afterwards the Workspace lives on the target, and the source keeps its copy archived until the user deletes it. Gitignored files, terminals and running processes don't move, as before.

**Settings belong to one Environment.** Every setting already goes through daemon requests, so the app can edit any Environment it reaches, and Settings says which one it is editing. "Copy settings to…" writes one Environment's settings to another when the user asks. Nothing else copies them.

**The Sync server, the Account and Collaborators leave Ensemblr.** Ensemblr's daemon no longer signs in to a Sync server. The Workspace lease, Hand-over, Move here, Bundle parts, idle parts and Orphaned refs go, with the code and the views behind them. The code that builds and restores a Workspace bundle stays for the Move, and the event log stays as the daemon's own store. `ensemblr-sync`, `ensemblr-server` and `ensemblr-crypto` stay in `crates/` for Concierge, whose Sync server, Accounts, Published copies and Collaborators don't change (ADR 0065).

## Considered options

- **Keep the lease and the Sync server, as ADR 0113 has them.** A Workspace can then follow the user while its first Machine is off. It costs a server to run and a copy of every Workspace on every Machine, and it still can't run work on a Machine the user isn't at.
- **Replicate the log directly between Machines.** That is ADR 0009 again: both Machines must be online before a change crosses, and the lease and its conflicts stay.
- **The app talks only to its own daemon, which relays to the others.** The app would keep one connection. Each daemon would have to forward the whole protocol, terminals included, and a Machine with no Environment, such as a phone, couldn't take part.
- **A read-only cache of the Workspaces an app has opened.** The user could read a transcript while its Environment is away. The user chose to keep nothing.
- **No Move.** Pushing a branch and adopting it elsewhere carries committed code. The user wanted uncommitted work and Sessions to cross too.
- **Nothing is created until the first message is sent.** Switching Environment would then waste nothing. The setup script would lose its head start, and the Dock and the file views would be empty until the user sent.

## Consequences

- A Workspace on a Machine that is off can't be opened or continued anywhere else.
- The app's state assumed one daemon: one client, and caches, confirmations and notifications keyed by ids alone. All of it now has to hold several.
- About eight answers in the protocol carry an absolute path that the app reads from its own disk: chat pictures, image previews in review, avatars and icons. Each has to send its bytes instead, and a file the user drops or pastes has to be uploaded, before an Environment on another Machine works.
- Folder pickers have to browse the Environment's disk, since a path picked on the app's Machine means nothing there.
- Switching Environment in the picker throws away one empty worktree and whatever its setup script had started.
- A Move is sized by the work that isn't on origin, and it crosses two connections, so it is slower than a direct link between the two daemons would be.
- A Workspace that depends on a gitignored file, such as `.env`, needs it on the target too, or the value comes from Infisical.
- ADR 0125's rule that a Machine's accounts never sync still holds. ADR 0191 adds a copy the user asks for.

Update (ADR 0259): the daemons of a Fleet share its accounts and Secret rows directly, as they already pass on its list (ADR 0195). They still exchange nothing about Workspaces or Sessions, and an agent still stays inside its Environment.

Update (ADR 0276): in a Fleet, automations run only on the one Machine the user selects, and the daemons pass that selection on with the Fleet's list. An automation's switch still belongs to one Environment.
