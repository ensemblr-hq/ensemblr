# Ensemblr

A desktop app for macOS and Linux that runs coding agents in isolated git worktrees, many at once, and lets the user review and ship their work. It is Concierge's sibling app and shares its core crates (ADR 0102).

Harness is defined in the root `GLOSSARY.md` and means the same here. Account, Sync server and Collaborator are Concierge's alone: Ensemblr has none of them (ADR 0189). Where a word means something else in Concierge, the entry says so. Use these terms exactly in prose and identifiers.

## Language

### Code and workspaces

**Product**:
The Channel and update ownership compiled into one Ensemblr build. The daemon reports it to clients; runtime environment variables cannot change it.
_Avoid_: Edition, Distribution

**Channel**:
The identity an Ensemblr build installs under: its app id, paths, variables, service and keyring name. There is one, Release. A checkout's own build keeps to scratch places and never updates itself (ADR 0218).
_Avoid_: Environment, Update track

**Machine**:
One of the user's computers. It runs an Environment, the app, or both: a laptop both, a headless server only an Environment. It is the computer the root glossary calls a Machine; what that entry says about Accounts is Concierge's.
_Avoid_: Device, Node, Peer, Host

**Environment**:
One Ensemblr daemon and the Projects and Workspaces it holds. A Machine with Ensemblr installed hosts one, and none when it runs only the app.
_Avoid_: Server, Host, Node, Instance

**Fleet**:
One user's paired Machines. A Machine joins once, through any Machine already in the Fleet, and its app then reaches every Environment there. The Fleet shares its Linear, Kaneo and Infisical accounts, its Secret rows and the picked Issue links of each repository, and a Machine that leaves forgets them (ADR 0259, 0278). Its list also says which Machine runs each repository's Automations and which teams, projects and repositories its Issue pickups take issues from (ADR 0316).
_Avoid_: Group, Mesh, Cluster, Account

**Project**:
A codebase Ensemblr tracks, which Workspaces are cut from. Each Environment that works on it keeps its own clone, and the app shows clones with the same git remote as one Project. Concierge's Project is a different thing, a group of Tasks; the two never meet in one crate.
_Avoid_: Repo entry, App folder

**Parent repository**:
The repository a Project's own was forked from, as the forge says. A pull request from it asks nothing (ADR 0272).
_Avoid_: Upstream (a branch has one of those), Source repository

**Workspace**:
One stream of work on a Project: a root worktree with its own branch, any child worktrees, and its sessions, terminals and review path. It lives on one Environment.
_Avoid_: Tab, Chat, Copy, Checkout

**Root worktree**:
A Workspace's own worktree. Its Owned branch is the one that merges into the Base branch (ADR 0205).
_Avoid_: Main worktree (git's word for the Project's checkout), Parent

**Child worktree**:
A worktree a root Session or the user cuts from the root worktree's HEAD for one stream of agent work. Its Sessions work only there, and it merges back into the root worktree's branch, never into the Base branch (ADR 0205, 0206).
_Avoid_: Sub-workspace, Child workspace, Lane

**Merge back**:
Moving a child worktree's work into the root worktree as a merge commit, then removing the child. A conflict refuses it and changes neither side.
_Avoid_: Integrate, Land

**Base branch**:
The branch a Workspace merges into. It means the merge target and nothing else.
_Avoid_: Parent branch, Source branch

**Owned branch**:
The branch a Workspace's record names, normally the one checked out in its worktree (ADR 0243 says what an agent is told when they differ). A Workspace either cut it fresh or adopted an existing one. A pull request from another repository always cuts (ADR 0272). It never deletes or renames a branch it didn't cut.
_Avoid_: Feature branch, Workspace branch

**Board**:
The view of every Workspace in five columns: Backlog, In progress, In review, Done and Canceled. Backlog also shows tracker issues that no Workspace exists for yet. Nothing on the Board is written back to the tracker.
_Avoid_: Kanban, Dashboard

**Move**:
Sending a Workspace to another Environment because the user asked: its Workspace bundle and its Sessions. The Workspace then lives there, and the copy left behind is archived.
_Avoid_: Hand-over, Move here, Transfer, Sync, Migrate

**Workspace bundle**:
The git bundle that carries a Workspace's unpushed commits, uncommitted and untracked files, and checkpoint refs in a Move.
_Avoid_: Snapshot, Archive, Bundle part

**Locked**:
An archived Workspace that bulk deletion must leave in History. Restoring it clears the lock.
_Avoid_: Protected, Kept, Pinned

### Agents

**Harness**:
As in the root glossary: the agent CLI the daemon drives. In Ensemblr that is Claude Code, Codex, Pi or Muse Code, all equals (ADR 0110, 0324).
_Avoid_: Agent runtime, Runtime, Provider

**Shared memory**:
What agents have learned about the user and their work and keep for every later Session, whichever Harness or Machine: one memory per thing, each with a name, a type, a one-line description and a text, kept for all repositories or for one. The user turns it on and off. A Harness's own memory is off while it is on. A Concierge Task is told the ones kept for all repositories when it starts, and saves none. Concierge's Memory is a Project's and is something else.
_Avoid_: Knowledge, Notes, History, Auto memory

**Unfiled memory**:
A memory brought in from a Harness's own files whose folder fits no one repository. No Session reads it until the user moves it to all repositories or to one.
_Avoid_: Orphan, Lost memory

**Session**:
A saved conversation with one Harness in a Workspace, pinned to that Harness for its whole life.
_Avoid_: Chat, Thread, Conversation

**Chat tab**:
The tab in the centre region that shows one Session. A Workspace can have any number.
_Avoid_: Conversation tab, Agent tab

**Tab group**:
An Orchestrator's chat tab followed by its sub-agents' tabs, depth first. A sub-agent's tab shows only its Manager or Leaf icon until it is the open tab, and can't be closed while it works (ADR 0160).
_Avoid_: Tab cluster, Stack

**Agents panel**:
The right panel's Agents tab: every open and recently closed Session of the Workspace in its delegation tree, with its state, model, context and last line (ADR 0160). The panel opens on it.
_Avoid_: Agent tree, Hierarchy view

**Session summary**:
A title and text an agent records about its Session with `set_summary`. The daemon saves it in the Workspace's worktree as `.context/summaries/<session id>.md`, one file per Session, and a later chat of the Workspace can attach it from the composer's attach menu or from an empty chat's suggestions (ADR 0162). On the wire a saved one is a `SavedSummary`. The protocol's older `SessionSummary` is something else: a Session's state row.
_Avoid_: Chat summary, Recap

**Text generation model**:
The model the daemon asks for a Session's title, apart from the Session's own model. Unset, it is a small model a ready Harness offers: Claude Code's Haiku, then Codex's smallest, then a small Pi model (ADR 0147). On a computer with only Muse Code it is Muse's Ember model.
_Avoid_: Title model, Summary model

**Session branch**:
A Session forked from an earlier point of another, keeping the original's history.
_Avoid_: Fork, Copy

**Orchestrator**:
A root Session that delegates work to others, at depth 0.
_Avoid_: Parent, Lead agent

**Manager**:
A Session at depth 1 that may start and steer only the fresh Leaves it owns.
_Avoid_: Sub-orchestrator

**Leaf**:
A Session at depth 2, or any sub-agent whose lineage can't be proven. It does work and delegates nothing.
_Avoid_: Worker, Child

**Promote**:
What the user does to make a Manager or a Leaf an Orchestrator. Its tab, read-only until then, gets a composer, and the Session that started it no longer owns it (ADR 0157).
_Avoid_: Take over, Detach

**Plan Mode**:
A per-chat mode in which the agent only reads and plans. It fails closed: a call the daemon can't classify is blocked. The plan is saved under `.context/plans/`.
_Avoid_: Read only (that is a Permission mode)

**AFK**:
A per-chat mode for when the user is away. Questions are refused with instructions to act on the best reading, and prompts that need a confirmation are approved automatically. It can't be on at the same time as Plan Mode.
_Avoid_: Autopilot, YOLO

**Delivery loop**:
What an agent under AFK does with a code change: plan, build, review, bring in the Base branch, open a pull request, watch its checks, and report. It never merges the pull request.
_Avoid_: Pipeline

**Permission mode**:
How far agents in a Workspace act without asking. There are three:

- **Workspace trusted** (the default): work inside the Workspace runs freely.
- **Approval required**: every write asks first.
- **Read only**: nothing writes.

_Avoid_: Access level (Concierge's term), Trust level

**Checkpoint**:
A private git ref recorded for each turn, under `refs/ensemblr/checkpoints/`, that the user can restore as unstaged changes.
_Avoid_: Snapshot, Save point

**Attachment**:
Anything pinned into a message: a file, a folder, a diff, an image, long pasted text, an issue, a review thread, a terminal selection, a link to a Linear issue, a Kaneo issue, a GitHub or GitLab issue, or a Pull request, another Session of the Workspace, a sub-agent's included, or the Dock terminal a Shell command runs in. Attachments keep the order they were added in. All but links, Sessions and terminals are stored by content in `.context/attachments/`; a link is its page's address, and a Session or a terminal is its id, which the agent reads it by.
_Avoid_: Chip, Upload

**Linked directory**:
A directory outside the Workspace that one chat may read.
_Avoid_: Mount, Grant

**Connector**:
An MCP server a Session's Harness loads: from the repository's `.mcp.json`, the user's own Claude Code, Codex or Muse settings, a plugin or claude.ai. Each has one setting for the Session alone: Allowed, Ask first or Off (ADR 0145). Unlike Concierge's, an Off Connector still starts; Ensemblr refuses its tools. Ask first asks the user before each call, in every Permission mode. On Codex the settings can't change, because Codex runs some tools without asking Ensemblr.
_Avoid_: MCP server (in the UI), Integration, Plugin, Tool

**Failure detail**:
The Harness's or provider's own words beside a failure's code: at most 4 KiB, control sequences stripped and the Workspace's secrets masked, with the HTTP status when one came. The app shows it only under a failure's Details; the code picks the sentence (ADR 0211).
_Avoid_: Error message, Raw error, Stack trace

**Restart**:
Ending a Session's Harness process, and the turn it runs, so the next message starts the Harness again with the same conversation. The user's action, from Not responding, a start block or the palette; never an agent's (ADR 0211).
_Avoid_: Kill, Reboot, Reset

### Terminals and review

**Dock**:
The lower region of a Workspace, with its Setup, Run and Terminal tabs.
_Avoid_: Panel, Console

**Shell command**:
A draft that starts with `!`. Send types the command into a new Dock shell, then sends the Session that terminal as an attachment for its agent to watch (ADR 0188).
_Avoid_: Bash mode, Bang command

**Setup script**:
The command a Project runs in each new Workspace. It is skipped while its fingerprint is unchanged.
_Avoid_: Install script, Bootstrap

**Run script**:
A named command from `.ensemblr/settings.toml`, started and stopped from the Dock.
_Avoid_: Task (Concierge's term), Job

**Compute queue**:
The app-wide set of slots that every heavy command goes through, from any path.
_Avoid_: Job queue, Build queue

**Automation**:
What a Project's `.ensemblr/settings.toml` has the daemon do on an interval, once the user turns it on for that Environment: run a command, or an Issue pickup. Its "last fired" time is when it last ran or skipped a due tick. Concierge's Automation is a saved Task definition; the two never meet in one crate (ADR 0250).
_Avoid_: Cron job, Schedule, Trigger

**Automation run**:
One run of an Automation, owned by its Project. A command's is a Compute queue job, and an Issue pickup's is not. Concierge's Run is a Task.
_Avoid_: Run, Job, Execution

**Issue pickup**:
An Automation that creates a Workspace from each ready Tracker issue and starts an AFK root Orchestrator in it (ADR 0275), or one of each for a whole Batch. Its Linear and Kaneo issues are those the repository's Issue links take, and a repository with none gets none. Turning it on approves its Ready marker, its prompt, the picked Issue links and the repository its forge issues come from (ADR 0280). A change to the marker, the prompt or the repository turns it off, and it runs only while the approved links are the ones picked. When one of its Sessions stops working without failing, the Project's pickups with another Ready marker run at once. A Workspace it made is archived once a run of its own finds none of its issues marked, if nothing in it works, would be lost or is the user's (ADR 0283).
_Avoid_: Dispatcher, Claim, Issue queue, Auto-assign

**Batch**:
The ready issues that one run of an Issue pickup with `batch = true` hands to one Session in one Workspace, at most 20 (ADR 0281). The Workspace lists them and holds them for that pickup until it is archived. It is linked to none of them.
_Avoid_: Bundle, Group, Issue set

**Ready marker**:
The name that makes a Tracker issue ready for an Issue pickup: a workflow status on Linear and Kaneo, a label on GitHub and GitLab.
_Avoid_: Trigger status, Ready state, Tag

**Automations Machine**:
The Machine of a Fleet that runs a repository's Automations: the default selected by the user, or the choice for that repository (ADR 0316). Pickups and commands move together. A repository without a git remote follows the default. A Machine that was selected before it is stopping until its own work has ended (ADR 0276). In code, `AutomationHost` is what one Environment answers about the selection and `fleet::runner` is the part of its daemon that enforces it. Neither is a name for this Machine.
_Avoid_: Runner, Leader, Primary, Host, Dispatcher

**Automation checkout**:
The daemon's checkout of a Project's Base branch at its remote tip, where Automations are read and run. It is a detached worktree of the Project's own clone, never the user's checkout or a Workspace's worktree.
_Avoid_: Automation clone, Automation worktree

**Factory**:
The plugin Ensemblr ships beside its own, with three skills that a person or an Issue pickup starts: `maintain` takes Tracker issues to pull requests, `build` turns one source into a whole app, and `adopt` installs the Repo contract.
_Avoid_: Software factory, Autopilot, Bot

**Pack**:
The Factory's definition of one stack: what to scaffold, its Gates and its Visual matrix.
_Avoid_: Template, Stack pack

**Repo contract**:
What a repository carries so the Factory can work in it: `AGENTS.md`, `GLOSSARY.md`, ADRs, `.out-of-scope/`, `.ensemblr-factory/verify.md` and `.ensemblr/settings.toml`.
_Avoid_: Scaffold, Boilerplate

**Gate**:
A named command in a Repo contract's `AGENTS.md` whose exit code passes or fails a change. It changes no file. The Control layer's gate on tool calls is a different thing and is written in full.
_Avoid_: Check (which is a Pull request's)

**Visual matrix**:
Every width, state and theme a UI change is captured in before it counts as done.
_Avoid_: Screenshot set

**Master issue**:
The Tracker issue the Factory files to hold the ready issues of a Batch, so that one pull request builds them. Its sub-issues are listed in its body.
_Avoid_: Epic, Parent issue, Umbrella issue

**Triage verdict**:
The Factory's answer for one triaged issue: `ready`, `needs a person`, `duplicate` or `out of scope`.
_Avoid_: Label, Outcome

**Review comment**:
A comment on a line of a Workspace's diff, written by the user, an agent or a reviewer on the Project's Forge.
_Avoid_: Note, Annotation

**Viewed mark**:
The mark a user puts on a file in Changes once they have read it. It holds only while the file's content is what they saw.
_Avoid_: Seen, Reviewed

**Close-out**:
What follows a Workspace's merged pull request, once: its card moves to Done, its linked issue closes, the issues its closing lines name close, the local Base branch fast-forwards, and the Workspace is archived if the setting says so.
_Avoid_: Cleanup, Post-merge

**Closing line**:
A line of a pull request's description that holds only a closing keyword, such as `Closes`, and Tracker issues. A merge completes each of them that the repository's Issue links name or that is a sub-issue of the linked issue (ADR 0300).
_Avoid_: Magic word, Closing keyword (the keyword alone)

### Forges

**Forge**:
The service a Project's code is hosted on and reviewed through: GitHub on `github.com`, or GitLab on gitlab.com or a self-managed host. A Project has at most one, decided from its `origin`, the hosts the user signed `glab` in to, and the `git.forge` setting (ADR 0239). A Project on any other host has none.
_Avoid_: Git provider, SCM, Remote (a git remote is something else), Host (alone)

**Forge CLI**:
The program the daemon reaches a Forge through: `gh` for GitHub, `glab` for GitLab. It keeps the user's sign-in; Ensemblr never stores the token.
_Avoid_: Client, Integration

**Pull request**:
A request on the Forge to merge a Workspace's branch into its Base branch. GitLab calls it a merge request, and the UI uses each Forge's own word. Code and the docs say pull request for both.
_Avoid_: Change request, PR (in prose; fine in identifiers and on screen)

**Merge request**:
GitLab's name for a Pull request, shown on screen for a GitLab Project, abbreviated MR. Its number is the project's iid, not GitLab's global id.
_Avoid_: MR (in prose), GitLab PR

**Check**:
One thing a Pull request's merge waits on: a GitHub check run or status, or a GitLab pipeline job, bridge or external status. Its group is GitHub's workflow or GitLab's stage.
_Avoid_: Job (alone), Build, CI step

**Probe**:
A cheap request between the daemon's full refreshes of a Pull request that only says whether something changed: a conditional request on GitHub, a request for recent changes on GitLab (ADR 0241).
_Avoid_: Ping, Heartbeat, Poll (the full refresh)

**Capability**:
A Forge feature the daemon found supported, unsupported or unknown for a host or project, such as approvals or merge trains on a self-managed GitLab. Unknown shows as unknown, never as passing.
_Avoid_: Feature flag, Tier

### Setup

**Setup wizard**:
The steps a new user goes through at first launch: how to start, a Harness, a Forge and a Tracker. Any step can wait, and Settings shows the wizard again.
_Avoid_: Onboarding, First-run wizard, Welcome screen, Setup (alone, which is a Workspace's Setup script)

**Setup check**:
One thing an Environment verifies on its Machine before work can start there, such as git, `gh`, a Harness or the root directory. It passes, passes with a warning, or fails. The Setup wizard and Settings → Diagnostics show the same checks.
_Avoid_: Prerequisite, Requirement, Health check

**Fix**:
A way out of a failed Setup check, offered with it. The user takes most of them: a command to copy, a page to open, a program to pick. An Install and a Sign-in are the two the daemon runs.
_Avoid_: Remedy, Repair, Action

**Install**:
A Fix in which the daemon runs a program's own installer after the user clicks (ADR 0199). It never needs an administrator password.
_Avoid_: Auto-install, Provisioning, Bootstrap

**Sign-in**:
A Fix in which the daemon starts a program's own sign-in after the user clicks and waits for it to end (ADR 0199). The program keeps the credential, which Ensemblr never sees. For `glab` the user runs the sign-in themselves, in a Dock terminal or a terminal of their own, for each GitLab host (ADR 0242). A token in the login shell's environment counts as signed in (ADR 0240).
_Avoid_: Login, Authentication, Auth

### Integrations

**Tracker**:
Where Tracker issues come from: Linear, Kaneo, or a Project's forge. Linear and Kaneo are reached through a Tracker account, and a forge through its own CLI.
_Avoid_: Issue source, Issue tracker, Integration

**Tracker account**:
A Linear account or a Kaneo account.
_Avoid_: Integration account, Tracker connection

**Issues view**:
The app's view where the user reads and edits the issues of every Tracker account and of every Project's GitHub or GitLab repository. A forge has no Tracker account.
_Avoid_: Linear view, Kaneo view

**Tracker issue**:
An issue in Linear, Kaneo, GitHub or GitLab. The Issues view lists it, and the Board's Backlog shows it until a Workspace is created from it or the user dismisses it. What Kaneo calls a task is a Tracker issue here. A GitHub or GitLab one is the same issue after its repository is renamed (ADR 0271).
_Avoid_: Ticket, Task, Backlog item, Kaneo task

**Linked issue**:
The Tracker issue a Workspace was created from. It names the issue's Linear organization, Kaneo organization, GitHub repository or GitLab project, never an Environment's account.
_Avoid_: Source issue, Attached issue

**Linear account**:
One Linear organization connected on an Environment. Every Environment of a Fleet has the same ones, whichever of them the user connected it on, and disconnecting it on one disconnects it on all (ADR 0259). Outside a Fleet each Environment has its own. It isn't Concierge's Account.
_Avoid_: Linear workspace, Linear connection

**Kaneo instance**:
One Kaneo server at its own address, either Kaneo's cloud or one that someone hosts themselves.
_Avoid_: Kaneo server, Kaneo host

**Kaneo account**:
One user of one Kaneo instance, connected on an Environment and shared with its Fleet as a Linear account is (ADR 0259). It reaches every Kaneo organization that user belongs to. It isn't Concierge's Account.
_Avoid_: Kaneo connection, Kaneo login

**Kaneo organization**:
What Kaneo calls a workspace: one team's people and Kaneo projects on one Kaneo instance.
_Avoid_: Kaneo workspace

**Kaneo project**:
One project of a Kaneo organization. Its key, such as `KAN`, numbers its issues the way a Linear team's key does. Always written with the prefix, since it is not a Project.
_Avoid_: Kaneo board

**Infisical account**:
A Machine Identity, Infisical's name for a client id and secret, added on an Environment to read projects' secrets. It is shared with the Fleet as a Linear account is (ADR 0259), and it reaches an Environment outside the Fleet only as a copy the user asks for (ADR 0191). Which account a Project uses is each Environment's own choice. It isn't Concierge's Account.
_Avoid_: Infisical login, Service token

**Secrets link**:
What ties a repository to one Infisical project, environment and path: the committed `[infisical]` block, or a detected `.infisical.json`.
_Avoid_: Infisical binding, Infisical config

**Issue link**:
A Linear team, Linear project or Kaneo project whose issues belong to a repository. The user picks a repository's Issue links in Settings, one list per tracker, and the committed `[linear]` and `[kaneo]` blocks are the default until they do. A repository with none takes every issue. Picked lists are shared with the Fleet (ADR 0278).
_Avoid_: Tracker binding, Team claim, Linked project

**Secret row**:
An environment variable whose value Ensemblr keeps in the keyring, set for the app, one Project or one Workspace. Only its name and length are shown again. The app's and a Project's rows are shared with the Fleet unless the user marks one "Only on this Machine"; a Workspace's never are (ADR 0259).
_Avoid_: Env secret, Secret variable

### Control

**Control layer**:
The daemon's loopback server through which agents drive Ensemblr with its control tools (ADR 0111, 0122).
_Avoid_: API, Agent API

**Origin**:
Who is calling the Control layer, decided by the token alone. It is an agent's Session, a Workspace's terminals, the Concierge, which is a Concierge Task whose token the Bridge token minted, the Bridge token itself, or an `automation` Origin, one Automation run scoped to its Project (ADR 0251).
_Avoid_: Caller identity, Client

**Ensemblr Bridge**:
How the Concierge app supervises repository work in Release Ensemblr on the same Machine. A Concierge Task with the Ensemblr Connector on drives only its Linked Ensemblr Projects through the Control layer, and delegates changes in Ensemblr's root to Ensemblr's agents (ADR 0180).
_Avoid_: Concierge Bridge, Concierge integration, Built-in Concierge

**Linked Ensemblr Project**:
An Ensemblr Project the user links to a Concierge Project or Task so the Task can drive it through the Ensemblr Bridge. A Task reaches the union of its Project's links and its own; an Automation's Runs take their Project's links.
_Avoid_: Connected repository, Allowed Project

**Bridge token**:
The token in Ensemblr's control file, which only the Concierge daemon reads. It lists Projects for linking, mints, renews and releases Concierge Task tokens, permits exact settings writes and takes messages agents send Concierge (ADRs 0126 and 0180).
_Avoid_: Concierge token, Control file token
