# Ensemblr's control tools

Generated from the control layer's table by
`apps/ensemblr/crates/ensemblr-control/tests/reference.rs`. Don't edit it by hand: change the
table, an argument's doc comment or a tool's description, then run
`GOLDEN_UPDATE=1 cargo nextest run -p ensemblr-control --test reference`.

Agents drive Ensemblr with these tools. Pi holds each tool as it is named here, and Claude Code,
Codex and Muse Code hold it with the prefix `mcp__ensemblr__`. The eleven ops at the end have no tool: only
`POST /invoke` serves them, and only the Ensemblr Bridge's token may call the last seven.

Each tool lists:

- its gate. A read runs in every Permission mode and may look at any Workspace. A write follows
  the Workspace's Permission mode and acts only on the caller's own Workspace. A settings change
  always asks the user, and a plan submission asks only under Read only. A memory write asks
  nothing, and Read only refuses it. Spawn, terminal and queue mean the call also spends that
  budget of the caller's tree.
- who it is withheld from. They don't see the tool, and a call to it is refused with
  `denied-scope`.
- whether it blocks. A blocking tool has no dispatch deadline, and over MCP it streams
  heartbeats while it waits.

## Tools

### `ensemblr_spawn_chat_tab`

Op `spawnChatTab`. Gate: write, spawn. Withheld from sub-agents; the Concierge; roots that delegate through their Harness.

Opens an empty chat tab in your Workspace, with `title` if you pass one, and answers its `chatTabId`. The tab holds no Session until `ensemblr_start_conversation` starts one in it with that `chatTabId`. Start a sub-agent with `ensemblr_start_conversation` alone unless you need the tab first: it counts toward the spawns a minute like a sub-agent does.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `title` | string | no | The new chat tab's title. |

### `ensemblr_start_conversation`

Op `startConversation`. Gate: write, spawn. Withheld from Leaves; roots that delegate through their Harness. Blocks.

Starts a Session in a new chat tab and sends it `prompt`: a sub-agent of yours, one level down, unless you pass `peer: true`. Answers `{chatTabId, agentSessionId}`; keep both, for `ensemblr_wait_for_agents`, `ensemblr_send_follow_up` and `ensemblr_close_tab`. Give it a short `title`. Consult `ensemblr_list_models` first, prefer the model tagged for the task's role, and pass `model` and a supported `thinkingLevel` explicitly. Role tags are preferences: a task-specific reason may justify another model or higher thinking. Omitting both values retains the caller's model and thinking for compatibility, not role-based selection; naming a model without `thinkingLevel` uses its default. With `wait: true` it blocks until the sub-agent's first turn ends and adds `result` (`completed`, `timeout` or `interrupted`), `report` (its last message) and `reportTruncated`, or `reportError` in their place when the report can't be read; without it, collect the report with `ensemblr_wait_for_agents`. `worktree: "new"` with a `worktreeName` first cuts a Child worktree from your Workspace's HEAD and opens the Session there, and the answer adds `{worktreeId, branch, path, rootUncommitted}`; the id of a live child opens it in that child; left out, it opens in your own worktree. Only an Orchestrator may pass `worktree`. `peer: true` opens a second Orchestrator in your Workspace: it needs a `title`, refuses `wait`, and always asks the user first. A model of the frontier tier asks the user first too. Every start counts toward your tree's spawns a minute, and `denied-rate` means wait a minute; `denied-quota` means you are at the deepest level, or past a lifetime cap the user set.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `afkMode` | boolean | no | Start it with AFK on (the Concierge and automation runs only). |
| `chatTabId` | string | no | An empty chat tab from `spawn_chat_tab` to start it in. |
| `model` | string | no | The model id, from `list_models`; inherited when left out. |
| `peer` | boolean | no | Start a peer orchestrator rather than a sub-agent; needs `title`. |
| `planMode` | boolean | no | Start it in Plan Mode (the Concierge and automation runs only). |
| `prompt` | string | yes | What the new conversation is asked to do. |
| `thinkingLevel` | string | no | A thinking level on the model's own ladder. |
| `title` | string | no | The chat tab's title. |
| `wait` | boolean | no | Wait for its first report before answering. |
| `workspaceId` | string | no | The Workspace to start it in (the Concierge and automation runs only). |
| `worktree` | string | no | The worktree to start it in (ADR 0206): `"new"`, with `worktreeName`, cuts a Child worktree from the Workspace's HEAD; the id of a live child opens it there. Left out, it opens in your own worktree. Only an Orchestrator (depth 0) may pass it; a sub-agent that does is refused with `denied-scope`. |
| `worktreeName` | string | no | The new Child worktree's name; with `worktree: "new"` only. |

### `ensemblr_send_follow_up`

Op `sendFollowUp`. Gate: write. Withheld from Leaves; roots that delegate through their Harness. Blocks.

Sends `prompt` to a Session you started (`agentSessionId`). It skips that Session's queue: a running turn takes it at once, as a steer, and an idle Session starts a turn with it. Answers `{agentSessionId, delivered}`, where `delivered` is `steered`, `started`, or `queued` when the Harness can't take a steer now and the message waits for the turn to end; with `wait: true` it blocks until the turn that took it ends and adds `result` (`completed`, `timeout` or `interrupted`), `report` and `reportTruncated`, or `reportError` in their place when the report can't be read. If your queued message is removed before it is sent, the call answers `delivered: "queued"`, `result: "interrupted"`, and a note saying it was removed, without a report. A stopped sub-agent of yours resumes with its history, and if its chat tab was closed, the tab opens again first and the answer adds `reopened: true`. Another Orchestrator's sub-agent, or a stopped root (a Concierge Task may resume the stopped root of any tree it reaches, and reopen its closed tab), is refused with `denied-scope`; a closed chat tab that isn't your own sub-agent's answers `not-found`.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `agentSessionId` | string | yes | The conversation to send it to. |
| `prompt` | string | yes | The message. |
| `wait` | boolean | no | Wait for its report before answering. |

### `ensemblr_wait_for_agents`

Op `waitForAgents`. Gate: read. Withheld from Leaves; roots that delegate through their Harness. Blocks.

Blocks until Sessions you started settle, without polling. `targets` defaults to your own sub-agents that are still open; a peer or a review has to be named. A target has settled when no turn runs in it. `mode: "first"` (the default) returns when one target settles, `mode: "all"` when every one has; in either mode a target that signals `need_decision` or `blocked` ends the wait at once. Answers `{completed, pending, timedOut, interrupted?, note?}`; each entry is `{agentSessionId, chatTabId, title, status, lastMessage, reportTruncated?, signal?, contextUsage}`, with `status` one of `starting`, `running`, `awaiting-approval`, `awaiting-answer`, `awaiting-plan-review`, `idle`, `failed` or `closed`. A settled entry whose report can't be read carries `reportError` in place of `lastMessage`. `reports: "brief"` cuts each `lastMessage` to its opening; read the whole of one with `ensemblr_get_last_message`. The wait lasts at most 300000 ms, and `timeoutMs` can only shorten it: `timedOut: true` is a lap, not a failure, so wait again on what is `pending`. `interrupted: "user-message"` means the user wrote to you: answer them first, then wait again. Waiting on a Session above you, or on another branch of your tree, would deadlock and is refused with `denied-scope`. Steer a target with `ensemblr_send_follow_up`.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `mode` | 'first' \| 'all' | no | `first` (the default) or `all`. |
| `reports` | 'full' \| 'brief' | no | `full` (the default) or `brief`. |
| `targets` | string[] | no | The conversations to wait on; your own live sub-agents when left out. |
| `timeoutMs` | number | no | How long to wait, at most 300000. |

### `ensemblr_notify_orchestrator`

Op `notifyOrchestrator`. Gate: read. Withheld from the Concierge.

Tells the Session that started you something, with `reason` and `message`. `need_decision` and `blocked` end its wait at once, so use them only when you can't produce your deliverable until someone answers; `progress` and `done` only inform. The signal is kept until its next wait reports it, and the answer is `{notified: true}`. Decisions you could take yourself belong in the `Open questions` of your final message instead. A Session nobody started gets `not-found`.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `message` | string | yes | What the orchestrator should read. |
| `reason` | 'need_decision' \| 'blocked' \| 'progress' \| 'done' | yes | Why. |

### `ensemblr_message_concierge`

Op `messageConcierge`. Gate: write. Withheld from sub-agents; the Concierge.

Writes to the user's Concierge, with `reason` and `message` (at most 4000 characters); the sender is you, from your token. It answers `{status: "delivered", delivered: "concierge" | "notification"}`: `concierge` means Concierge took it; `notification` means it didn't, and the user sees it in Ensemblr, so put it in your final message too. A conversation may send 10 and 3 a minute; a Concierge follow-up to this Session starts the 10 over. When a Concierge Task started your tree or last steered its root, your message reaches that Task, and sub-agents started after it may send too.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `message` | string | yes | The message, at most 4000 characters. |
| `reason` | 'need_decision' \| 'blocked' \| 'brief_wrong' \| 'progress' \| 'done' | yes | Why. |

### `ensemblr_list_models`

Op `listModels`. Gate: read. Withheld from Leaves.

Lists the models you may start a Session on: `{allowedRuntimes, callerRuntime, crossRuntimeDelegationEnabled, defaultModelId, models}`, each model `{id, runtime, vendor, displayName, roles, tier, thinkingLevels, thinkingAxis}`. `runtime` is the Harness (`claude`, `codex`, `pi` or `muse`), not the company behind the model (`vendor`). The list holds only your Harness's models unless the user allowed delegating across Harnesses. `roles` are the advisory roles the user tagged the model for, `thinkingLevels` its ladder for `thinkingLevel`, and a `frontier` `tier` asks the user before a Session starts on it. Consult this catalogue before delegating: prefer the role-tagged models, justify departures, and choose thinking for the task instead of inheriting the highest level. Native delegation can use only the models and thinking controls its Harness supports.

No arguments.

### `ensemblr_close_tab`

Op `closeTab`. Gate: write. Withheld from Leaves.

Closes a chat tab of your Workspace by its `chatTabId`: the tab goes now, and a Session still running its turn finishes it and then stops. Its record and last message stay readable. Its own sub-agents' open tabs close with it, and the answer lists them in `alsoClosed`. Answers `{closed}`; a tab that is closed already, or the Workspace's last open chat tab, is left as it is. Close a sub-agent's tab as soon as you hold its report.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `chatTabId` | string | yes | The chat tab to close. |

### `ensemblr_start_terminal`

Op `startTerminal`. Gate: write, terminal. Withheld from nobody.

Starts a terminal of your Workspace: its setup script (`kind: "setup"`), a run script (`kind: "run"`, with `scriptName` from `ensemblr_list_run_scripts`; without one, the repository's default), or a shell (`kind: "spawn"`). A run script is where a dev server or a watcher runs: the user sees it in the Dock, and every agent of the Workspace shares it. The Workspace runs one setup script and one run script at a time, so read `ensemblr_list_terminals` first: use the one you need if it runs already, and when another holds the slot, use a shell rather than stop it. `restart: true` replaces a setup or run script already running; without it that is `conflict`, naming the terminal that holds the slot. A heavy script waits in the compute queue and answers `{queued, note}`; otherwise `{terminalId}`. Read it with `ensemblr_read_terminal_output` and stop it with `ensemblr_stop_terminal`. At most 8 terminals open per tree and 10 starts a minute; a refused start costs nothing. Refused while planning. The Concierge names the Workspace with `workspaceId` and starts only its setup or run scripts.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `kind` | 'setup' \| 'run' \| 'spawn' | yes | `setup`, `run` or `spawn` (a shell). |
| `restart` | boolean | no | Stop the one already running and start it again (with `setup` or `run` only). |
| `scriptName` | string | no | Which run script, from `list_run_scripts` (with `run` only). |
| `workspaceId` | string | no | The Workspace to act in. The Concierge, which has none of its own, names one; every other caller acts in its own and leaves it out. |

### `ensemblr_list_run_scripts`

Op `listRunScripts`. Gate: read. Withheld from nobody.

Lists the run scripts `.ensemblr/settings.toml` declares: `{scripts}`, each `{name, command, default, icon?}`. Pass a `name` as `ensemblr_start_terminal`'s `scriptName` with `kind: "run"`. The Concierge names the Workspace with `workspaceId`.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `workspaceId` | string | no | The Workspace to act in. The Concierge, which has none of its own, names one; every other caller acts in its own and leaves it out. |

### `ensemblr_stop_terminal`

Op `stopTerminal`. Gate: write. Withheld from nobody.

Stops a terminal of your Workspace, named by `terminalId` or by `kind` (`setup` or `run`), exactly one of them. `close: true` also closes its dock tab, which frees its place in your tree's open-terminal count. Answers `{terminalId, stopped, closed}`. `ensemblr_list_terminals` shows the ids. The Concierge names a script by `kind` with `workspaceId`.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `close` | boolean | no | Also close its dock tab. |
| `kind` | 'setup' \| 'run' | no | `setup` or `run`; or name it by `terminalId`, not both. |
| `terminalId` | string | no | The terminal; or name it by `kind`, not both. |
| `workspaceId` | string | no | The Workspace to act in. The Concierge, which has none of its own, names one; every other caller acts in its own and leaves it out. |

### `ensemblr_write_terminal`

Op `writeTerminal`. Gate: write. Withheld from the Concierge.

Types `input` into a terminal of your Workspace; end it with a newline to submit a line. Answers `{terminalId, written}`. A heavy command typed at a shell is refused with `denied-scope`: run it with `ensemblr_run_queued`. Read what it printed with `ensemblr_read_terminal_output`. Refused while planning.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `input` | string | yes | What to type; end a line with `\n` to submit it. |
| `terminalId` | string | yes | The terminal. |

### `ensemblr_read_terminal_output`

Op `readTerminalOutput`. Gate: read. Withheld from nobody.

Reads what a terminal printed, named by `terminalId` or by `kind` (`setup` or `run`), exactly one of them: `{terminalId, output, truncated, command?}`. `command` names the program in a shell's foreground as last seen, twice a second; a shell builtin, or a line the shell hasn't started yet, shows none. The output is made readable (escape codes dropped, carriage returns and backspaces applied) unless you pass `ansi: true`. `ensemblr_list_terminals` shows the ids.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `ansi` | boolean | no | Keep the escape codes. |
| `kind` | 'setup' \| 'run' | no | `setup` or `run`; or name it by `terminalId`, not both. |
| `terminalId` | string | no | The terminal; or name it by `kind`, not both. |

### `ensemblr_run_queued`

Op `runQueued`. Gate: write, queue. Withheld from the Concierge. Blocks.

Runs a heavy `command` (a test suite, a build, a type check, an install, a Nix build) through Ensemblr's compute queue, which every agent of the app shares, in your Workspace with its full environment; `cwd` is a directory relative to the Workspace's root. Ensemblr refuses those commands in a shell. By default it blocks until the job ends and answers `{jobs, timedOut?, interrupted?, note}`, each job `{jobId, label, state, position, exitCode, signal, waitedMs, ranMs, tail, omittedChars, logPath}`: the end of the output in `tail`, the whole of it at `logPath`. The wait lasts at most 300000 ms: `timedOut: true` is a lap, not a failure, and the job keeps its place, so collect it with `ensemblr_wait_for_job`. `wait: false` queues it and answers at once. `interrupted: "user-message"` means the user wrote to you: answer them first. Queue a command once: a duplicate takes a second slot. A tree may hold 6 unfinished jobs, and queue 20 a minute.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `command` | string | yes | The heavy command: a build, a test suite, a typecheck. |
| `cwd` | string | no | Where it runs, relative to the Workspace's root. |
| `label` | string | no | What the queue shows it as. |
| `timeoutMs` | number | no | How long to wait, at most 300000. |
| `wait` | boolean | no | Wait for it (the default); `false` queues it and answers at once. |

### `ensemblr_wait_for_job`

Op `waitForJob`. Gate: read. Withheld from the Concierge. Blocks.

Blocks until compute-queue jobs end: `jobIds`, or every unfinished job your Session queued. Answers like `ensemblr_run_queued`, with the same lap: `timedOut: true` means wait again on the same ids, not queue them again; `interrupted: "user-message"` means answer the user first. A job of another Workspace is `not-found`.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `jobIds` | string[] | no | The jobs; every unfinished job of yours when left out. |
| `timeoutMs` | number | no | How long to wait, at most 300000. |

### `ensemblr_cancel_job`

Op `cancelJob`. Gate: write. Withheld from the Concierge.

Cancels a compute-queue job of your Workspace, waiting or running, by `jobId`, and answers `{job}` with its last state.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `jobId` | string | yes | The job. |

### `ensemblr_open_tab`

Op `openTab`. Gate: write, spawn. Withheld from sub-agents; the Concierge.

Opens a view in the user's window: a file (`variant: "file"` with `filePath`), a file's diff (`"diff"` with `filePath`), or a comment (`"comment"` with `commentBody`). `filePath` is relative to the Workspace's root and stays inside it. Answers `{chatTabId}` for the view, and succeeds with a note when no window is open. Counts as a spawn.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `commentBody` | string | no | The comment's text (`comment`). |
| `filePath` | string | no | The file, relative to the Workspace's root (`file` and `diff`). |
| `prNumber` | number | no | A pull request's number. |
| `turnId` | string | no | The turn whose change to show. |
| `variant` | 'file' \| 'diff' \| 'comment' | yes | `file`, `diff` or `comment`. |

### `ensemblr_focus_tab`

Op `focusTab`. Gate: write. Withheld from nobody.

Brings a chat tab of your Workspace to the front of the user's window, by `chatTabId`, and answers `{focused}`. A closed tab of a sub-agent in your own tree (your sub-agent, or one below it) opens again first, and the answer adds `reopened: true`; any other closed tab stays closed and answers `focused: false`. `ensemblr_list_tabs` shows the ids.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `chatTabId` | string | yes | The chat tab to bring forward. |

### `ensemblr_focus_dock_tab`

Op `focusDockTab`. Gate: write. Withheld from nobody.

Brings a dock terminal to the front, named by `terminalId` or by `kind` (`setup` or `run`), exactly one of them, and answers `{focused}`. `ensemblr_list_terminals` shows the ids.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `kind` | 'setup' \| 'run' | no | `setup` or `run`; or name it by `terminalId`, not both. |
| `terminalId` | string | no | The terminal; or name it by `kind`, not both. |
| `workspaceId` | string | no | Another Workspace; your own when left out. |

### `ensemblr_focus_panel`

Op `focusPanel`. Gate: write. Withheld from nobody.

Brings a panel of the Workspace to the front: `agents`, `files`, `changes` or `checks`. Answers `{focused}`. After review comments or a push, end with `checks`.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `panel` | 'agents' \| 'files' \| 'changes' \| 'checks' | yes | `agents`, `files`, `changes` or `checks`. |
| `workspaceId` | string | no | Another Workspace; your own when left out. |

### `ensemblr_focus_workspace`

Op `focusWorkspace`. Gate: write. Withheld from every Workspace agent.

Brings a Workspace to the front of the user's window, by `workspaceId`, and answers `{focused}`. `ensemblr_list_workspaces` shows the ids.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `workspaceId` | string | yes | The Workspace to bring forward. |

### `ensemblr_create_workspace`

Op `createWorkspace`. Gate: write, spawn. Withheld from every Workspace agent.

Creates a Workspace in a Project (`projectId`) and brings it to the front. Give it a `name` in plain words, such as `Fix login redirect`. Ensemblr derives the new branch from that name and cuts it from `baseBranch` or the Project's default. Answers `{workspaceId, name, branch}`. A placeholder name such as `workspace`, `task`, `temp` or `test` is refused. `ensemblr_list_projects` shows the Projects.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `baseBranch` | string | no | The branch to start from; the Project's base when left out. Not with `source`. |
| `name` | string | yes | The Workspace's name in plain words, such as `Fix login redirect`. The branch is derived from the name. |
| `projectId` | string | no | The Project, from `list_projects`. An automation run leaves it out: it is the run's own Project. |
| `source` | object | no | Where the Workspace's branch comes from (an automation run's): the Project's base, an existing branch, a pull request, a Linear issue or a forge issue. Left out, it is the Project's base. Not with `baseBranch`. |

### `ensemblr_set_workspace_status`

Op `setWorkspaceStatus`. Gate: write. Withheld from sub-agents.

Moves your Workspace on the Board: `backlog`, `in-progress`, `in-review`, `done` or `canceled`. Answers `{workspaceId, status}`; `ensemblr_get_workspace_status` reads it.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `status` | 'backlog' \| 'in-progress' \| 'in-review' \| 'done' \| 'canceled' | yes | The column. |
| `workspaceId` | string | no | Another Workspace (the Concierge only); your own when left out. |

### `ensemblr_merge_pull_request`

Op `mergePullRequest`. Gate: write. Withheld from sub-agents.

Merges your Workspace's pull request (its merge request on GitLab) with `method` `squash`, `merge` or `rebase`. Ordinary requests default to squash. Commits carried from another repository must keep their IDs: they default to merge and refuse squash or rebase. If the repository forbids merge, leave the decision to the user in the app. Answers `merged` (with the request's number, requested method, close-out and base branch), `queued` (with the requested method), or `failed` with the reason; a failed merge is an answer, not an error. The merge also completes the Linear and Kaneo issues that closing lines in the request's description name (`Closes ENG-2`, on a line of its own), when the repository's Issue links name them or they are sub-issues of your linked issue, and `furtherIssues` says what became of each, with a `reason` for a failed one. It never archives the Workspace. Refused while planning and under AFK. Merge only when the user asked you to. The Concierge names the Workspace with `workspaceId`.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `method` | 'squash' \| 'merge' \| 'rebase' | no | `squash` (the ordinary default), `merge` or `rebase`. Carried commits default to merge and refuse squash or rebase. |
| `workspaceId` | string | no | The Workspace to act in. The Concierge, which has none of its own, names one; every other caller acts in its own and leaves it out. |

### `ensemblr_get_workspace_status`

Op `getWorkspaceStatus`. Gate: read. Withheld from nobody.

Reads a Workspace's place on the Board: `{workspaceId, status}`. Yours unless you pass `workspaceId`.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `workspaceId` | string | no | Another Workspace; your own when left out. |

### `ensemblr_list_projects`

Op `listProjects`. Gate: read. Withheld from every Workspace agent.

Lists the Projects: `{projects}`, each `{projectId, name, workspaceCount}`. Pass a `projectId` to `ensemblr_create_workspace`. The Concierge sees only the Projects its Concierge Task links.

No arguments.

### `ensemblr_list_workspaces`

Op `listWorkspaces`. Gate: read. Withheld from nobody.

Lists the open Workspaces: `{workspaces}`, each `{workspaceId, projectId, name, branch, status}`. The Concierge sees only those of the Projects its Concierge Task links.

No arguments.

### `ensemblr_list_worktrees`

Op `listWorktrees`. Gate: read. Withheld from the Concierge.

Lists your Workspace's Child worktrees, in every state: `{worktrees}`, each `{worktreeId, name, branch, path, ahead, behind, dirty, sessions, state}`. `ahead` and `behind` count commits against the root worktree's branch, `dirty` its uncommitted files, and `state` is `live`, `merged` or `discarded`. A root Session cuts one by starting a conversation with `worktree: "new"`.

No arguments.

### `ensemblr_merge_worktree`

Op `mergeWorktree`. Gate: write. Withheld from sub-agents; the Concierge.

Merges the Child worktree `worktreeId` back into your Workspace's root worktree, then closes its Sessions, stops its terminals and removes its folder and branch. Removing the Child worktree deletes any files git ignores there, except the shared .context. Copy anything you need first. Answers `{commit, filesChanged}`. It changes nothing and answers a refusal when the child's Sessions are still working, its folder has uncommitted changes, it holds nothing the root lacks, the merge conflicts, or the root worktree has uncommitted changes the merge would touch. Only an Orchestrator may call it.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `worktreeId` | string | yes | The Child worktree to merge back into the root worktree, from `list_worktrees`. Removing the Child worktree deletes any files git ignores there, except the shared .context. Copy anything you need first. |

### `ensemblr_discard_worktree`

Op `discardWorktree`. Gate: write. Withheld from sub-agents; the Concierge.

Throws the Child worktree `worktreeId` away: closes its Sessions, stops its terminals, removes its folder and branch, and keeps its work under a snapshot ref that the answer names as `{snapshotRef}`. Files git ignores are not in the snapshot and are deleted with the folder. Only an Orchestrator may call it.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `worktreeId` | string | yes | The Child worktree to throw away, from `list_worktrees`; its work stays under a snapshot ref, and files git ignores are deleted. |

### `ensemblr_list_tabs`

Op `listTabs`. Gate: read. Withheld from nobody.

Lists a Workspace's chat tabs, yours unless you pass `workspaceId`: `{tabs}`, each `{chatTabId, agentSessionId, title, subAgent, running, closed}`. `ensemblr_focus_tab` brings one to the front.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `workspaceId` | string | no | Another Workspace's tabs; your own when left out. |

### `ensemblr_list_terminals`

Op `listTerminals`. Gate: read. Withheld from nobody.

Lists a Workspace's terminals, yours unless you pass `workspaceId`: `{terminals}`, each `{terminalId, kind, scriptName?, running, exitCode?, command?}`, `command` the program a shell runs in its foreground. `ensemblr_read_terminal_output` reads one.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `workspaceId` | string | no | Another Workspace's terminals; your own when left out. |

### `ensemblr_set_name`

Op `setName`. Gate: write. Withheld from callers without a chat tab; the Concierge.

Names your chat tab with `title`: a few words for what this Session is doing. Answers `{applied, title, message}`. A title the user chose stays, and the answer is `applied: false`; that isn't an error, so don't retry.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `title` | string | yes | Your chat tab's title. |

### `ensemblr_set_branch_name`

Op `setBranchName`. Gate: write. Withheld from sub-agents.

Names your Workspace and its branch once. Pass a branch-style `name` of at most 120 characters. The Workspace's name uses the last segment written as words, such as `Fix login` for `fix-login`. Agent-proposed names keep the configured branch prefix: the daemon adds it unless already present. `userRequested: true` preserves the exact branch name the user requested. Answers `{applied, name, branchName, message}`. Once the Workspace is named it answers `applied: false`, unless you pass `userRequested: true` because the user asked for this name; a branch the Workspace adopted never moves, and the user's `git.renameWorkspaceOnBranch` setting decides over everything. `applied: false` isn't an error: don't retry, and never rename the branch with git. The Concierge names the Workspace with `workspaceId`.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `name` | string | yes | A branch-style name, at most 120 characters. The Workspace's name uses the last segment written as words. |
| `userRequested` | boolean | no | The user asked for this name, so it replaces one already set. |
| `workspaceId` | string | no | The Workspace to act in. The Concierge and an automation run, which have none of their own, name one; every other caller acts in its own and leaves it out. |

### `ensemblr_set_summary`

Op `setSummary`. Gate: write. Withheld from callers without a chat tab; the Concierge.

Records what this Session has covered: a `title` (at most 80 characters) and a `summary` (at most 4000). Longer fields are cut, not refused. Ensemblr also saves it in your Workspace as `.context/summaries/<session id>.md`, one file per Session that each call replaces, so a later chat of the Workspace can attach it. Answers `{capturedAtOrdinal, path?, message, truncated?}`: `path` is that file, relative to the Workspace, and is left out when the file couldn't be saved. Keep it current as the work moves.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `summary` | string | yes | What was done, at most 4000 characters. |
| `title` | string | yes | A short title, at most 80 characters. |

### `ensemblr_get_conversation_status`

Op `getConversationStatus`. Gate: read. Withheld from nobody.

Reads a Session's status: yours, unless you pass `agentSessionId`. Answers `{agentSessionId, status, hasFinalMessage, contextUsage, note?}`, with `contextUsage` `{contextWindow, tokens, percent}` or null when its Harness isn't running. At 50 % or more, `note` says what to do about a filling window. `hasFinalMessage: true` means its last report can still be read with `ensemblr_get_last_message`, even when it is closed. Don't poll this to wait for a Session; read its record with `ensemblr_read_conversation`.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `agentSessionId` | string | no | The conversation; your own when left out. |

### `ensemblr_get_last_message`

Op `getLastMessage`. Gate: read. Withheld from nobody.

Reads a Session's last turn whole, joined: `{agentSessionId, message, truncated}`. At most 32000 characters, cut from the oldest end, so the report that closed the turn is kept. It is there after the Session stops or its tab closes. To see what the Session ran, use `ensemblr_read_conversation`.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `agentSessionId` | string | yes | The conversation. |

### `ensemblr_read_conversation`

Op `readConversation`. Gate: read. Withheld from nobody.

Reads a Session's record, its tool calls with their arguments and results included, to check what it actually ran. Call it with `stat: true` first: `{entries, firstOrdinal, lastOrdinal}`. Then read a page from `fromOrdinal`: `{entries, nextOrdinal?, truncated}`, each entry with its `ordinal` and `kind`; a page cuts each field at 2000 characters and stops at 32000. `ordinal` reads one entry whole, up to 32000. `stat`, `ordinal` and `fromOrdinal` are alternatives, honoured in that order. `ensemblr_get_last_message` reads just the last turn.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `agentSessionId` | string | yes | The conversation. |
| `fromOrdinal` | number | no | A page starting at this entry. |
| `ordinal` | number | no | This one entry, whole. |
| `stat` | boolean | no | Only how many entries it has; read this first. |

### `ensemblr_get_workspace_diff`

Op `getWorkspaceDiff`. Gate: read. Withheld from nobody.

Reads your Workspace's change against its base branch: from where it left the base to the working tree, untracked files included. Call it with `stat: true` first: `{baseRef, files, summary}`, with no patch. Then read the whole diff, cut at 32000 characters on whole files with the rest named in `omittedFiles`, or one file with `filePath`, cut on its hunks. `filePath` and `stat` don't go together; `filePath` is relative to the Workspace's root. With `worktreeId` it reads that Child worktree's change against its merge base with the root branch instead.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `filePath` | string | no | One file's diff, relative to the Workspace's root; not with `stat`. |
| `stat` | boolean | no | Only the files and their counts; read this first. |
| `workspaceId` | string | no | Another Workspace; your own when left out. |
| `worktreeId` | string | no | A Child worktree of the Workspace, diffed against its merge base with the root branch (ADR 0206); the root worktree when left out. |

### `ensemblr_get_diff_comments`

Op `getDiffComments`. Gate: read. Withheld from nobody.

Lists the review comments on your Workspace's diff, or on one `filePath`: `{comments}`, each `{commentId, filePath, lineNumber, body, origin, resolved}`. Only Ensemblr's own comments; a pull request's threads on GitHub aren't here. Add one with `ensemblr_add_diff_comments`; close what you fixed with `ensemblr_resolve_diff_comments`.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `filePath` | string | no | One file's comments, relative to the Workspace's root. |
| `workspaceId` | string | no | Another Workspace; your own when left out. |

### `ensemblr_add_diff_comments`

Op `addDiffComments`. Gate: write. Withheld from nobody.

Leaves review comments on lines of your Workspace's diff: `comments`, one to 50, each `{filePath, lineNumber?, body}` (a `body` of at most 4000 characters, `lineNumber` null for the whole file). They show as yours in the Changes panel and the Checks list. Answers `{added, commentIds, message}`. `ensemblr_get_diff_comments` lists what is there.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `comments` | object[] | yes | One to 50 comments. |
| `workspaceId` | string | no | Another Workspace; your own when left out. |

### `ensemblr_resolve_diff_comments`

Op `resolveDiffComments`. Gate: write. Withheld from nobody.

Marks review comments of your Workspace resolved by `commentIds`, one to 50. Resolve only what you fixed, in the turn you fixed it, and say what you left open. Answers `{resolved, resolvedIds, alreadyResolved, notFound, message}`; an id of another Workspace, or unknown, lands in `notFound`. `ensemblr_get_diff_comments` shows the ids. Refused while planning.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `commentIds` | string[] | yes | One to 50 comment ids. |
| `workspaceId` | string | no | Another Workspace; your own when left out. |

### `ensemblr_start_review`

Op `startReview`. Gate: write, spawn. Withheld from sub-agents; roots that delegate through their Harness.

Opens your Workspace's review Session over your change, as the Review button does, on the model and instructions the user set for reviews, with `title` if you pass one. Only when the user asked for a review. Answers `{chatTabId, agentSessionId, reused, message}`; a second call hands back the same review (`reused: true`). The review is a root of its own: `ensemblr_wait_for_agents` waits on it only when you name it in `targets`. It shares your checkout, so don't write while it works; you stay the one who commits, and `ensemblr_send_follow_up` sends its findings back to it to fix. A review can't open a review. Counts as a spawn; refused while planning. The Concierge names the Workspace with `workspaceId`.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `title` | string | no | The review tab's title. |
| `workspaceId` | string | no | The Workspace to act in. The Concierge and an automation run, which have none of their own, name one; every other caller acts in its own and leaves it out. |

### `ensemblr_linear_list_issues`

Op `linearListIssues`. Gate: read. Withheld from nobody.

Searches Linear's issues across every connected account, or `accountId`'s, by `query` and `teamId`: `{status, message, issues, omittedIssues}`, without descriptions. Check `status` first: `not-connected` means the user hasn't linked Linear, which is not an empty list. `refresh: true` reads past the cache. `ensemblr_linear_get_issue` reads one issue whole; `ensemblr_linear_get_metadata` has the ids of teams, states, users, projects and labels.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `accountId` | string | no | The Linear account, when more than one is connected. |
| `query` | string | no | Words to search for. |
| `refresh` | boolean | no | Read Linear again rather than the cache. |
| `teamId` | string | no | One team's issues. |

### `ensemblr_linear_get_issue`

Op `linearGetIssue`. Gate: read. Withheld from nobody.

Reads one Linear issue by `issueId` (a uuid, or a key such as `ENG-123`), with its comments: `{status, message, issue, omittedComments}`. `issue.parent` is `{id, identifier}`, or null without one. `issue.project` is `{id, name}`, or null without one; its `id` is the `projectId` a new issue takes. Check `status` first: `not-connected` isn't an empty answer.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `accountId` | string | no | The Linear account, when more than one is connected. |
| `issueId` | string | yes | The issue: its id or its key, `ENG-123`. |
| `refresh` | boolean | no | Read Linear again rather than the cache. |

### `ensemblr_linear_get_metadata`

Op `linearGetMetadata`. Gate: read. Withheld from nobody.

Reads the ids a Linear update takes: `{status, message, states, teams, users, projects, labels, viewer}`, where each team carries its `key` (what `[linear] teams` names) and `viewer` is the user the account is connected as. Check `status` first: `not-connected` isn't an empty answer.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `accountId` | string | no | The Linear account, when more than one is connected. |
| `refresh` | boolean | no | Read Linear again rather than the cache. |

### `ensemblr_linear_create_comment`

Op `linearCreateComment`. Gate: write. Withheld from sub-agents.

Comments on a Linear issue (`issueId`) with `commentBody`, at most 8000 characters. Answers `{status, message, commentId?}`. Comment for the whole of the work, not for each part of it.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `accountId` | string | no | The Linear account, when more than one is connected. |
| `commentBody` | string | yes | The comment, at most 8000 characters. |
| `issueId` | string | yes | The issue: its id or its key, `ENG-123`. |

### `ensemblr_linear_create_issue`

Op `linearCreateIssue`. Gate: write. Withheld from sub-agents.

Files a Linear issue in `teamId` with a `title` (at most 255 characters) and optionally a `description` (at most 32000), `assigneeId`, `labelIds` (up to 10), `priority` (0 to 4), `projectId` and `stateId`. Search with `ensemblr_linear_list_issues` first: Ensemblr refuses the issue (`status: "refused"`, nothing filed) unless you have listed issues, the team is known, the account matches, and the state is a backlog, triage or unstarted one. `ensemblr_linear_get_metadata` has the ids. Answers `{status, message, issue?}`. Refused while planning.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `accountId` | string | no | The Linear account, when more than one is connected. |
| `assigneeId` | string | no | Who it goes to. |
| `description` | string | no | The issue's text, at most 32000 characters. |
| `labelIds` | string[] | no | At most 10 labels. |
| `priority` | number | no | 0 (none) to 4 (low). |
| `projectId` | string | no | The Linear project. |
| `stateId` | string | no | A backlog, triage or unstarted state. |
| `teamId` | string | yes | The team, from `linear_get_metadata`. |
| `title` | string | yes | The title, at most 255 characters. |

### `ensemblr_linear_update_issue`

Op `linearUpdateIssue`. Gate: write. Withheld from sub-agents.

Changes a Linear issue (`issueId`): its `stateId`, `assigneeId`, `priority` (0 to 4), `title` (at most 255 characters), `description` (at most 32000) or `parentId`, at least one of them. A completed state is refused, and so is a state Ensemblr can't classify. A canceled or duplicate state is refused too, except in a `/factory:maintain explore` run while nobody has started the issue. `duplicateOf` (an issue's id or key) links the original and goes only with such a state; a duplicate state needs it. A refusal applies nothing in the call. Take finished work to In Review. `ensemblr_linear_get_metadata` has the ids. `parentId` (an issue's id or key) makes this issue its sub-issue: naming the parent it has writes nothing, another parent than that or the issue itself is refused, and `""` detaches it. The parent is written after the other fields; if that step fails, the answer says they were applied. Answers `{status, message, issue?}`. Refused while planning.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `accountId` | string | no | The Linear account, when more than one is connected. |
| `assigneeId` | string | no | Who it goes to. |
| `description` | string | no | The issue's text, at most 32000 characters. |
| `duplicateOf` | string | no | The original issue id or key, only with a canceled or duplicate state. |
| `issueId` | string | yes | The issue: its id or its key, `ENG-123`. |
| `parentId` | string | no | The parent issue's id or key; empty detaches the issue from its parent. |
| `priority` | number | no | 0 (none) to 4 (low). |
| `stateId` | string | no | An open state, or canceled/duplicate in a factory explore run. |
| `title` | string | no | The title, at most 255 characters. |

### `ensemblr_kaneo_list_issues`

Op `kaneoListIssues`. Gate: read. Withheld from nobody.

Requires the owning `organization`. Searches that organization's issues by `query` and `teamId` (the numbering project id), using `accountId` when several accounts match: `{status, message, issues, omittedIssues}`, without descriptions. Check `status` first: `not-connected` means the user hasn't linked Kaneo, which is not an empty list. `refresh: true` reads past the cache. `ensemblr_kaneo_get_issue` reads one issue whole; `ensemblr_kaneo_get_metadata` has the ids of teams, states, users, projects and labels.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `accountId` | string | no | The Kaneo account, when more than one is connected. |
| `organization` | string | yes | Organization owning the ticket ids, by its id or by the slug its issues' URLs carry; required for issue operations. |
| `query` | string | no | Words to search for. |
| `refresh` | boolean | no | Read Kaneo again rather than the cache. |
| `teamId` | string | no | One numbering project's issues. |

### `ensemblr_kaneo_get_issue`

Op `kaneoGetIssue`. Gate: read. Withheld from nobody.

Requires the owning `organization`. Reads one Kaneo issue by `issueId` (a ticket id within `organization`), with its comments: `{status, message, issue, omittedComments}`. `issue.parent` is `{id, identifier}`, or null without one. The answer has no `parent` on an instance without task relations. Check `status` first: `not-connected` isn't an empty answer.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `accountId` | string | no | The Kaneo account, when more than one is connected. |
| `issueId` | string | yes | The issue: its id or its key, `ENG-123`. |
| `organization` | string | yes | Organization owning the ticket ids, by its id or by the slug its issues' URLs carry; required for issue operations. |
| `refresh` | boolean | no | Read Kaneo again rather than the cache. |

### `ensemblr_kaneo_get_metadata`

Op `kaneoGetMetadata`. Gate: read. Withheld from nobody.

Requires the owning `organization`. Reads the ids a Kaneo update takes: `{status, message, states, teams, users, projects, labels, viewer}`, where `teams` are numbering projects and `viewer` is the user the account is connected as. Check `status` first: `not-connected` isn't an empty answer.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `accountId` | string | no | The Kaneo account, when more than one is connected. |
| `organization` | string | yes | Organization owning the ticket ids, by its id or by the slug its issues' URLs carry; required for issue operations. |
| `refresh` | boolean | no | Read Kaneo again rather than the cache. |

### `ensemblr_kaneo_create_comment`

Op `kaneoCreateComment`. Gate: write. Withheld from nobody.

Requires the owning `organization`. Comments on a Kaneo issue (`issueId`) with `commentBody`, at most 8000 characters. Answers `{status, message, commentId?}`. Comment for the whole of the work, not for each part of it.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `accountId` | string | no | The Kaneo account, when more than one is connected. |
| `commentBody` | string | yes | The comment, at most 8000 characters. |
| `issueId` | string | yes | The issue: its id or its key, `ENG-123`. |
| `organization` | string | yes | Organization owning the ticket ids, by its id or by the slug its issues' URLs carry; required for issue operations. |

### `ensemblr_kaneo_create_issue`

Op `kaneoCreateIssue`. Gate: write. Withheld from sub-agents.

Requires the owning `organization`. Files a Kaneo issue in numbering project `teamId` with a `title` (at most 255 characters) and optionally a `description` (at most 32000), `assigneeId`, `labelIds` (up to 10), `priority` (0 to 4) and `stateId`. Search with `ensemblr_kaneo_list_issues` first: Ensemblr refuses the issue (`status: "refused"`, nothing filed) unless you have listed issues, the team is known, the account matches, and the state is a backlog, triage or unstarted one. `ensemblr_kaneo_get_metadata` has the ids. Answers `{status, message, issue?}`. Refused while planning.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `accountId` | string | no | The Kaneo account, when more than one is connected. |
| `assigneeId` | string | no | Who it goes to. |
| `description` | string | no | The issue's text, at most 32000 characters. |
| `labelIds` | string[] | no | At most 10 labels. |
| `organization` | string | yes | Organization owning the ticket ids, by its id or by the slug its issues' URLs carry; required for issue operations. |
| `priority` | number | no | 0 (none) to 4 (low). |
| `stateId` | string | no | A backlog, triage or unstarted state. |
| `teamId` | string | yes | The numbering project, from `kaneo_get_metadata`. |
| `title` | string | yes | The title, at most 255 characters. |

### `ensemblr_kaneo_update_issue`

Op `kaneoUpdateIssue`. Gate: write. Withheld from sub-agents.

Requires the owning `organization`. Changes a Kaneo issue (`issueId`): its `stateId`, `assigneeId`, `priority` (0 to 4), `title` (at most 255 characters), `description` (at most 32000) or `parentId`, at least one of them. A completed state is refused, and so is a state Ensemblr can't classify. A canceled or duplicate state is refused too, except in a `/factory:maintain explore` run while nobody has started the issue. `duplicateOf` (an issue's id or key) links the original and goes only with such a state; a duplicate state needs it. A refusal applies nothing in the call. Take finished work to In Review. `ensemblr_kaneo_get_metadata` has the ids. `parentId` (an issue's id or key) makes this issue its sub-issue: naming the parent it has writes nothing, another parent than that or the issue itself is refused, and `""` detaches it. The parent is written after the other fields; if that step fails, the answer says they were applied. On an instance without task relations, a call naming `parentId` fails and writes nothing. Answers `{status, message, issue?}`. Refused while planning.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `accountId` | string | no | The Kaneo account, when more than one is connected. |
| `assigneeId` | string | no | Who it goes to. |
| `description` | string | no | The issue's text, at most 32000 characters. |
| `duplicateOf` | string | no | The original issue id or key, only with a canceled or duplicate state. |
| `issueId` | string | yes | The issue: its id or its key, `ENG-123`. |
| `organization` | string | yes | Organization owning the ticket ids, by its id or by the slug its issues' URLs carry; required for issue operations. |
| `parentId` | string | no | The parent issue's id or key; empty detaches the issue from its parent. |
| `priority` | number | no | 0 (none) to 4 (low). |
| `stateId` | string | no | An open state, or canceled/duplicate in a factory explore run. |
| `title` | string | no | The title, at most 255 characters. |

### `ensemblr_save_memory`

Op `saveMemory`. Gate: memory write. Withheld from callers without the shared memory; reviews and automation runs.

Saves a note to the memory every agent reads, on every Harness and Machine: a `name` (`a-z`, `0-9`, `-` and `_`, at most 64), its `type` (`user`, `feedback`, `project` or `reference`), a one-line `description` (at most 200 characters), its `text` (at most 8 KB) and its `place`: `repository` for everything said about one codebase, `all` for what is true of the user or in every repository. Only a conversation the user opened saves for `all`. A name in use answers `saved: false` with the stored memories: read them, then save again with `replaces` naming the ids your text covers. Never a secret. Refused while planning.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `description` | string | yes | One line, at most 200 characters. |
| `name` | string | yes | `a-z`, `0-9`, `-` and `_`, at most 64. |
| `place` | 'repository' \| 'all' | yes | `all` is for what is true of the user or in every repository; everything said about one codebase is `repository`. |
| `replaces` | string[] | no | The ids this text covers, from `recall_memory` or a refused save. |
| `text` | string | yes | The memory itself, at most 8 KB. |
| `type` | 'user' \| 'feedback' \| 'project' \| 'reference' | yes | What it is about. |

### `ensemblr_recall_memory`

Op `recallMemory`. Gate: read. Withheld from callers without the shared memory.

Reads remembered notes of this repository and of all repositories: those named in `names` (at most 10) or those holding every word of `query`, at most `limit` (1 to 20, 10 when left out), each with its text. A search by `names` or `query` also reads the memories not yet sorted to a repository (`place` is `unsorted`, with their old `folder`): judge whether one fits. With neither, the current index, which leaves them out: at most 200 entries without texts. Answers `{memories, more, note}`.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `limit` | number | no | How many memories: 1 to 20, 10 when left out. |
| `names` | string[] | no | The names to read, at most 10. |
| `query` | string | no | Words every match has, in its name, description or text. |

### `ensemblr_delete_memory`

Op `deleteMemory`. Gate: memory write. Withheld from callers without the shared memory; reviews and automation runs.

Deletes a memory that turned out wrong, by its `id` from `ensemblr_recall_memory` and its `place` (`repository` or `all`, the one it lives in). Refused while planning.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `id` | string | yes | The memory's id, from `recall_memory`. |
| `place` | 'repository' \| 'all' | yes | Where it lives: `all` is for what is true of the user or in every repository; everything said about one codebase is `repository`. |

### `ensemblr_get_app_settings`

Op `getAppSettings`. Gate: read. Withheld from every Workspace agent.

Reads the editable sections of the app's settings: general, models, providers, git, appearance and experimental. Change them with `ensemblr_update_app_settings`.

No arguments.

### `ensemblr_update_app_settings`

Op `updateAppSettings`. Gate: settings change. Withheld from every Workspace agent.

Changes the app's settings with a patch of the sections `ensemblr_get_app_settings` reads: only the keys you pass change. Every change asks the user first. The compute queue's settings, the control layer's limits and the read-only tool lists can't be changed here, and the `concierge` section is refused: Ensemblr has no built-in Concierge any more. Answers the saved sections.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `appearance` | object | no | `app.appearance`. |
| `concierge` | object | no | `app.concierge`: refused, since Ensemblr has no built-in Concierge any more; kept so a patch that names it is told so. |
| `experimental` | object | no | `app.experimental`. |
| `general` | object | no | `app.general`. |
| `git` | object | no | `app.git`. |
| `models` | object | no | `app.models`. |
| `providers` | object | no | `app.providers`. |

### `ensemblr_ask_user_question`

Op `askUserQuestion`. Gate: read. Withheld from sub-agents; callers without a chat tab. Blocks.

Puts one to four questions to the user in your chat tab, in place of the composer, and blocks until they answer, with no time limit. Each question has two to six options with distinct labels (at most 80 characters; `other`, `next` and `type something` are reserved), an optional `header` (cut at 64 characters) and `multiSelect`; the user may also type an answer of their own. Answers `{answers, cancelled, summary}`, each answer `{question, picked, other}`. One questionnaire at a time: a second call while one is open comes back unanswered, and a turn that ends withdraws it; in both cases `summary` says it wasn't a decline, so you may ask again. Refused under AFK: decide, and record the assumption.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `questions` | object[] | yes | One to four questions. |

### `ensemblr_exit_plan_mode`

Op `exitPlanMode`. Gate: plan submission. Withheld from sub-agents; callers without a chat tab; the Concierge.

Submits your plan for the user's review while Plan Mode is on: a `title` (at most 80 characters) and the whole `plan` as Markdown (at most 60000). Ensemblr saves it under `.context/plans/`, answers `{planPath, summary}` and ends your turn; the user's decision arrives as your next message. Submit the whole plan each time, never a summary or the changes since the last one. Refused when you aren't planning.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `plan` | string | yes | The whole plan, as Markdown, at most 60000 characters. |
| `title` | string | yes | The plan's title, at most 80 characters. |

### `ensemblr_get_linked_issue`

Op `getLinkedIssue`. Gate: read. Withheld from the Concierge.

The issue this Workspace was created from, on Linear, Kaneo, GitHub or GitLab: `{issue}`, holding its `tracker` (`linear`, `kaneo`, `github` or `gitlab`), `identifier`, `url`, `title`, and the `accountId` and `organization` to pass to that tracker's tools, null where there is none. A Linear issue also carries its `description`, cut at 8000 characters; when Linear can't be read, its `description` is null and the other fields are what the Workspace recorded. `issue` is null when the Workspace came from no issue.

No arguments.

## Served only over `/invoke`

### `getSessionBrief`

`/invoke` only. The blocks Ensemblr puts at the start of the Session's next turn: `{rolePlaybook, upkeep, planRefinement, afkDirective, issueDirective, language}`, each null when it has nothing to say.

No arguments.

### `checkPlanModeTool`

`/invoke` only. Whether a tool call (`tool`, and `command` for a shell call) would pass Ensemblr's gate now: `{allowed, reason?}`, the verdict its permission request gets. It doesn't see a user's Stop: while one holds, the gate refuses the Session's calls though this answers that they pass.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `command` | string | no | A shell tool's command line. |
| `tool` | string | yes | The tool, as the Harness names it. |

### `reportToolInventory`

`/invoke` only. The names of every tool the Session holds (`tools`), so Ensemblr shows them and spells its control tools as the Session does. Answers `{}`.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `tools` | string[] | yes | Every tool the Session holds, by name. |

### `redactText`

`/invoke` only. `text` (at most 500000 characters) with every live control token and every secret value of the Workspace replaced by `[redacted:NAME]`: `{text, redacted}`.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `text` | string | yes | The text, at most 500000 characters. |

### `mintConciergeToken`

`/invoke` only, for the Ensemblr Bridge's token. A 120-second Concierge Task token for one Harness process of the Concierge Task `task` (1 to 64 letters, digits or hyphens), whose `title` is one trimmed line of at most 120 characters, scoped to the Ensemblr Projects the Task links (`projects`, 1 to 64 ids): `{token, projects}`, `projects` being those Ensemblr has, each `{projectId, name}`. It stands for the Concierge, reaches only those Projects, and replaces the Task's earlier one. When Ensemblr has none of them it is refused with `not-found` and nothing is minted. Renew it with `renewConciergeToken` while the process lives. Refused with `denied-quota` while 64 are live.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `projects` | string[] | yes | The ids of the Ensemblr Projects the Task links, 1 to 64: the token reaches only them. Ids Ensemblr doesn't know are dropped. |
| `task` | string | yes | The Concierge Task's id, as text: 1 to 64 letters, digits or hyphens. Opaque to Ensemblr. |
| `title` | string | yes | The Task's title as `fit_title` leaves it: one line, trimmed, at most 120 characters. What Ensemblr shows of who asked. |

### `releaseConciergeToken`

`/invoke` only, for the Ensemblr Bridge's token. The Concierge Task token `token` goes, as its process stops: `{released}`, false when it had gone already.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `token` | string | yes | A Concierge Task token `mintConciergeToken` gave. |

### `takeConciergeMessages`

`/invoke` only, for the Ensemblr Bridge's token. The long poll for agents' `message_concierge` messages: it acknowledges the last answer's messages (`acks`, at most 32, each `{id, delivered, reason?}`), redelivers any unacknowledged messages, then waits up to `waitMs` (1000 to 60000, 25000 by default) for a new batch and answers `{messages}`, at most 8, oldest first. A newer poll makes an open one answer no messages at once.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `acks` | object[] | no | What became of the messages the last answer handed over, at most 32. |
| `waitMs` | number | no | How long to wait when no message is pending, in milliseconds: 1000 to 60000, 25000 when left out. |

### `approveConciergeSettings`

`/invoke` only, for the Ensemblr Bridge's token. Grants the live Concierge Task `token` one 120-second permit for the exact strictly parsed `updateAppSettings` `input`: `{approved: true}`. The matching settings call consumes it once; another input, a replay, an expired permit or a replaced token is refused with `denied-permission`.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `input` | JSON | yes | The exact `updateAppSettings` arguments the user approved. Ensemblr parses them through that operation's normal strict parser. |
| `token` | string | yes | The live Concierge Task token whose next matching settings call is approved once. |

### `renewConciergeToken`

`/invoke` only, for the Ensemblr Bridge's token. Starts the live Concierge Task `token`'s 120-second lease again: `{renewed: true}`. An expired, released or replaced token is refused with `denied-permission` and must be minted again.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `token` | string | yes | The live Concierge Task token whose lease starts again. |

### `exchangeUpdates`

`/invoke` only, for the Ensemblr Bridge token. Request and reply carry optional `available` and `restarting` version hints. Each daemon checks and installs updates independently.

| Argument | Type | Required | What it is |
| --- | --- | --- | --- |
| `available` | string | no | A version this app has seen in its own feed. |
| `restarting` | string | no | A version this app's user chose to install. |

### `listConciergeProjects`

`/invoke` only, for the Ensemblr Bridge's token. Every Project Ensemblr has, for Concierge's picker of the Projects a Task links: `{projects}`, each `{projectId, name}`, by name.

No arguments.

### `listSharedMemories`

`/invoke` only, for the Ensemblr Bridge's token. The Shared memory's all-repositories memories, newest first, for a starting Concierge Task's prompt: `{memories}`, each `{name, kind, description, text}`, at most 200, `text` null past 64 KB. Empty while Shared memory is off.

No arguments.
