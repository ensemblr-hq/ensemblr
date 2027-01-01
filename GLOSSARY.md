# Concierge

A desktop app for macOS and Linux that gives Claude work outside of code repositories. Some of it is a quick question, some of it happens in a folder of files, and some of it runs by itself on a schedule or after an event.

## Language

### Work

**Task**:
One piece of work given to Claude: a conversation and whatever it produces. Chat, Cowork and Automation are all built from Tasks.
_Avoid_: Session, Thread, Conversation, Job

**Chat**:
A Task with no Folder attached.
_Avoid_: Quick ask, Question

**Cowork task**:
A Task with a Folder attached, so Claude can work with the files in it: read and write them, or only read them in a Read only Folder.
_Avoid_: Project, Workspace

**Folder**:
A directory on disk that the user has given a Task access to. It is a path on the Machine that attached it. Another Machine of the Account maps it to a path of its own, or runs without it. Each Folder is Read and write or Read only.
_Avoid_: Workspace, Project, Directory, Root

**Read only**:
A Folder Claude can read and never change, through its tools or a shell, at every Access level. A Folder is Read and write unless its Project or its Task made it Read only. A Task can make one of its Project's Folders Read only for itself, but never make one the Project keeps Read only writable.
_Avoid_: Locked, Protected, Write-protected

**Project**:
A named group of Tasks that share Folders, Instructions and Memory. A Task in a Project gets all three and can still attach more Folders of its own. Projects are optional; a Task can stand alone.
_Avoid_: Workspace, Space, Collection

**Instructions**:
Standing guidance every Task of a Project follows, whichever Harness it runs on: the Project's `CLAUDE.md`.
_Avoid_: System prompt, Rules, Context

**Memory**:
What the Tasks of a Project have learned and keep for the next ones, whichever Harness wrote it: one Markdown file per thing remembered, and an index. Each Project has one, which the daemon keeps and every Harness reads and adds to. A Task outside a Project has none. Ensemblr's own is its Shared memory, in `apps/ensemblr/GLOSSARY.md`, which a Task is told when it starts and only reads, and only what is kept for all repositories.
_Avoid_: Knowledge, Notes, History

**Skill**:
Instructions for a kind of work that a Task loads when the work comes up, written as a `SKILL.md`. A Concierge Skill is one of Concierge's own: every new Task gets it, on every Harness, beside that Harness's own skills, and it reaches the other Machines of the Account it lives in. The user adds, edits, turns on and off and deletes Concierge Skills in Settings. A Harness's own skills, such as those in `~/.claude/skills`, stay that Harness's.
_Avoid_: Plugin, Recipe, Command, Tool

**Scratch**:
The private directory every Task gets for the files it makes. It isn't a Folder, because the user never granted it.
_Avoid_: Temp dir, Sandbox, Outputs folder

**Output**:
A file that a Task created or changed. It shows up in the Task's file list, unless it is a Work file.
_Avoid_: Artifact, Deliverable, Result

**Work file**:
A file a Task created or changed in a hidden folder, or in a `node_modules` or `__pycache__` folder, of its Scratch or one of its Folders. Most are in the Scratch's work folder, `.work`, where Claude keeps the snapshots, logs and one-off scripts only it needs. A Work file isn't an Output: the history leaves it out, and the Outputs panel lists it apart, folded.
_Avoid_: Temp file, Intermediate file, Hidden Output

**Attachment**:
A file the user added to one message. Claude gets a copy in the Task's Scratch, so it can read it at every Access level. An Attachment isn't an Output.
_Avoid_: Upload, Enclosure

**Mention**:
A file named in a message with "@", picked from what the Task can reach: its Folders, its Project's directory, its Scratch and its Outputs, and the home directory at Home access and Full access.
_Avoid_: Reference, Tag, Link

**Harness**:
The agent program a Task's turns run on: Claude Code, Codex, Pi or Muse Code. Pi brings every other model provider, such as Mistral, Gemini or a local model. A new Task starts on the one set in Settings, and the user can switch it until the first message. After that it never changes, because one program can't resume another's session. Each turn runs on the sending Machine's own install of it, so a Machine without it can read the Task but not send in it.
_Avoid_: Backend, Runtime, Provider

**Model**:
The model a Task runs on, one its Harness offers. A new Claude Code Task starts on the model set in Settings, or on Claude Code's default when none is set, a Codex Task on Codex's default, a Muse Code Task on Muse's default, and a Pi Task on Pi's default unless that is one of Anthropic's, until the user picks another for it. A Pi Task never offers Anthropic's models.
_Avoid_: Engine, LLM

**Thinking level**:
How long the model thinks before it answers in a Task, from Low to Max. It is Claude Code's effort, passed as `--effort`, Codex's reasoning effort, sent with each turn, Pi's thinking level, or Muse's reasoning effort. A new Claude Code Task starts at the default thinking level from Settings, or at Claude Code's default when none is set, and a Codex or Pi Task at its Harness's default. A model that doesn't offer the level gets the closest one it does.
_Avoid_: Effort, Reasoning budget

**Context window**:
How much of a Task's conversation its Model can read at once, counted in tokens. When the conversation fills it, Claude Code compacts the conversation into a summary and carries on.
_Avoid_: Context, Token budget, Memory

**Title**:
The name a Task goes by. It starts as the first line of the first message, and Claude Code then makes a better one for its own Tasks. The user can change it.
_Avoid_: Name, Subject, Label

**Share**:
Files, links or text another app sends to Concierge. It waits in the Composer of the Task the user picks, and Claude sees none of it until the user sends the message.
_Avoid_: Import, Drop, Intent

**Pinned Task**:
A Task the user keeps above the others, in an order they choose, wherever it belongs.
_Avoid_: Favorite, Starred Task, Bookmark

**Question**:
Something Claude asks the user partway through a Task, with options to pick from and room for an answer of the user's own. The Task waits until the user answers or declines, whatever its Approval mode.
_Avoid_: Clarification, Elicitation, Poll, Survey

**Command output**:
What a slash command Claude Code runs by itself, such as `/mcp` or `/context`, prints in a Task. No model wrote it, so the Task's history shows it apart from Claude's messages.
_Avoid_: Local command output, Notice, System message

**Subagent**:
A helper an agent starts in a Task: with its Harness's own tool, such as Claude Code's `Agent`, or with Concierge's, on any Harness and model. It works on part of the Task in a conversation of its own, with at most the Task's access, and can keep going after the turn ends; the Task stays at work until it finishes. Its messages and tool calls go into the Task's history under the call that started it, and its final answer is that call's result. One that Concierge started can get follow-ups.
_Avoid_: Agent, Sub-task, Worker, Background task

### Access

**Access level**:
How far a Task can reach on the user's machine. A Task has exactly one Access level, picked from the four below; a Collaborator picks their own for the turns they send.
_Avoid_: Trust level, Permission mode, Profile

**Sandboxed**:
The lowest Access level. It reaches files only in the Task's Scratch and, in a Project, that Project's own directory and Memory. Running commands isn't part of this level. Web search works only where the model's provider runs it. No page opens from the user's computer.
_Avoid_: Safe mode, Restricted

**Folder access**:
The Access level that allows a contained shell and reading and writing in the Task's attached Folders. Network goes through an allowlist.
_Avoid_: Project access

**Home access**:
The Access level that allows reading and writing anywhere in the user's home directory except secrets, plus a contained shell with open network.
_Avoid_: User access

**Full access**:
The highest Access level. The Task acts as the user, with no containment.
_Avoid_: Root, Unrestricted, YOLO

**Grant**:
A capability, separate from the Access level, that the user switches on for one Task because it reaches outside every sandbox. There are two Grants, Browser control and Computer use. Both start off.
_Avoid_: Permission, Capability, Entitlement

**Browser control**:
The Grant that lets Claude use the user's real, logged-in browser. It needs Folder access or higher.
_Avoid_: Web automation, Browser use

**Computer use**:
The Grant that lets Claude see the screen and drive the mouse and keyboard. It needs Full access, the user's consent each time a Task starts using it, and an overlay that stays visible the whole time.
_Avoid_: Desktop control, Screen control, Remote desktop

**Connector**:
An MCP server Claude Code would load in a Task: one claude.ai provides, one a plugin ships, one from the user's own settings or a Project's `.mcp.json`, or Concierge's own for Computer use and for Ensemblr. Each app of the user's Codex account is one too, named `Codex <app>`, which only a Codex Task gets. Each has one setting, Allowed, Ask first or Off. There is a default for all Tasks, and a Project, an Automation or a single Task can override it. An allowed Connector works at every Access level.
_Avoid_: MCP server (in the UI), Integration, Plugin, Extension, Tool

**Ensemblr Connector**:
Concierge's Connector to Release Ensemblr on the same Machine, through the Ensemblr Bridge. It is Off unless a setting names it and works at every Access level. A Task needs it on and at least one Linked Ensemblr Project to drive Ensemblr (ADR 0180). It is set in the Ensemblr Bridge's own controls, never in a list of Connectors (ADR 0186).
_Avoid_: Ensemblr integration, Ensemblr plugin

**Ensemblr Bridge**:
How the Concierge app supervises repository work in Release Ensemblr on the same Machine. A Concierge Task with the Ensemblr Connector on drives only its Linked Ensemblr Projects through the Control layer, and delegates changes in Ensemblr's root to Ensemblr's agents (ADR 0180). Its controls are the composer's Ensemblr Bridge button, a Project's Ensemblr tab and Settings' Ensemblr Bridge section, none of which shows where Ensemblr was never run (ADR 0186).
_Avoid_: Concierge Bridge, Concierge integration, Built-in Concierge

**Linked Ensemblr Project**:
An Ensemblr Project the user links to a Concierge Project or Task so the Task can drive it through the Ensemblr Bridge. It matches this Machine's clone by id first, then by normalised repository origin when known; names never identify it. A Task reaches the union of its Project's links and its own; an Automation's Runs take their Project's links. At Folder access and above it reads each one's clone and Workspaces, and never writes them (ADR 0187).
_Avoid_: Connected repository, Allowed Project

**Bridge Task**:
The Task the user picks in Settings' Ensemblr Bridge section to receive messages from Ensemblr's agents when no Concierge Task that started or last steered the sender is known. Its Ensemblr Connector has to be on; while it is Off, those messages become notifications in Ensemblr. A message waits while the Task is working.
_Avoid_: Inbox, Concierge conversation

**Allowed**:
The Connector setting where Claude uses the Connector and the Task's Approval mode applies to it like any other tool.
_Avoid_: On, Enabled

**Ask first**:
The Connector setting where every call of the Connector's tools asks the user, even in Auto and Never ask.
_Avoid_: Confirm, Ask (that's an Approval mode)

**Off**:
The Connector setting where Claude doesn't get the Connector: it doesn't start, and its tools are gone.
_Avoid_: Disabled, Blocked, Denied

**Online service**:
A Connector on another host, reached over the network, including every one claude.ai provides.
_Avoid_: Remote server, Cloud connector

**App on this computer**:
A Connector an app runs on the user's machine, reached at an address on its loopback, such as Mailspring's.
_Avoid_: Local server, Localhost server

**Program on this computer**:
A Connector Claude Code starts as a program. Concierge runs it outside the Task's sandbox with the user's permissions, so while it is allowed, a Task at any Access level can use it to reach the user's files.
_Avoid_: Local server, stdio server, Command

**Approval mode**:
Whether a Task asks the user before acting. It's Ask, Auto or Never ask. In Ask and Auto, permanent deletes and anything outside the Access level always ask. Every prompt says why it asks.
_Avoid_: Permission mode, Autopilot

**Ask**:
The Approval mode where the user approves each write, shell command and outbound action.
_Avoid_: Manual, Supervised

**Auto**:
The Approval mode where anything inside the Access level goes ahead without asking, except a permanent delete. Deleting files that are all in the Task's own Scratch isn't one: those are Claude's own files.
_Avoid_: Autonomous, Bypass, YOLO

**Never ask**:
The Approval mode where nothing stops to ask: anything inside the Access level goes ahead, permanent deletes included, and anything outside it is refused. It never widens the Access level. Connectors set to Ask first still ask.
_Avoid_: Full, Unattended, Don't ask, Bypass

### Automation

**Automation**:
A saved Task definition. Each time its Trigger fires, it starts a Run. A disabled Automation's Trigger starts nothing until the user enables it again; "Run now" still starts one.
_Avoid_: Routine, Workflow, Scheduled task, Job

**Trigger**:
What starts a Run of an Automation. It can be a schedule, a change in a watched Folder, a local webhook call, the user logging in or the machine waking, or a command from the terminal. Starting a Run by hand with "Run now" isn't a Trigger.
_Avoid_: Cron, Hook, Event

**Slug**:
The one word the terminal command and the CLI know an Automation by, made from its name: `How's it going` is `hows-it-going`. Two Automations can share a name but not a slug, so the second `Receipts` is `receipts-2`.
_Avoid_: Handle, Short name, Command name

**Run**:
A Task that an Automation started, because its Trigger fired or because someone chose "Run now". Its prompt comes from the Automation, not from the user. The Run stays in the Automation's history after its Task is deleted, without its conversation.
_Avoid_: Execution, Job, Instance

**Run machines**:
The Machines where an Automation's Runs happen: every Machine of the Account, or the ones the user picked. Each fires the Trigger on its own. Other Machines show the Automation and can ask its Run machines to run it now.
_Avoid_: Home machine, Owner, Host, Leader, Runner

### Machines

**Machine**:
One computer running Concierge. It signs in to any number of Accounts, at most one per Sync server, and keeps the Projects, Automations, Skills, Task history and Scratch of each in sync with that Account's other Machines.
_Avoid_: Device, Node, Peer, Host

**Sync server**:
The server a user or their team runs, wherever they like, that an Account's Machines sync through. It holds only what the Machines encrypted, so whoever runs it can't read it. It also serves Published copies and carries Tasks between Collaborators.
_Avoid_: Hub, Cloud, Backend, Relay

**Account**:
One person on a Sync server, known by their email address. Each of their Machines can sign in to it, and every Project, Task, Automation and Skill lives in one Account or on This Machine only.
_Avoid_: User, Profile, Login, Registration, Pairing

**Alias**:
The name the user gives an Account on one Machine, shown there in place of its email address. Other Machines don't see it.
_Avoid_: Nickname, Label, Display name, Server name

**Default Account**:
The Account new Chats and standalone Tasks start in, set in Settings. It can be This Machine only.
_Avoid_: Primary Account, Main Account, Home Account

**This Machine only**:
Where a Project, Task, Automation or Skill lives when it belongs to no Account. It stays on the one Machine and never reaches a Sync server.
_Avoid_: Local, Offline, Private

**Recovery key**:
The key, shown once when an Account is made, that a new Machine needs besides the emailed code to read the Account's Tasks. Nobody else can recover it, the Sync server's operator included.
_Avoid_: Password, Passphrase, Backup code, Seed

**Conflict copy**:
The version of a Project's Instructions or Memory that lost when two Machines changed the same lines. It is kept beside the file, as `CLAUDE.conflict-<machine>.md` for the Instructions, until the user deletes it, and the Project shows a badge while one exists. The index of a Memory, `MEMORY.md`, takes the lines of both versions instead.
_Avoid_: Backup, Merge file, Duplicate

**Subject**:
The one thing an event in the synced history is about, by its kind and its id: in Concierge, the Task the event belongs to. Each app names its own kinds, and an event can be about none.
_Avoid_: Topic, Entity, Aggregate, Owner

### Sharing

**Published copy**:
A read-only copy of a Task as it stood when the user published it, which opens in a web browser from its address. The address carries the key that decrypts it, so the Sync server can't read it. Turns sent after publishing don't show in it.
_Avoid_: Share link, Shared link, Snapshot, Public link, Permalink

**Collaborator**:
Another Account the user invited into a Task. A Collaborator sees the Task on their own Machines and can send its next message.
_Avoid_: Member, Guest, Participant, Multiplayer

### Surfaces

**Quick panel**:
The prompt bar that drops in near the top of the screen when the user clicks the tray or menu-bar icon or presses the global hotkey. It grows to show the answer.
_Avoid_: Popover, Launcher, Spotlight, HUD

**Main window**:
The full window with the Task sidebar. A Task popped out of the Quick panel moves here.
_Avoid_: Full window, App window, Task window

**Setup screen**:
What the Main window shows in place of the sidebar and the open Task while no Harness is ready. It checks Claude Code, Codex and Muse Code, helps fix what's missing, points to Pi's documentation, and moves on by itself once one Harness is ready (ADR 0200).
_Avoid_: Welcome screen, Onboarding, First-run wizard

**Share picker**:
The small window where the user picks which Task a Share goes to, or starts a new one for it.
_Avoid_: Share sheet, Chooser, Task picker

**Star invite**:
The dialog in both apps that asks the user once to star the repository on GitHub. A release can ask everybody again (ADR 0286).
_Avoid_: Star prompt, Rating request

**Composer**:
The box at the bottom of a Task where the user writes the next message, with its Attachments, Mentions and Model.
_Avoid_: Input, Prompt box, Chat box

**Dictation**:
Speaking a message into the Composer instead of typing it. The user's own Machine turns the speech into text, and the audio stays on it.
_Avoid_: Voice mode, Voice input, Speech to text
