# Orchestration

This page covers how agents in Ensemblr hand work to other agents and drive the app: the Orchestrator, Manager and Leaf roles, the Agents panel, Promote, what the control layer lets agents do, Child worktrees and **Merge back**, and the Compute queue.

## Orchestrators, Managers and Leaves

A Session is one of three roles, set by how deep it sits in a delegation tree.

| Role | Depth | What it does |
| --- | --- | --- |
| Orchestrator | 0 | A root Session. It may start sub-agents, steer them, wait for their reports and ask you questions. |
| Manager | 1 | A sub-agent that may start and steer only the fresh Leaves it owns. |
| Leaf | 2 | Does its work itself and delegates nothing. A sub-agent whose lineage Ensemblr can't prove is a Leaf too. |

Every Session you open yourself is a root Session. It becomes an Orchestrator when it starts a sub-agent. The sub-agent opens in a chat tab of its own, one level down, so a Session started by an Orchestrator is a Manager, and a Session started by a Manager is a Leaf. A Leaf can't go deeper. The deepest a tree may go is `maxDepth` in `config.json`, 2 by default; set it to 1 and Managers can't start Leaves.

What each role may do:

- An Orchestrator starts sub-agents, sends follow-ups, waits on them, closes their tabs, and is the only role that may cut, merge or discard a Child worktree. It may also ask you a question with a questionnaire.
- A Manager reports to the Session that started it. It can't ask you a question, open a review or start a peer, and it steers only its own Leaves.
- A Leaf reports to the Session that started it. It can't start sub-agents, write to Linear, move the Workspace on the Board or ask you a question.

A sub-agent never asks for your attention on its own: it shows no unread dot and sends no desktop notification. It tells the Session above it when it needs a decision or is blocked, and that Session decides or asks you.

### A sub-agent's tab

A Manager's or a Leaf's chat tab has no composer. A read-only strip takes its place and shows the model, thinking level and context. Another agent steers this Session, so the composer's commands don't run there. A sub-agent's tab can't be closed while it works. Its tab menu has a **Close** row that you can pick once it is idle.

A tab group is an Orchestrator's tab followed by its sub-agents' tabs, depth first. In the `@` list of the composer, other Sessions carry a **Chat**, **Manager** or **Leaf** tag, and **Closed** versions of each for a closed tab.

### Promote

To message a sub-agent yourself, promote it.

1. Open the sub-agent's tab.
2. Select **Promote to Orchestrator** in the strip.
3. Type your next message in the composer that appears.

A turn that is running stops. The Session carries on as an Orchestrator with your next message, and the agent that started it stops steering it.

## The Agents panel

The Agents panel is the **Agents** tab of the right panel. It lists every Session of the Workspace, open or recently closed, as the delegation trees they form. Each Orchestrator's tree takes one color, and each level indents one step with a guide line down its edge, so a Manager's Leaves read as its own.

![The Agents panel showing an Orchestrator's tree with a Manager and two Leaves, and a second tree below it](images/orchestration-agents-panel.png)

A row has three lines:

1. The kind's icon (Orchestrator, Manager or Leaf) and the Session's name. While the Session works, waits or has failed, its status mark replaces the icon.
2. The Harness's mark, the model and thinking level it runs at, and at the end **Context** with the percentage of its context window in use.
3. The last thing the Session said.

Click a row to open that Session's chat tab. The row of the open tab is highlighted.

A closed row is dimmed and says **Closed** where the last line would be. Click it to reopen the Session in a tab. Closed rows are hidden by default. The button at the top right of the panel, **Show closed agents** or **Hide closed agents**, toggles them for the Workspace while the app runs. With no Session, the panel says **No agents in this Workspace yet.** With only closed ones hidden, it says **No open agents. Closed ones are hidden.**

A Session that works in a Child worktree shows a fork mark and the worktree's name at the end of its last line. Hover the mark to see what that worktree is doing. Right-click the row for the worktree's menu, described under [Child worktrees](#child-worktrees-and-merge-back).

## What agents can drive

Agents control Ensemblr through the control layer: a set of tools the app gives each Session. All three Harnesses get the same tools. Pi holds each tool by its plain name, and Claude Code and Codex hold it with the prefix `mcp__ensemblr__`. The full list, with every argument, is the generated [control tools reference](../../../apps/ensemblr/docs/control-tools.md).

By area, an agent can:

- **Delegate.** Open chat tabs, start sub-agents with a model and thinking level, wait for their reports, send follow-ups, close tabs, and tell the Session above it that it needs a decision or is blocked. List the models available, with the roles you tagged for them.
- **Run terminals and heavy commands.** Start, write to, read and stop Dock terminals, list run scripts, and submit heavy commands to the [Compute queue](#the-compute-queue).
- **Look and focus.** List Workspaces, tabs, terminals and Projects, read another Session's timeline or last message, and bring a tab, a Dock terminal or a right-panel tab forward. An agent never moves you to another Workspace or off the Board, History or Settings.
- **Work with Workspaces and branches.** Create a Workspace, set a Workspace's status, name its branch, record a summary, merge a pull request, and cut, merge or discard Child worktrees.
- **Review.** Read the Workspace diff, read, add and resolve review comments, and start a review Session.
- **Linear.** List and read issues, and create or update issues and comments. Agents can't set a completed or canceled state, and Linear writes are limited to root Sessions.
- **Ask you.** Put one to four questions to you, with two to six options each, or submit a plan from Plan Mode.
- **Settings.** Read Ensemblr's settings and propose changes to them.

Rules the app enforces on every call:

- A read runs in every Permission mode and may look at any Workspace. A write acts only on the caller's own Workspace and follows its Permission mode. See [Agent modes](agent-modes.md).
- Some calls ask you first. Starting a peer (a second Orchestrator in the same checkout), starting a Session on a frontier-tier model you haven't approved for that Workspace yet, and changing settings each show a confirmation card in the composer's place. A peer or a frontier model asks with **Allow** and **Deny**, and a settings change with **Change setting** (or **Change 3 settings**, for example) and **Deny**. Once you allow a frontier model, it stays approved for that Workspace until Ensemblr restarts. See [Approval prompts](agent-modes.md#approval-prompts) for the per-mode rules.
- A tool a role may not use is hidden from it, and a call to it is refused.
- Limits stop a runaway tree: 10 sub-agent starts a minute, 10 terminal starts a minute, 8 terminals open at once, 6 unfinished Compute queue jobs and 20 queue submissions a minute, and waits of at most 5 minutes. The open-terminal and unfinished-job caps count across a whole tree, the root Session and everything it started, not per Session. A tree has no lifetime cap on starts unless you set one. Change these in `config.json` under `app.agentControl`; agents can't change them.

Settings → Models → Delegation holds three settings that shape delegation:

| Setting | What it does |
| --- | --- |
| **Agents delegate** | **On their own**: agents hand work to others when it helps. **When asked**: agents do the work themselves until you ask them to delegate. AFK ignores it. |
| **Delegate across Harnesses** | Lets a sub-agent run on another Harness's model when its brief names one. One that names none stays on its parent's Harness. |
| Roles | Tags each model with the roles agents see when they pick one for a sub-agent. |

Settings → Harnesses → Sub-agents has **Claude Code's sub-agents**: **As Ensemblr Chat tabs** gives each sub-agent a tab you can follow, and **As Claude Code's own** has Claude Code run them inside its Session. In the second case that Session delegates through Claude Code, and the delegation tools above are withheld from it.

An agent can't start another agent from its shell. Commands such as `codex exec`, `claude -p` and `pi -p` are refused in every mode, so every agent runs as a Session you can see, steer and stop.

## Child worktrees and Merge back

Sub-agents that write files in the same checkout can trip over each other. An Orchestrator can give each one a Child worktree: a worktree cut from the root worktree's HEAD, with a branch of its own. Sessions in it work only there. Its work merges back into the root worktree's branch, never into the Base branch, so the Workspace still ships as one pull request. A Child worktree is part of its Workspace: the Sidebar and the Board keep one entry per Workspace and show a count of live children.

Only a root Session and you may cut or merge a child. A sub-agent that tries is refused.

### Cut a Child worktree

An Orchestrator cuts one by starting a sub-agent with `worktree: "new"` and a name. You can do it too:

1. Open **File** and select **New Chat in Child Worktree…**.
2. Enter the worktree's name. The branch is cut from the root's current commit.
3. Select **Cut and Chat**.

The child starts from the root's last commit, so uncommitted changes in the root stay behind. Ensemblr copies the Workspace's setup files into the child and runs the Setup script there. A Session's Harness, terminals and Compute queue jobs run in its worktree.

The **File** menu and the command palette also hold **Merge Worktree…**, **Discard Worktree…**, **Open Terminal in Child Worktree…** and **Reveal Child Worktree Folder…**. Each asks which child, so a child with no Session in the Agents panel is still reachable. They have no keyboard shortcuts, and they're disabled with **This Workspace has no child worktrees.** when there is none.

![The Agents panel with fork marks naming each Session's Child worktree, a closed Leaf, and the title band showing the child's branch merging into the root's](images/orchestration-child-worktrees.png)

Where a child shows:

- On a Session's row in the Agents panel, as the fork mark and name. Right-click the row for **Merge Back**, **Open Terminal Here**, **Reveal Folder** and **Discard Worktree…**.
- On chat tabs and in the title band, as the worktree and its branch, with a tooltip such as "Merges into" the root's branch.
- On the Sidebar row and Board card, as a count whose tooltip lists each child's name, branch and how many of its Sessions work.
- In the timeline, as cards for cutting, merging and discarding.

A child's state shows as **An agent works here**, **Ready to merge**, **The last merge back conflicted**, **Merged into the root** or **Discarded**. The tooltip also counts commits as ahead of or behind the root, or **Level with the root**.

### Merge back

**Merge back** moves a child's work into the root worktree as a merge commit, so the child's own commits stay in the root's history. Then Ensemblr closes the child's Sessions, stops its terminals and removes its folder and branch. The closed Sessions stay readable in the Agents panel. Merge from the row's menu (**Merge Back**), from **Merge Worktree…**, or, for an Orchestrator, with the merge tool. The merge runs at once, with no confirmation.

Only commits merge. Commit your work in the child first. The merge changes nothing and tells you why when:

- the git on the computer is older than 2.38;
- the root worktree isn't on a branch;
- a Session in the child still works;
- the child has uncommitted changes;
- the child has no commits the root lacks;
- the merge would conflict (the files that differ on both sides are named);
- the root has uncommitted changes;
- the child is already merged or discarded.

After a conflict, ask the child's agent to merge the root's branch into its own and resolve the named files, then merge again.

### Discard

**Discard Worktree…** asks first. Its Sessions close and its worktree is removed. Before removing it, Ensemblr commits the child's work, uncommitted changes and new files included, and keeps the commit under a snapshot ref in the root's repository, so you can recover it from git. Files that `.gitignore` ignores (build output, `.env` files) are not captured and are lost with the folder, so copy any you need before you discard. A child's `.context/` is a link to the Workspace's `.context/`, so what the child wrote there is already in the root's `.context/` and stays when the child goes; only the link is removed. A child cut before that change has a `.context/` folder of its own, which is moved, not deleted: it goes under `.context/worktrees/` in the root worktree, or, when the root's `.context/` or `.context/worktrees/` is a symbolic link or not a folder, into `archived-contexts/` in the root folder. If the move fails for any other reason, the discard stops with an error before the worktree is removed. Archiving a Workspace discards its children first. Moving a Workspace to another column on the Board works while children live, but a Move to another Environment is refused until you merge or discard them; see [Move a Workspace](environments.md#move-a-workspace).

Not supported yet: squash merges, grandchildren, review comments on a child's diff, and children on another Environment. See [Workspaces](workspaces.md) for the rest of a Workspace's life and [Review](review.md) for the pull request.

## The Compute queue

The Compute queue holds heavy commands: test suites, builds, type checks, installs and Nix builds. It is one queue for the whole app, so every agent in every Workspace shares its slots and your computer stays usable. By default one job runs at a time.

### What goes through it

Ensemblr treats these as heavy: `cargo test`, `cargo build`, `cargo check`, `cargo clippy`, `cargo nextest`, `vitest`, `jest`, `pytest`, `go test`, `tsc`, `make`, `gradle`, `mvn`, `xcodebuild`, bundlers such as `webpack` and `vite build`, package scripts named `test`, `build`, `typecheck`, `lint` and `check`, installs such as `npm install` and `bun install`, and Nix commands such as `nix build` and `nix flake check`. A command is still recognized inside `bash -c`, `nix develop -c`, and wrappers such as `env`, `nice` and `time`. A `just` recipe isn't heavy unless you add it.

An agent that runs a heavy command in a shell is refused with the message that heavy commands run through the Compute queue. It submits the command instead, and it can wait for the result, collect a job that outlasted its wait, or cancel it. A submitted job returns the end of its output and the path of its full log.

Settings → General → Compute queue tunes it:

| Setting | What it does |
| --- | --- |
| **Use the Compute queue** | Turns the queue on or off. Off, nothing is held. |
| **Commands at once** | How many jobs run together, 1 to 16. |
| **Niceness** | From 0, the computer's usual priority, to 19, the lowest. |
| **Also heavy** | Command patterns to hold as well, one a line. |
| **Never heavy** | Command patterns never held. These win over every other list. |

Jobs live in memory. A restart of Ensemblr starts with an empty queue.

### The queue's panel

The panel sits in the Sidebar above its footer, headed **Compute queue** with a count of jobs. It is absent while the queue is empty. To bring it forward, open **View** and select **Show Compute Queue**. With nothing queued, a message says **Nothing is in the Compute queue.** The command has no keyboard shortcut.

![The Compute queue panel in the Sidebar with one running job and two queued jobs](images/orchestration-compute-queue.png)

Each row shows the job's label, its Workspace, and either **Queued #n** (its place in line) or a clock for a running job. The panel shows four rows before it scrolls. While the app has several Environments, a row also names the Machine whose queue it is in. Row actions appear when you hover a row:

- **Start now** runs a waiting job at once, past the slots. Only a waiting job has it.
- **Cancel** cancels a waiting or running job.
- **Open log** opens a running job's log file in a tab. Only a running job has it.

### The job card

Rest the pointer on a row and its card opens beside it. The card shows:

| Line | What it shows |
| --- | --- |
| Status | For a running job, how long it has run against its typical duration, and how far over. For a waiting job, its place in line and wait, and how long it usually runs. |
| **Queued by** | The Session that submitted it, or **You**. |
| **Queued** | When, and how long the job waited for a slot. |
| **Workspace** | The job's Workspace. |
| **Runs in** | The Child worktree and the folder in it, when there is one. |
| **Log** | The log file. |
| **Last run** | The latest earlier run of the same command: **Passed in** a duration, **Failed after** a duration with its exit code, **Stopped by a signal**, or **Cancelled after**. **No earlier runs** if it never ran before. |
| **Usage** | A running job's CPU, memory and process count. |

## See also

- [Agent modes](agent-modes.md): Plan Mode, AFK, Permission modes and what the app enforces on every agent tool call.
- [Sessions](sessions.md): chat tabs, tab groups, models and the composer.
- [Workspaces](workspaces.md): Projects, Workspaces, branches and the Board.
- [Terminals](terminals.md): the Dock, run scripts and `.ensemblr/settings.toml`.
- [Review](review.md): the Changes panel and pull requests.
- [Settings](settings.md): every Settings section.
- [Control tools reference](../../../apps/ensemblr/docs/control-tools.md): every tool agents can call.
