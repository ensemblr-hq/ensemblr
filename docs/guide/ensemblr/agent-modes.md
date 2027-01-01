# Plan Mode, AFK and Permission modes

This page covers the controls that decide what an agent may do in a Workspace: Plan Mode, AFK and the Permission mode. It also explains what Ensemblr checks on every tool call an agent makes, and what you see when a call is asked about or refused.

The three controls answer different questions:

| Control | Question it answers | Scope |
| --- | --- | --- |
| Plan Mode | Should the agent only read and plan for now? | One Session |
| AFK | Am I away, so the agent should finish without asking me? | One Session |
| Permission mode | How far may agents in this Workspace act without asking? | One Workspace |

## Plan Mode

Plan Mode makes the agent read and plan. Until you approve a plan, Ensemblr refuses every write except scratch files under `.context/`, and every command it can't vouch for as read-only. The plan is saved as a file in the Workspace, and you decide what happens next.

### Turn it on

Plan Mode is a per-Session toggle. Turn it on in any of these ways:

- Click the **Plan Mode** button in the Composer. The button is on when it wears the accent colour.
- Press `⌥⇧P` on macOS or `Alt+Shift+P` on Linux while the Composer has focus.
- Choose **Plan Mode** in the Edit menu, or from the command palette.

![The Composer with Plan Mode turned on](images/agent-modes-plan-on.png)

Only you turn Plan Mode on. If an agent calls its own Harness's "enter plan mode" tool, Ensemblr refuses it and tells the agent to carry on in the mode it is in. A sub-agent's chat tab has no toggle, because it takes its modes from the Session that started it (see [Orchestration](orchestration.md)).

Switching a mode leaves a divider in the timeline: **Switched to Plan Mode**, with **AFK off** added when AFK was on. If you switch it on during a running turn, the agent picks it up in that turn.

![A timeline with the dividers Switched to Plan Mode and Switched to AFK · Plan Mode off between turns](images/agent-modes-mode-dividers.png)

### What the agent can and can't do

While Plan Mode is on, the agent can read files, search, browse the web, keep its own task list and start sub-agents. It can't write a file, except scratch files under `.context/` (never in `.context/plans/`, and not in a Read only Workspace). It can't run a command that changes anything, or use a Connector tool that isn't vouched for as read-only (see [Read-only tools](#read-only-tools)). A call Ensemblr can't classify is refused too. Plan Mode fails closed.

When Ensemblr refuses a call, the agent reads why and what to do instead, which in Plan Mode is to keep planning and submit the plan. The timeline shows the refusal as, for example, "Write was refused: Plan Mode was on, and it only reads."

Control-layer operations are limited as well. A planning agent can't start or type into a terminal, run a command in the compute queue, merge a pull request, merge or discard a Child worktree, create or update a Linear or Kaneo issue, resolve review comments, cut a Child worktree, or start a review. See [Orchestration](orchestration.md) for the control layer.

### Plan Mode needs the plan tool

The agent submits its plan through an Ensemblr tool, so a running Harness has to be connected to it. If the Harness is still connecting, Ensemblr waits up to ten seconds. If the tool doesn't connect, turning Plan Mode on is refused with **Plan Mode is unavailable because the Harness is not connected to Ensemblr’s plan tool. Reconnect it and try again.** You can switch Plan Mode on before a Session has started. The check then runs when the first message is sent.

![A notice at the top right saying Plan Mode is unavailable because the Harness is not connected to the plan tool](images/agent-modes-plan-tool-toast.png)

A message refused for this reason isn't lost:

- A Session's first message goes into its queue, which is held.
- A queued message stays in the queue, which is held. **Resume** gives the same reason until the tool connects.
- A later message that was never queued stays in the timeline as not sent, with **Retry** and **Edit prompt**.

When Ensemblr was sending by itself, from the queue or with **Continue at reset**, the timeline records why nothing went.

![The timeline recording that Plan Mode is unavailable because the plan tool is not connected](images/agent-modes-plan-tool-notice.png)

### Review a plan

When the agent submits its plan, the chat tab shows a Plan card in the timeline. The card carries the plan's title, its revision number and the plan's Markdown, cut short with **Show more** and **Show less**. The Composer's header becomes a review bar reading **Plan ready for review**, followed by the title.

![A plan card in the timeline with the plan review bar above the Composer](images/agent-modes-plan-review.png)

The Session needs you, and Send is locked: "Sending waits for your decision. What you write goes with Approve." The bar has these actions:

| Action | What happens |
| --- | --- |
| **Open plan** | Opens the plan's file in a preview tab, or shows its card in the timeline. |
| **Approve** | Plan Mode goes off and the agent implements the plan. Whatever you typed in the Composer is sent with it. |
| **Refine** | The Composer unlocks. Write what to change, and the agent revises the whole plan. |
| **Hand off** | A new Session in this Workspace implements the plan. The menu lets you pick that Session's model; **Same Model** keeps this Session's. |

![The Hand off menu open over a plan card, offering Same Model and the models of two providers](images/agent-modes-hand-off.png)

After **Refine**, the review bar reads **Refining the plan; send your changes**.

![A plan card followed by the Refining the plan bar above the unlocked Composer](images/agent-modes-refining.png)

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

- **Questions are refused** (see [Questions](sessions.md#questions)). The agent is told that you are away, to take the most defensible reading, act on it and list its assumptions under an **Assumptions** heading in its final message.
- **Approvals are granted for you.** A call that Approval required mode would ask about is allowed without asking. A Workspace on Workspace trusted asks only about a file tool's writes outside the Workspace and Connectors set to **Ask first**, so it has little to approve.
- **A file tool's writes outside the Workspace depend on the Permission mode.** On Workspace trusted they need your confirmation, so Ensemblr refuses them and tells the agent to put scratch files under the Workspace's `.context/` folder instead of `/tmp`. The exception is a write of a kind you already allowed for this Session: that allowance still holds under AFK, and the write goes through. On Approval required, AFK allows them like any other call that mode would ask about. Read only refuses them. A shell command on Workspace trusted runs without asking, wherever it writes.
- **Merges and history rewrites are refused.** See [Never merges](#never-merges).
- **Connectors set to Ask first are refused**, because nobody is there to ask.
- **Ensemblr asks the system not to sleep** while an AFK turn runs, even with **Keep the computer awake while agents work** off. It requests a block on idle sleep, so a system that can't grant it may still sleep.
- **Some control operations are refused:** starting a peer Session, starting a Session on a frontier model, and waiting on a Session started with AFK.

Every refusal appears in the timeline with the rule behind it, such as "AFK was on, so nothing could wait for you."

### The delivery loop

When AFK is on and a turn changes code, Ensemblr gives the agent a delivery loop to follow. The loop ends in an open pull request:

1. Plan in writing, weighing at least one alternative.
2. Build, and revise the plan when the code teaches something.
3. Review the change, or have it reviewed. The agent says in its report which it chose.
4. Judge each finding, fix the ones that hold, run the checks and read the change again. Rounds repeat until one finds nothing new. If the plan itself proves wrong twice, the agent stops and reports without opening a pull request.
5. Commit, bring in the base, push and open a pull request, or update the one the branch already has.
6. Watch the checks. A failed check is a new finding: the agent fixes it with a new commit, never an amended one. It reads reviews and line comments but never replies to, resolves or dismisses a thread. Once the checks settle, it brings in the base again.
7. Report: the path taken, the assumptions, the findings it disagreed with, what the checks and reviewers said, when the base came in and how each conflict was resolved, and what is still red or unfinished.

To bring in the base, the agent fetches it. If the Workspace's branch is behind, it rebases onto the base, resolves any conflicts and runs the checks again. You can merge one Workspace while others run with AFK on, and they pick up the change before they report. There is no need to turn AFK off. Three limits apply:

- After two of these rounds on an open pull request, the agent leaves a base that only moved alone and says so in its report. It still resolves a conflict.
- A Session that has already reported doesn't start again when the base moves. Send it a message, or use **Resolve conflicts**.
- A branch that carries another repository's commits gets the base merged in instead, because those commits keep their ids.

A change that fits one reading, whose checks settle whether it is correct and whose shape was decided up front can take a short path. The short path skips steps 1, 3 and 4, but the agent still reads its diff back before it ships. A question gets an answer, not a pull request, and a one-line correction you named is made directly.

A Session started to help another agent (a reviewer, say) leaves its change in the working tree for that agent to commit, unless it works in a Child worktree, where it commits. A `/factory:` command's own delivery steps replace the loop, and the rule against merging still holds.

The pull request then continues in [Review](review.md).

### Never merges

While AFK is on, Ensemblr refuses shell commands such as the ones below and tells the agent to leave them for you. It checks a command in the agent's own shell, in shell code that a context-mode tool runs, in a job sent to the [compute queue](#the-compute-queue) with `run_queued`, and in a line typed into a Dock terminal with `write_terminal`. A refused job is never queued, and a refused line is never typed.

- `gh pr merge`, and many `gh api` calls that merge, queue, auto-merge, close or reopen a pull request, or that review it, comment on its lines, or answer, resolve or dismiss a review
- `gh pr review`, `comment`, `close` and `reopen`, and `gh issue close` and `reopen` on a pull request's address
- `glab mr merge` (or `accept`), `approve`, `unapprove`, `revoke`, `note`, `comment`, `close`, `reopen`, `delete` and `update --auto-merge`, and many `glab api` calls that do the same, delete a merge request or change a merge train
- `gh api` and `glab api` calls that delete a branch, and `gh api` calls that rename or force-move one
- `gh api graphql` and `glab api graphql` with a request body or the query read from a file, or a query that starts with a variable or a `$(…)` substitution
- `glab` commands that print secrets: `variable`, `config get token`, `auth status --show-token`, `ci get --with-variables`, and `glab api` on variables or tokens
- `alias set` and `alias import` of `gh` and `glab`, because an alias can hide a refused command
- `git push` with `--force`, `--mirror`, `--delete` or `--prune`, or with a refspec that starts with `+` or `:`
- `git commit --amend`, `git filter-branch` and `git filter-repo`

Commenting on an issue (`gh issue comment`, or an issue's comments endpoint) stays allowed, although it also reaches a pull request's conversation. So does `gh issue close` with a number, which closes a pull request when the number is one.

Ensemblr recognizes these commands by their text, so an unusual form of one can get through. If a merge must never happen without you, protect the branch on GitHub or GitLab.

Rebasing, pulling and merging the base into the Workspace's branch are allowed, so the agent can keep the branch up to date and resolve conflicts. It may push a rebased branch with `git push --force-with-lease`. A merge tool from a Connector is refused when its name pairs "merge" or "accept" with "pull", "pr", "mr" or "merge request".

This list guards against an agent's habits. It is not a security boundary: a script that calls `gh` by another route isn't caught.

## Permission modes

The Permission mode sets how far agents in a Workspace act without asking. There are three.

| Mode | What agents may do | What asks |
| --- | --- | --- |
| **Workspace trusted** (default) | Edit files inside the Workspace, and run any shell command, Connector tool or sub-agent. | A file tool's write outside the Workspace, and a Connector set to **Ask first**. Shell commands run without asking, wherever they write. |
| **Approval required** | Read, and browse the web. | Every write, command, Connector tool and sub-agent. |
| **Read only** | Read, browse the web, ask you a question and keep its own task list. Nothing is changed. | Submitting a plan through the control layer, and a call to a Connector set to **Ask first** whose tool is vouched for as read-only. Everything else that would change something is refused without asking: a write, a command that isn't provably read-only, an Ensemblr sub-agent, a Connector tool that isn't vouched for as read-only, and a control-layer change to a Workspace. A Harness's own sub-agent may start, and its calls are checked the same way. |

"Inside the Workspace" means the Workspace's worktree and its `.context/` folder. A write that names no path, or a path under `~`, counts as outside. A Claude Code session's own memory files are always writable except in Read only.

Read only runs Plan Mode's classifier on every call. A shell command runs only if Ensemblr can show it only reads, and a Connector tool runs only if it is vouched for as read-only (see [Read-only tools](#read-only-tools)).

### Choose a mode

A Workspace's mode comes from the first of these that is set:

1. **The Workspace itself.** Open the model picker (`⌥P` on macOS, `Alt+P` on Linux) and use the Permission mode control in its footer.

   ![The model picker open above the Composer with Workspace trusted in its footer](images/agent-modes-permission-footer.png)
2. **The Project.** In the Project's settings, the **Security** pane has a **Permission mode** section. It applies to this Project's agents on this computer, and a Workspace's own mode wins over it. **Follow config.json** leaves the choice to the layers below.
3. **config.json.** Repository rules and defaults in `config.json` can set a mode for matching Projects.
4. **Settings.** In **Settings**, the **General** pane has **Default permission mode** under **Agents**, which covers every Project that says nothing else.

![The General pane of Settings with Default permission mode under Agents, locked to Approval required by config.json](images/agent-modes-default-mode.png)

![The Security pane of repository settings with the Permission mode choices](images/agent-modes-permission-mode.png)

If nothing sets a mode, Workspace trusted applies. Neither the mode nor AFK nor Plan Mode is a `.ensemblr/settings.toml` key; see [Terminals and scripts](terminals.md) for what that file holds and [Settings](settings.md) for the panes.

### Approval prompts

When a mode asks, the Session shows an approval card in the Composer's place. Its title reads "Claude Code wants to use Bash", naming the Harness and the tool. A line under the title says why you are asked:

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

The timeline keeps your answer: **Allowed**, **Allowed for this Session** or **Denied**. A request the Harness withdrew shows **Withdrawn**.

If nobody answers before the request times out, Ensemblr refuses the call rather than let it through, and the timeline says "nobody answered in time."

Control-layer requests from an agent follow the Permission mode. A change to the Workspace, such as merging a pull request, runs on Workspace trusted, asks you on Approval required and is refused on Read only. AFK refuses the merge outright. Agents in a Workspace can't change Ensemblr's settings. A peer Session always asks, and so does a frontier model unless you approved it for the Workspace. The card reads "Claude Code wants to merge the pull or merge request" with **Merge** or **Allow**, and **Deny**.

![A card asking to merge the pull or merge request, with Deny and Merge buttons](images/agent-modes-confirm-merge.png)

### Connectors

Each Connector of a Session is **Allowed**, **Ask first** or **Off**. Allowed runs under the Permission mode. Ask first asks you before each call in every mode. Off refuses its tools, though the Connector still starts. A change applies from the Session's next tool call. Codex runs some tools without asking Ensemblr, so those can't be set. See [Sessions](sessions.md) for the Connectors panel.

![An approval prompt for a Linear tool of a Connector set to Ask first, with only Deny and Allow](images/agent-modes-approval-connector.png)

### Linked directories and Child worktrees

Two more write limits apply in every mode:

- A write into a linked directory is refused. A Session may read a linked directory but never change it with its file tools. A shell command can still write there unless your mode asks first.
- An agent working in a Child worktree writes with its file tools only in its own worktree, plus the root's `.context/`. A write into the root or into a sibling child is refused, and the agent is told to report what should change so its orchestrator makes the change. A shell command can still write there unless your mode asks first. See [Workspaces](workspaces.md) and [Orchestration](orchestration.md).

## What Ensemblr checks on every tool call

Muse Code asks the daemon through two hooks, and a call runs only when both allow it. A hook in the repository's `.muse/hooks.json` doesn't run, and neither do your own Muse hooks and plugins. A repository's `.mcp.json` servers start before anything is asked, as they do for Claude Code, and their tools are checked like any other. A shell call that asks to leave Muse's sandbox is refused.

Every tool call from every Harness (Claude Code, Codex, Pi and Muse Code) goes to the Ensemblr daemon before it runs. The daemon answers from what it already knows about the Session, so the check is fast and never waits for you. A call is judged in this order, and each step runs only if the earlier ones passed:

1. **A Session you stopped** has its main agent's calls refused.
2. **Ensemblr's own control tools** pass this check, because the control layer judges them itself.
3. **Connectors set to Off** are refused.
4. **A file tool's write into a linked directory or, from a Child worktree, another worktree** is refused.
5. **Plan Mode's own tools.** Entering Plan Mode is refused. Submitting a plan is accepted only from a planning Session's main agent.
6. **Other agents started from a shell** are refused: a command such as `codex exec`, `claude -p`, `pi -p` or `muse exec` (`muse serve`, `muse acp` and `muse attach`, which bridges to a running Muse Code session, too). An agent starts another agent as an Ensemblr Session, where you can see, steer and stop it.
7. **Plan Mode and Read only:** a write (except Plan Mode's scratch files), a command that isn't provably read-only and an unvouched tool are refused.
8. **AFK:** questions and the commands under [Never merges](#never-merges) are refused.
9. **The compute queue:** a heavy command is refused with an instruction to use the queue.
10. **Connectors set to Ask first** ask you, or are refused under AFK.
11. The call passes, and the Permission mode then decides whether to allow it or ask you.

If Ensemblr can't check a call at all, it blocks it: "Ensemblr couldn't check it." The agent is told to retry once.

### Refusals

A refused call isn't an error in the Session. The agent receives a sentence saying what was refused and what to do instead, and the timeline shows a refused-tool row. Its Details line names the rule, for example **Rule: Permission mode: Read only**. A row offers to undo its cause where it can: **Change permission mode** (a menu of the three modes), **Turn Plan Mode off**, **Turn AFK off** or **Open Connectors**. The reasons you can see:

| Row says | Cause |
| --- | --- |
| "this Workspace is Read only" | Read only mode. |
| "Plan Mode was on, and it only reads" | Plan Mode. |
| "Ensemblr can't vouch for this tool" | A Connector tool that isn't vouched for as read-only, in Plan Mode or Read only. |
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

![Timeline rows for refused tool calls, with buttons to change the Permission mode and turn Plan Mode or AFK off](images/agent-modes-refused.png)

![The Change permission mode menu under a refused row, with Read only checked](images/agent-modes-refused-menu.png)

### What the agent is told each turn

At the start of a turn Ensemblr adds a short block to the agent's instructions for each mode that is on. Plan Mode's block says that writes are refused until you approve and how to submit the plan. AFK's block says that you are away and where AFK stops, and adds the delivery loop. You don't see these blocks in the Session, but they explain why an agent behaves as it does. A mode switched on mid-turn is added to the running turn.

### Read-only tools

Plan Mode and Read only refuse a Connector tool they can't show is safe. To vouch for a tool, add it to `app.providers.claudeReadOnlyTools` or `app.providers.piReadOnlyTools` in `config.json`. **Settings**, **Harnesses** shows each list under **Read-only tools** ("Tools you trust to only read, so agents may use them without asking."), on the **Claude Code**, **Pi** and **Muse Code** tabs. On Claude Code only Connector tools (`mcp__` names) and `Skill` count. On Claude Code, a tool its Connector itself declares read-only and not destructive also passes, without being listed. Muse Code has `app.providers.museReadOnlyTools`, shown on its tab, for MCP tools and `Skill`. Codex has no list, so Plan Mode and Read only refuse all its Connector tools.

![The Claude Code tab of the Harnesses pane with an empty Read-only tools list](images/agent-modes-read-only-tools.png)

### Skills that run commands

A Claude Code skill can run a command while it loads, with a line such as `` !`git status` `` or a ` ```! ` block. Ensemblr checks each of these commands the way it checks the agent's own. The rules above can refuse one, and the Permission mode applies to the rest, so Approval required asks you about it whether you typed the skill or the agent loaded it. A refused command doesn't run; the skill still loads, without that output.

Claude Code also checks these commands itself, as it does in a terminal. If it would have to ask about one, the whole skill fails to load, unless the skill's `allowed-tools` or your own Claude Code rules allow that command.

This needs Claude Code 2.1.332 or later. On an older version, a skill that runs a command doesn't load in Ensemblr.

## The compute queue

Builds, test runs and installs can slow a machine that runs several agents. The compute queue runs these heavy commands through a small number of slots, one at a time by default, so the computer stays usable.

An agent that tries a heavy command in its shell, or in shell code that a context-mode tool runs, is refused with an instruction to run it through the `run_queued` control tool instead. The tool starts the command as a queue job and returns its result. Built-in heavy commands include test runners (`cargo test`, `vitest`, `jest`, `pytest`, `go test`), compilers and checkers (`cargo build`, `cargo check`, `cargo clippy`, `tsc`, `make`, `gradle`, `xcodebuild`), bundlers (`vite build`, `webpack`, `next build`), package builds and installs, and Nix builds. A `just` recipe isn't heavy unless you add it.

Plan Mode refuses `run_queued` outright, because running a job isn't reading.

### The queue panel

The queue panel sits in the sidebar above the footer, and is absent while the queue is empty. **Show Compute Queue** in the View menu brings it into view, or says "Nothing is in the Compute queue." when it is empty. When the app has several Environments, each row also names the computer whose queue holds the job. Each row shows a job's command and its state: running with a clock, or **Queued #2**. Row actions:

| Action | When |
| --- | --- |
| **Start now** | The job is queued. Runs it past the slots. |
| **Cancel** | Cancels the job. |
| **Open log** | The job runs and isn't an automation's. Opens its log. |

![The compute queue panel at the foot of the sidebar with a running and two queued jobs](images/agent-modes-queue.png)

Hover a row for the job's card: the command with a copy button, its progress or place in line, who queued it (**Queued by**), when (**Queued**), its Workspace, where it **Runs in**, its **Log** file, the **Last run** with its outcome and the **Usage** of the job running now. A job that a Project automation started shows **Automation** and what it **Belongs to**. Logs are under `.context/compute-queue/` in the Workspace, and closing a Session cancels its jobs. Jobs live in the daemon's memory, so a restart starts with an empty queue.

![A job card open over the sidebar's compute queue, showing progress, who queued the job and what it uses](images/agent-modes-job-card.png)

### Settings

In **Settings**, **General**, the **Compute queue** group has:

| Setting | Meaning |
| --- | --- |
| **Use the Compute queue** | On by default. Off lets heavy commands run at once and starts queued work immediately. |
| **Commands at once** | How many jobs run together, 1 to 16. The default is 1. |
| **Niceness** | The priority jobs run at, from 0, the computer's usual priority, to 19, the lowest. The default is 10. |
| **Also heavy** | Command patterns the queue should hold too, one per line. |
| **Never heavy** | Command patterns the queue never holds, one per line. They win over every other list. |

The pane shows the two pattern lists; edit them in `config.json`, as `app.computeQueue.extraPatterns` and `app.computeQueue.exemptPatterns`. A pattern is a command's leading words, with `*` allowed inside a word. For example, `just check` makes that recipe heavy. Agents can't change these settings.

![The Compute queue group in Settings, General, with one pattern under Also heavy and one under Never heavy](images/agent-modes-queue-settings.png)

## See also

- [Sessions](sessions.md) for Sessions, the Composer, Connectors and checkpoints
- [Workspaces](workspaces.md) for Workspaces, branches and Child worktrees
- [Orchestration](orchestration.md) for the control layer and `run_queued`
- [Review](review.md) for the pull request an AFK Session opens
- [Terminals and scripts](terminals.md) for `.ensemblr/settings.toml`
- [Settings](settings.md) for every Settings pane
