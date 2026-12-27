# Plan Mode, AFK and Permission modes

This page covers the controls that decide what an agent may do in a Workspace: Plan Mode, AFK and the Permission mode. It also explains what Ensemblr checks on every tool call an agent makes, and what you see when a call is asked about or refused.

The three controls answer different questions:

| Control | Question it answers | Scope |
| --- | --- | --- |
| Plan Mode | Should the agent only read and plan for now? | One Session |
| AFK | Am I away, so the agent should finish without asking me? | One Session |
| Permission mode | How far may agents in this Workspace act without asking? | One Workspace |

## Plan Mode

Plan Mode makes the agent read and plan. Until you approve a plan, Ensemblr refuses every write and every command it can't vouch for as read-only. The plan is saved as a file in the Workspace, and you decide what happens next.

### Turn it on

Plan Mode is a per-Session toggle. Turn it on in any of these ways:

- Click the **Plan Mode** button in the Composer. The button is on when it wears the accent colour.
- Press `⌥⇧P` on macOS or `Alt+Shift+P` on Linux while the Composer has focus.
- Choose **Plan Mode** in the Edit menu, or from the command palette.

![The Composer with Plan Mode turned on](images/agent-modes-plan-on.png)

Only you turn Plan Mode on. If an agent calls its own Harness's "enter plan mode" tool, Ensemblr refuses it and tells the agent to carry on in the mode it is in. A sub-agent's chat tab has no toggle, because it takes its modes from the Session that started it (see [Orchestration](orchestration.md)).

Switching a mode leaves a divider in the timeline: **Switched to Plan Mode**, with **AFK off** added when AFK was on. If you switch it on during a running turn, the agent picks it up in that turn.

### What the agent can and can't do

While Plan Mode is on, the agent can read files, search, browse the web, keep its own task list and start sub-agents. It can't write a file, run a command that changes anything, or use a tool of a Connector that you haven't marked as read-only (see [Read-only tools](#read-only-tools)). A call Ensemblr can't classify is refused too. Plan Mode fails closed.

When Ensemblr refuses a call, the agent reads why and what to do instead, which in Plan Mode is to keep planning and submit the plan. The timeline shows the refusal as, for example, "Write was refused: Plan Mode was on, and it only reads."

Control-layer operations are limited as well. A planning agent can't start or type into a terminal, run a command in the compute queue, merge a pull request, merge or discard a Child worktree, create or update a Linear issue, or start a review. See [Orchestration](orchestration.md) for the control layer.

### Review a plan

When the agent submits its plan, the chat tab shows a Plan card in the timeline. The card carries the plan's title, its revision number and the plan's Markdown, cut short with **Show more** and **Show less**. The Composer's header becomes a review bar reading **Plan ready for review**, followed by the title.

![A plan card in the timeline with the plan review bar above the Composer](images/agent-modes-plan-review.png)

The Session needs you, and Send is locked: "Sending waits for your decision. What you write goes with Approve." The bar has these actions:

| Action | What happens |
| --- | --- |
| **Open plan** | Shows the whole plan. |
| **Approve** | Plan Mode goes off and the agent implements the plan. Whatever you typed in the Composer is sent with it. |
| **Refine** | The Composer unlocks. Write what to change, and the agent revises the whole plan. |
| **Hand off** | A new Session in this Workspace implements the plan. The menu lets you pick that Session's model; **Same Model** keeps this Session's. |

The same four actions are in the Edit menu as **Approve Plan**, **Refine Plan**, **Hand Off Plan…** and **Open Plan**. They are available only while a plan waits.

The timeline records your choice: "You approved the plan", "You asked for changes to the plan" or "You handed the plan to a new chat". If you turn Plan Mode off while a plan waits, the plan is set aside and the timeline says "Plan Mode went off; the plan was set aside".

Each plan is saved to `.context/plans/<YYYYMMDD-HHmm>-<slug>.md` in the Workspace. A Session has one plan file, and each revision rewrites it. A plan is limited to 60,000 characters and its title to 80.

The agent submits the plan with Ensemblr's `exit_plan_mode` control tool. If the tool is unavailable, the agent can put the whole plan in its final message. That reply appears in the timeline. The Session returns to idle in Plan Mode without a review bar.

## AFK

AFK is for when you are away. The agent decides questions itself, ships a finished change as a pull request and never merges it.

![A Session with AFK on: the AFK button in the Composer is lit and the tab shows its AFK icon](images/agent-modes-afk.png)

Turn it on with the **AFK** button beside Plan Mode, with `⌥⇧A` on macOS or `Alt+Shift+A` on Linux, or with **AFK** in the Edit menu. While AFK is on, the Composer has a grey border and the chat tab has a faint tint. A settled tab shows a keyboard-off icon in place of the chat icon.

AFK and Plan Mode exclude each other. Switching one on turns the other off, and the divider says so: **Switched to AFK · Plan Mode off**.

A Session that an AFK Session starts inherits AFK.

### What changes while AFK is on

- **Questions are refused.** The agent is told that you are away, to take the most defensible reading, act on it and list its assumptions under an **Assumptions** heading in its final message.
- **Approvals are granted for you.** A call that Approval required mode would ask about is allowed without asking. A Workspace on Workspace trusted asks about nothing except writes outside the Workspace, so it has little to approve.
- **Writes outside the Workspace depend on the Permission mode.** On Workspace trusted they need your confirmation, so Ensemblr refuses them and tells the agent to put scratch files under the Workspace's `.context/` folder instead of `/tmp`. The exception is a write of a kind you already allowed for this Session: that allowance still holds under AFK, and the write goes through. On Approval required, AFK allows them like any other call that mode would ask about. Read only refuses them.
- **Merges and history rewrites are refused.** See [Never merges](#never-merges).
- **Connectors set to Ask first are refused**, because nobody is there to ask.
- **Ensemblr asks the system not to sleep** while an AFK turn runs, even with **Keep the computer awake while agents work** off. It requests a block on idle sleep, so a system that can't grant it may still sleep.
- **Some control operations are refused:** starting a peer conversation, starting a Session on a frontier model, and waiting on a Session started with AFK.

Every refusal appears in the timeline with the rule behind it, such as "AFK was on, so nothing could wait for you."

### The delivery loop

When AFK is on and a turn changes code, Ensemblr gives the agent a delivery loop to follow. The loop ends in an open pull request:

1. Plan in writing, weighing at least one alternative.
2. Build, and revise the plan when the code teaches something.
3. Review the change, or have it reviewed. The agent says in its report which it chose.
4. Judge each finding, fix the ones that hold, run the checks and read the change again. Rounds repeat until one finds nothing new. If the plan itself proves wrong twice, the agent stops and reports without opening a pull request.
5. Commit, push and open a pull request, or update the one the branch already has.
6. Watch the checks. A failed check is a new finding: the agent fixes it with a new commit, never an amended one. It reads reviews and line comments but never replies to, resolves or dismisses a thread.
7. Report: the path taken, the assumptions, the findings it disagreed with, what the checks and reviewers said, and what is still red or unfinished.

A change that fits one reading, whose checks settle whether it is correct and whose shape was decided up front can take a short path. The short path skips steps 1, 3 and 4, but the agent still reads its diff back before it ships. A question gets an answer, not a pull request, and a one-line correction you named is made directly.

A Session started to help another agent (a reviewer, say) leaves its change in the working tree for that agent to commit.

The pull request then continues in [Review](review.md).

### Never merges

While AFK is on, Ensemblr refuses these shell commands and tells the agent to leave them for you:

- `gh pr merge`, and `gh api` calls that merge or auto-merge a pull request or answer, resolve or dismiss a review
- `gh pr review`, `comment`, `close` and `reopen`
- `git push` with `--force`, `--mirror`, `--delete` or `--prune`
- `git commit --amend`, `git filter-branch` and `git filter-repo`

Rebasing, pulling and merging the base into the Workspace's branch are allowed, so the agent can resolve a conflict. It may push a rebased branch with `git push --force-with-lease`. A merge tool from a Connector is refused when its name pairs "merge" with "pull" or "pr".

This list guards against an agent's habits. It is not a security boundary: a script that calls `gh` by another route isn't caught.

## Permission modes

The Permission mode sets how far agents in a Workspace act without asking. There are three.

| Mode | What agents may do | What asks |
| --- | --- | --- |
| **Workspace trusted** (default) | Edit and run inside the Workspace. | A write outside the Workspace. |
| **Approval required** | Read, and browse the web. | Every write, command, Connector tool and sub-agent. |
| **Read only** | Read, browse the web, ask you a question and keep its own task list. Nothing is changed. | A change to Ensemblr's settings through the control layer, and a call to a Connector set to **Ask first** whose tool you marked read-only. Everything else that would change something is refused without asking: a write, a command that isn't provably read-only, a sub-agent, a Connector tool you haven't marked read-only, and a control-layer change to a Workspace. |

"Inside the Workspace" means the Workspace's worktree and its `.context/` folder. A write that names no path, or a path under `~`, counts as outside. A Claude Code session's own memory files are always writable except in Read only.

Read only runs Plan Mode's classifier on every call. A shell command runs only if Ensemblr can show it only reads, and a Connector tool runs only if you marked it read-only.

### Choose a mode

A Workspace's mode comes from the first of these that is set:

1. **The Workspace itself.** Open the model picker (`⌥P` on macOS, `Alt+P` on Linux) and use the Permission mode control in its footer.
2. **The Project.** In the Project's settings, the **Security** pane has a **Permission mode** section. It applies to this Project's agents on this computer, and a Workspace's own mode wins over it. **Follow config.json** leaves the choice to the layers below.
3. **config.json.** Repository rules and defaults in `config.json` can set a mode for matching Projects.
4. **Settings.** In **Settings**, the **General** pane has **Default permission mode** under **Agents**, which covers every Project that says nothing else.

![The Security pane of repository settings with the Permission mode choices](images/agent-modes-permission-mode.png)

If nothing sets a mode, Workspace trusted applies. Neither the mode nor AFK nor Plan Mode is a `.ensemblr/settings.toml` key; see [Terminals and scripts](terminals.md) for what that file holds and [Settings](settings.md) for the panes.

### Approval prompts

When a mode asks, the Session shows an approval card in the timeline. Its title reads "Claude Code wants to use Bash", naming the Harness and the tool. A line under the title says why you are asked:

- "This Workspace asks before a tool writes." (Approval required)
- "It would write outside the Workspace." (Workspace trusted)
- "You set this Connector to Ask first." (a Connector, in any mode)

![An approval prompt for a Bash call with Deny, Allow for this Session and Allow buttons](images/agent-modes-approval.png)

Several waiting requests show as "1 of 3". Answer with one of three buttons. A prompt for a Connector set to Ask first has only **Allow** and **Deny**, because nothing is remembered for the Session:

| Button | Effect |
| --- | --- |
| **Allow** | Runs this call once. |
| **Allow for this Session** | Runs it, and runs the same kind of call for the rest of the Session. |
| **Deny** | The agent is told the call was denied. |

"The same kind of call" is the tool for most calls, and the tool plus the program for a shell command: allowing `git` allows other `git` commands, not `rm`. A command that has no single plain program, such as a pipeline, is remembered as that exact command. A write outside the Workspace is remembered separately from writes inside it. Allowances survive a restart of Ensemblr.

The timeline keeps your answer on the card: **Allowed**, **Allowed for this Session** or **Denied**. A request the Harness withdrew shows **Withdrawn**.

If nobody answers before the request times out, Ensemblr refuses the call rather than let it through, and the timeline says "nobody answered in time."

Control-layer requests from an agent follow the Permission mode. A change to the Workspace, such as merging a pull request, runs on Workspace trusted, asks you on Approval required and is refused on Read only. AFK refuses the merge outright. Changing Ensemblr's settings asks in every mode, and AFK refuses it. A peer conversation always asks, and so does a frontier model unless you approved it for the Workspace. The card reads "Claude Code wants to merge the pull request" with **Merge**, **Change setting** or **Allow** and **Deny**.

### Connectors

Each Connector of a Session is **Allowed**, **Ask first** or **Off**. Allowed runs under the Permission mode. Ask first asks you before each call in every mode. Off refuses its tools, though the Connector still starts. A change applies from the Session's next tool call. Codex runs some tools without asking Ensemblr, so those can't be set. See [Sessions](sessions.md) for the Connectors panel.

### Linked directories and Child worktrees

Two more write limits apply in every mode:

- A write into a linked directory is refused. A Session may read a linked directory but never change it with its file tools. A shell command can still write there unless your mode asks first.
- An agent working in a Child worktree writes only in its own worktree, plus the root's `.context/`. A write into the root or into a sibling child is refused, and the agent is told to report what should change so its orchestrator makes the change. See [Workspaces](workspaces.md) and [Orchestration](orchestration.md).

## What Ensemblr checks on every tool call

Every tool call from every Harness (Claude Code, Codex and Pi) goes to the Ensemblr daemon before it runs. The daemon answers from what it already knows about the Session, so the check is fast and never waits for you. A call is judged in this order, and each step runs only if the earlier ones passed:

1. **Ensemblr's own control tools** pass this check, because the control layer judges them itself.
2. **Connectors set to Off** are refused.
3. **Linked directory and Child worktree writes** are refused.
4. **Plan Mode's own tools.** Entering Plan Mode is refused. Submitting a plan is accepted only from a planning Session's main agent.
5. **Other agents started from a shell** are refused: a command such as `codex exec`, `claude -p` or `pi -p`. An agent starts another agent as an Ensemblr Session, where you can see, steer and stop it.
6. **Plan Mode and Read only:** a write, a command that isn't provably read-only and an unvouched tool are refused.
7. **AFK:** questions, history-rewriting and merging commands are refused.
8. **The compute queue:** a heavy command is refused with an instruction to use the queue.
9. **Connectors set to Ask first** ask you, or are refused under AFK.
10. The call passes, and the Permission mode then decides whether to allow it or ask you.

If Ensemblr can't check a call at all, it blocks it: "Ensemblr couldn't check it." The agent is told to retry once.

### Refusals

A refused call isn't an error in the Session. The agent receives a sentence saying what was refused and what to do instead, and the timeline shows a refused-tool row. Its Details line names the rule, for example **Rule: Permission mode: Read only**. The reasons you can see:

| Row says | Cause |
| --- | --- |
| "this Workspace is Read only" | Read only mode. |
| "Plan Mode was on, and it only reads" | Plan Mode. |
| "Ensemblr can't vouch for this tool" | An unlisted Connector tool in Plan Mode or Read only. |
| "AFK was on, so nothing could wait for you" | A question, an outside write on Workspace trusted or an Ask first call under AFK. |
| "AFK was on, and this merges or rewrites history" | The AFK deny list. |
| "heavy commands run through the Compute queue" | A heavy command outside the queue. |
| "agents start other agents as Ensemblr Sessions" | A shell command that starts another agent's CLI, such as `codex exec`. |
| "linked directories are read only" | A write under a linked directory. |
| "a child worktree's agent writes only in its own worktree" | A write outside the Child worktree. |
| "you turned its Connector off for this Session" | A Connector set to Off. |
| "only you turn Plan Mode on" | An agent tried to enter Plan Mode. |
| "Plan Mode is off" | An agent tried to submit a plan outside Plan Mode. |
| "only the main agent submits plans or asks you" | A sub-agent tried to submit a plan or ask a question. |
| "Ensemblr couldn't check it" | The check couldn't run. |
| "nobody answered in time" | An approval timed out. |

![Timeline rows for refused tool calls](images/agent-modes-refused.png)

### What the agent is told each turn

At the start of a turn Ensemblr adds a short block to the agent's instructions for each mode that is on. Plan Mode's block says that writes are refused until you approve and how to submit the plan. AFK's block says that you are away and where AFK stops, and adds the delivery loop. You don't see these blocks in the Session, but they explain why an agent behaves as it does. A mode switched on mid-turn is added to the running turn.

### Read-only tools

Plan Mode and Read only refuse a Connector tool they can't show is safe. To vouch for a tool, add it in **Settings**, **Harnesses**, **Read-only tools**: "Tools you trust to only read, so agents may use them without asking." The list has one row for **Claude Code** and one for **Pi**. On Claude Code only Connector tools (`mcp__` names) and `Skill` count. Codex has no list, so Plan Mode and Read only refuse all its Connector tools.

## The compute queue

Builds, test runs and installs can slow a machine that runs several agents. The compute queue runs these heavy commands through a small number of slots, one at a time by default, so the computer stays usable.

An agent that tries a heavy command in its shell, or in shell code that a context-mode tool runs, is refused with an instruction to run it through the `run_queued` control tool instead. The tool starts the command as a queue job and returns its result. Built-in heavy commands include test runners (`cargo test`, `vitest`, `jest`, `pytest`, `go test`), compilers and checkers (`cargo build`, `cargo check`, `cargo clippy`, `tsc`, `make`, `gradle`, `xcodebuild`), bundlers (`vite build`, `webpack`, `next build`), package builds and installs, and Nix builds. A `just` recipe isn't heavy unless you add it.

Plan Mode refuses `run_queued` outright, because running a job isn't reading.

### The queue panel

The queue panel sits in the sidebar above the footer, and is absent while the queue is empty. **Show Compute Queue** in the View menu brings it into view and shows "Nothing is in the Compute queue." when it is empty. Each row shows a job's command and its state: running with a clock, or **Queued #2**. Row actions:

| Action | When |
| --- | --- |
| **Start now** | The job is queued. Runs it past the slots. |
| **Cancel** | Cancels the job. |
| **Open log** | The job runs. Opens its log. |

![The compute queue panel at the foot of the sidebar with a running and two queued jobs](images/agent-modes-queue.png)

Hover a row for the job's card: who queued it (**Queued by**), its Workspace, where it **Runs in**, the **Last run** with its outcome and the **Usage** of the job running now. Logs are under `.context/compute-queue/` in the Workspace, and ending a Session cancels its jobs. Jobs live in the daemon's memory, so a restart starts with an empty queue.

### Settings

In **Settings**, **General**, the **Compute queue** group has:

| Setting | Meaning |
| --- | --- |
| **Use the Compute queue** | On by default. Off lets heavy commands run at once and starts queued work immediately. |
| **Commands at once** | How many jobs run together, 1 to 16. The default is 1. |
| **Niceness** | The priority jobs run at, from 0, the computer's usual priority, to 19, the lowest. The default is 10. |
| **Also heavy** | Command patterns the queue should hold too, one per line. |
| **Never heavy** | Command patterns the queue never holds, one per line. They win over every other list. |

A pattern is a command's leading words, with `*` allowed inside a word. For example, `just check` makes that recipe heavy. Agents can't change these settings.

## See also

- [Sessions](sessions.md) for Sessions, the Composer, Connectors and checkpoints
- [Workspaces](workspaces.md) for Workspaces, branches and Child worktrees
- [Orchestration](orchestration.md) for the control layer and `run_queued`
- [Review](review.md) for the pull request an AFK Session opens
- [Terminals and scripts](terminals.md) for `.ensemblr/settings.toml`
- [Settings](settings.md) for every Settings pane
