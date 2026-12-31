# Tool descriptions

One section per op, under its `/invoke` name. A section is one paragraph
the model reads as the tool's description; its line breaks are joined.

## spawnChatTab
Opens an empty chat tab in your Workspace, with `title` if you pass one, and answers its `chatTabId`. The tab holds no Session until `{tool:start_conversation}` starts one in it with that `chatTabId`. Start a sub-agent with `{tool:start_conversation}` alone unless you need the tab first: it counts toward the spawns a minute like a sub-agent does.

## startConversation
Starts a Session in a new chat tab and sends it `prompt`: a sub-agent of yours, one level down, unless you pass `peer: true`. Answers `{chatTabId, agentSessionId}`; keep both, for `{tool:wait_for_agents}`, `{tool:send_follow_up}` and `{tool:close_tab}`. Give it a short `title`. Consult `{tool:list_models}` first, prefer the model tagged for the task's role, and pass `model` and a supported `thinkingLevel` explicitly. Role tags are preferences: a task-specific reason may justify another model or higher thinking. Omitting both values retains the caller's model and thinking for compatibility, not role-based selection; naming a model without `thinkingLevel` uses its default. With `wait: true` it blocks until the sub-agent's first turn ends and adds `result` (`completed`, `timeout` or `interrupted`), `report` (its last message) and `reportTruncated`, or `reportError` in their place when the report can't be read; without it, collect the report with `{tool:wait_for_agents}`. `worktree: "new"` with a `worktreeName` first cuts a Child worktree from your Workspace's HEAD and opens the Session there, and the answer adds `{worktreeId, branch, path, rootUncommitted}`; the id of a live child opens it in that child; left out, it opens in your own worktree. Only an Orchestrator may pass `worktree`. `peer: true` opens a second Orchestrator in your Workspace: it needs a `title`, refuses `wait`, and always asks the user first. A model of the frontier tier asks the user first too. Every start counts toward your tree's spawns a minute, and `denied-rate` means wait a minute; `denied-quota` means you are at the deepest level, or past a lifetime cap the user set.

## sendFollowUp
Sends `prompt` to a Session you started (`agentSessionId`). It skips that Session's queue: a running turn takes it at once, as a steer, and an idle Session starts a turn with it. Answers `{agentSessionId, delivered}`, where `delivered` is `steered`, `started`, or `queued` when the Harness can't take a steer now and the message waits for the turn to end; with `wait: true` it blocks until the turn that took it ends and adds `result` (`completed`, `timeout` or `interrupted`), `report` and `reportTruncated`, or `reportError` in their place when the report can't be read. If your queued message is removed before it is sent, the call answers `delivered: "queued"`, `result: "interrupted"`, and a note saying it was removed, without a report. A stopped sub-agent of yours resumes with its history, and if its chat tab was closed, the tab opens again first and the answer adds `reopened: true`. Another Orchestrator's sub-agent, or a stopped root (a Concierge Task may resume the stopped root of any tree it reaches, and reopen its closed tab), is refused with `denied-scope`; a closed chat tab that isn't your own sub-agent's answers `not-found`.

## waitForAgents
Blocks until Sessions you started settle, without polling. `targets` defaults to your own sub-agents that are still open; a peer or a review has to be named. A target has settled when no turn runs in it. `mode: "first"` (the default) returns when one target settles, `mode: "all"` when every one has; in either mode a target that signals `need_decision` or `blocked` ends the wait at once. Answers `{completed, pending, timedOut, interrupted?, note?}`; each entry is `{agentSessionId, chatTabId, title, status, lastMessage, reportTruncated?, signal?, contextUsage}`, with `status` one of `starting`, `running`, `awaiting-approval`, `awaiting-answer`, `awaiting-plan-review`, `idle`, `failed` or `closed`. A settled entry whose report can't be read carries `reportError` in place of `lastMessage`. `reports: "brief"` cuts each `lastMessage` to its opening; read the whole of one with `{tool:get_last_message}`. The wait lasts at most 300000 ms, and `timeoutMs` can only shorten it: `timedOut: true` is a lap, not a failure, so wait again on what is `pending`. `interrupted: "user-message"` means the user wrote to you: answer them first, then wait again. Waiting on a Session above you, or on another branch of your tree, would deadlock and is refused with `denied-scope`. Steer a target with `{tool:send_follow_up}`.

## notifyOrchestrator
Tells the Session that started you something, with `reason` and `message`. `need_decision` and `blocked` end its wait at once, so use them only when you can't produce your deliverable until someone answers; `progress` and `done` only inform. The signal is kept until its next wait reports it, and the answer is `{notified: true}`. Decisions you could take yourself belong in the `Open questions` of your final message instead. A Session nobody started gets `not-found`.

## messageConcierge
Writes to the user's Concierge, with `reason` and `message` (at most 4000 characters); the sender is you, from your token. It answers `{status: "delivered", delivered: "concierge" | "notification"}`: `concierge` means Concierge took it; `notification` means it didn't, and the user sees it in Ensemblr, so put it in your final message too. A conversation may send 10 and 3 a minute; a Concierge follow-up to this Session starts the 10 over. When a Concierge Task started your tree or last steered its root, your message reaches that Task, and sub-agents started after it may send too.

## listModels
Lists the models you may start a Session on: `{allowedRuntimes, callerRuntime, crossRuntimeDelegationEnabled, defaultModelId, models}`, each model `{id, runtime, vendor, displayName, roles, tier, thinkingLevels, thinkingAxis}`. `runtime` is the Harness (`claude`, `codex`, `pi` or `muse`), not the company behind the model (`vendor`). The list holds only your Harness's models unless the user allowed delegating across Harnesses. `roles` are the advisory roles the user tagged the model for, `thinkingLevels` its ladder for `thinkingLevel`, and a `frontier` `tier` asks the user before a Session starts on it. Consult this catalogue before delegating: prefer the role-tagged models, justify departures, and choose thinking for the task instead of inheriting the highest level. Native delegation can use only the models and thinking controls its Harness supports.

## closeTab
Closes a chat tab of your Workspace by its `chatTabId`: the tab goes now, and a Session still running its turn finishes it and then stops. Its record and last message stay readable. Its own sub-agents' open tabs close with it, and the answer lists them in `alsoClosed`. Answers `{closed}`; a tab that is closed already, or the Workspace's last open chat tab, is left as it is. Close a sub-agent's tab as soon as you hold its report.

## startTerminal
Starts a terminal of your Workspace: its setup script (`kind: "setup"`), a run script (`kind: "run"`, with `scriptName` from `{tool:list_run_scripts}`; without one, the repository's default), or a shell (`kind: "spawn"`). A run script is where a dev server or a watcher runs: the user sees it in the Dock, and every agent of the Workspace shares it. The Workspace runs one setup script and one run script at a time, so read `{tool:list_terminals}` first: use the one you need if it runs already, and when another holds the slot, use a shell rather than stop it. `restart: true` replaces a setup or run script already running; without it that is `conflict`, naming the terminal that holds the slot. A heavy script waits in the compute queue and answers `{queued, note}`; otherwise `{terminalId}`. Read it with `{tool:read_terminal_output}` and stop it with `{tool:stop_terminal}`. At most 8 terminals open per tree and 10 starts a minute; a refused start costs nothing. Refused while planning. The Concierge names the Workspace with `workspaceId` and starts only its setup or run scripts.

## listRunScripts
Lists the run scripts `.ensemblr/settings.toml` declares: `{scripts}`, each `{name, command, default, icon?}`. Pass a `name` as `{tool:start_terminal}`'s `scriptName` with `kind: "run"`. The Concierge names the Workspace with `workspaceId`.

## stopTerminal
Stops a terminal of your Workspace, named by `terminalId` or by `kind` (`setup` or `run`), exactly one of them. `close: true` also closes its dock tab, which frees its place in your tree's open-terminal count. Answers `{terminalId, stopped, closed}`. `{tool:list_terminals}` shows the ids. The Concierge names a script by `kind` with `workspaceId`.

## writeTerminal
Types `input` into a terminal of your Workspace; end it with a newline to submit a line. Answers `{terminalId, written}`. A heavy command typed at a shell is refused with `denied-scope`: run it with `{tool:run_queued}`. Read what it printed with `{tool:read_terminal_output}`. Refused while planning.

## readTerminalOutput
Reads what a terminal printed, named by `terminalId` or by `kind` (`setup` or `run`), exactly one of them: `{terminalId, output, truncated, command?}`. `command` names the program in a shell's foreground as last seen, twice a second; a shell builtin, or a line the shell hasn't started yet, shows none. The output is made readable (escape codes dropped, carriage returns and backspaces applied) unless you pass `ansi: true`. `{tool:list_terminals}` shows the ids.

## runQueued
Runs a heavy `command` (a test suite, a build, a type check, an install, a Nix build) through Ensemblr's compute queue, which every agent of the app shares, in your Workspace with its full environment; `cwd` is a directory relative to the Workspace's root. Ensemblr refuses those commands in a shell. By default it blocks until the job ends and answers `{jobs, timedOut?, interrupted?, note}`, each job `{jobId, label, state, position, exitCode, signal, waitedMs, ranMs, tail, omittedChars, logPath}`: the end of the output in `tail`, the whole of it at `logPath`. The wait lasts at most 300000 ms: `timedOut: true` is a lap, not a failure, and the job keeps its place, so collect it with `{tool:wait_for_job}`. `wait: false` queues it and answers at once. `interrupted: "user-message"` means the user wrote to you: answer them first. Queue a command once: a duplicate takes a second slot. A tree may hold 6 unfinished jobs, and queue 20 a minute.

## waitForJob
Blocks until compute-queue jobs end: `jobIds`, or every unfinished job your Session queued. Answers like `{tool:run_queued}`, with the same lap: `timedOut: true` means wait again on the same ids, not queue them again; `interrupted: "user-message"` means answer the user first. A job of another Workspace is `not-found`.

## cancelJob
Cancels a compute-queue job of your Workspace, waiting or running, by `jobId`, and answers `{job}` with its last state.

## openTab
Opens a view in the user's window: a file (`variant: "file"` with `filePath`), a file's diff (`"diff"` with `filePath`), or a comment (`"comment"` with `commentBody`). `filePath` is relative to the Workspace's root and stays inside it. Answers `{chatTabId}` for the view, and succeeds with a note when no window is open. Counts as a spawn.

## focusTab
Brings a chat tab of your Workspace to the front of the user's window, by `chatTabId`, and answers `{focused}`. A closed tab of a sub-agent in your own tree (your sub-agent, or one below it) opens again first, and the answer adds `reopened: true`; any other closed tab stays closed and answers `focused: false`. `{tool:list_tabs}` shows the ids.

## focusDockTab
Brings a dock terminal to the front, named by `terminalId` or by `kind` (`setup` or `run`), exactly one of them, and answers `{focused}`. `{tool:list_terminals}` shows the ids.

## focusPanel
Brings a panel of the Workspace to the front: `agents`, `files`, `changes` or `checks`. Answers `{focused}`. After review comments or a push, end with `checks`.

## focusWorkspace
Brings a Workspace to the front of the user's window, by `workspaceId`, and answers `{focused}`. `{tool:list_workspaces}` shows the ids.

## createWorkspace
Creates a Workspace in a Project (`projectId`) and brings it to the front. Give it a `name` in plain words, such as `Fix login redirect`. Ensemblr derives the new branch from that name and cuts it from `baseBranch` or the Project's default. Answers `{workspaceId, name, branch}`. A placeholder name such as `workspace`, `task`, `temp` or `test` is refused. `{tool:list_projects}` shows the Projects.

## setWorkspaceStatus
Moves your Workspace on the Board: `backlog`, `in-progress`, `in-review`, `done` or `canceled`. Answers `{workspaceId, status}`; `{tool:get_workspace_status}` reads it.

## mergePullRequest
Merges your Workspace's pull request (its merge request on GitLab) with `method` `squash`, `merge` or `rebase`. Ordinary requests default to squash. Commits carried from another repository must keep their IDs: they default to merge and refuse squash or rebase. If the repository forbids merge, leave the decision to the user in the app. Answers `merged` (with the request's number, requested method, close-out and base branch), `queued` (with the requested method), or `failed` with the reason; a failed merge is an answer, not an error. The merge also completes the Linear and Kaneo issues that closing lines in the request's description name (`Closes ENG-2`, on a line of its own), when the repository's Issue links name them or they are sub-issues of your linked issue, and `furtherIssues` says what became of each, with a `reason` for a failed one. It never archives the Workspace. Refused while planning and under AFK. Merge only when the user asked you to. The Concierge names the Workspace with `workspaceId`.

## getWorkspaceStatus
Reads a Workspace's place on the Board: `{workspaceId, status}`. Yours unless you pass `workspaceId`.

## listProjects
Lists the Projects: `{projects}`, each `{projectId, name, workspaceCount}`. Pass a `projectId` to `{tool:create_workspace}`. The Concierge sees only the Projects its Concierge Task links.

## listWorkspaces
Lists the open Workspaces: `{workspaces}`, each `{workspaceId, projectId, name, branch, status}`. The Concierge sees only those of the Projects its Concierge Task links.

## listWorktrees
Lists your Workspace's Child worktrees, in every state: `{worktrees}`, each `{worktreeId, name, branch, path, ahead, behind, dirty, sessions, state}`. `ahead` and `behind` count commits against the root worktree's branch, `dirty` its uncommitted files, and `state` is `live`, `merged` or `discarded`. A root Session cuts one by starting a conversation with `worktree: "new"`.

## mergeWorktree
Merges the Child worktree `worktreeId` back into your Workspace's root worktree, then closes its Sessions, stops its terminals and removes its folder and branch. Removing the Child worktree deletes any files git ignores there, except the shared .context. Copy anything you need first. Answers `{commit, filesChanged}`. It changes nothing and answers a refusal when the child's Sessions are still working, its folder has uncommitted changes, it holds nothing the root lacks, the merge conflicts, or the root worktree has uncommitted changes the merge would touch. Only an Orchestrator may call it.

## discardWorktree
Throws the Child worktree `worktreeId` away: closes its Sessions, stops its terminals, removes its folder and branch, and keeps its work under a snapshot ref that the answer names as `{snapshotRef}`. Files git ignores are not in the snapshot and are deleted with the folder. Only an Orchestrator may call it.

## listTabs
Lists a Workspace's chat tabs, yours unless you pass `workspaceId`: `{tabs}`, each `{chatTabId, agentSessionId, title, subAgent, running, closed}`. `{tool:focus_tab}` brings one to the front.

## listTerminals
Lists a Workspace's terminals, yours unless you pass `workspaceId`: `{terminals}`, each `{terminalId, kind, scriptName?, running, exitCode?, command?}`, `command` the program a shell runs in its foreground. `{tool:read_terminal_output}` reads one.

## setName
Names your chat tab with `title`: a few words for what this Session is doing. Answers `{applied, title, message}`. A title the user chose stays, and the answer is `applied: false`; that isn't an error, so don't retry.

## setBranchName
Names your Workspace and its branch once. Pass a branch-style `name` of at most 120 characters. The Workspace's name uses the last segment written as words, such as `Fix login` for `fix-login`. Agent-proposed names keep the configured branch prefix: the daemon adds it unless already present. `userRequested: true` preserves the exact branch name the user requested. Answers `{applied, name, branchName, message}`. Once the Workspace is named it answers `applied: false`, unless you pass `userRequested: true` because the user asked for this name; a branch the Workspace adopted never moves, and the user's `git.renameWorkspaceOnBranch` setting decides over everything. `applied: false` isn't an error: don't retry, and never rename the branch with git. The Concierge names the Workspace with `workspaceId`.

## setSummary
Records what this Session has covered: a `title` (at most 80 characters) and a `summary` (at most 4000). Longer fields are cut, not refused. Ensemblr also saves it in your Workspace as `.context/summaries/<session id>.md`, one file per Session that each call replaces, so a later chat of the Workspace can attach it. Answers `{capturedAtOrdinal, path?, message, truncated?}`: `path` is that file, relative to the Workspace, and is left out when the file couldn't be saved. Keep it current as the work moves.

## getConversationStatus
Reads a Session's status: yours, unless you pass `agentSessionId`. Answers `{agentSessionId, status, hasFinalMessage, contextUsage, note?}`, with `contextUsage` `{contextWindow, tokens, percent}` or null when its Harness isn't running. At 50 % or more, `note` says what to do about a filling window. `hasFinalMessage: true` means its last report can still be read with `{tool:get_last_message}`, even when it is closed. Don't poll this to wait for a Session; read its record with `{tool:read_conversation}`.

## getLastMessage
Reads a Session's last turn whole, joined: `{agentSessionId, message, truncated}`. At most 32000 characters, cut from the oldest end, so the report that closed the turn is kept. It is there after the Session stops or its tab closes. To see what the Session ran, use `{tool:read_conversation}`.

## readConversation
Reads a Session's record, its tool calls with their arguments and results included, to check what it actually ran. Call it with `stat: true` first: `{entries, firstOrdinal, lastOrdinal}`. Then read a page from `fromOrdinal`: `{entries, nextOrdinal?, truncated}`, each entry with its `ordinal` and `kind`; a page cuts each field at 2000 characters and stops at 32000. `ordinal` reads one entry whole, up to 32000. `stat`, `ordinal` and `fromOrdinal` are alternatives, honoured in that order. `{tool:get_last_message}` reads just the last turn.

## getWorkspaceDiff
Reads your Workspace's change against its base branch: from where it left the base to the working tree, untracked files included. Call it with `stat: true` first: `{baseRef, files, summary}`, with no patch. Then read the whole diff, cut at 32000 characters on whole files with the rest named in `omittedFiles`, or one file with `filePath`, cut on its hunks. `filePath` and `stat` don't go together; `filePath` is relative to the Workspace's root. With `worktreeId` it reads that Child worktree's change against its merge base with the root branch instead.

## getDiffComments
Lists the review comments on your Workspace's diff, or on one `filePath`: `{comments}`, each `{commentId, filePath, lineNumber, body, origin, resolved}`. Only Ensemblr's own comments; a pull request's threads on GitHub aren't here. Add one with `{tool:add_diff_comments}`; close what you fixed with `{tool:resolve_diff_comments}`.

## addDiffComments
Leaves review comments on lines of your Workspace's diff: `comments`, one to 50, each `{filePath, lineNumber?, body}` (a `body` of at most 4000 characters, `lineNumber` null for the whole file). They show as yours in the Changes panel and the Checks list. Answers `{added, commentIds, message}`. `{tool:get_diff_comments}` lists what is there.

## resolveDiffComments
Marks review comments of your Workspace resolved by `commentIds`, one to 50. Resolve only what you fixed, in the turn you fixed it, and say what you left open. Answers `{resolved, resolvedIds, alreadyResolved, notFound, message}`; an id of another Workspace, or unknown, lands in `notFound`. `{tool:get_diff_comments}` shows the ids. Refused while planning.

## startReview
Opens your Workspace's review Session over your change, as the Review button does, on the model and instructions the user set for reviews, with `title` if you pass one. Only when the user asked for a review. Answers `{chatTabId, agentSessionId, reused, message}`; a second call hands back the same review (`reused: true`). The review is a root of its own: `{tool:wait_for_agents}` waits on it only when you name it in `targets`. It shares your checkout, so don't write while it works; you stay the one who commits, and `{tool:send_follow_up}` sends its findings back to it to fix. A review can't open a review. Counts as a spawn; refused while planning. The Concierge names the Workspace with `workspaceId`.

## linearListIssues
Searches Linear's issues across every connected account, or `accountId`'s, by `query` and `teamId`: `{status, message, issues, omittedIssues}`, without descriptions. Check `status` first: `not-connected` means the user hasn't linked Linear, which is not an empty list. `refresh: true` reads past the cache. `{tool:linear_get_issue}` reads one issue whole; `{tool:linear_get_metadata}` has the ids of teams, states, users, projects and labels.

## linearGetIssue
Reads one Linear issue by `issueId` (a uuid, or a key such as `ENG-123`), with its comments: `{status, message, issue, omittedComments}`. `issue.parent` is `{id, identifier}`, or null without one. `issue.project` is `{id, name}`, or null without one; its `id` is the `projectId` a new issue takes. Check `status` first: `not-connected` isn't an empty answer.

## linearGetMetadata
Reads the ids a Linear update takes: `{status, message, states, teams, users, projects, labels, viewer}`, where each team carries its `key` (what `[linear] teams` names) and `viewer` is the user the account is connected as. Check `status` first: `not-connected` isn't an empty answer.

## linearCreateComment
Comments on a Linear issue (`issueId`) with `commentBody`, at most 8000 characters. Answers `{status, message, commentId?}`. Comment for the whole of the work, not for each part of it.

## linearCreateIssue
Files a Linear issue in `teamId` with a `title` (at most 255 characters) and optionally a `description` (at most 32000), `assigneeId`, `labelIds` (up to 10), `priority` (0 to 4), `projectId` and `stateId`. Search with `{tool:linear_list_issues}` first: Ensemblr refuses the issue (`status: "refused"`, nothing filed) unless you have listed issues, the team is known, the account matches, and the state is a backlog, triage or unstarted one. `{tool:linear_get_metadata}` has the ids. Answers `{status, message, issue?}`. Refused while planning.

## linearUpdateIssue
Changes a Linear issue (`issueId`): its `stateId`, `assigneeId`, `priority` (0 to 4), `title` (at most 255 characters), `description` (at most 32000) or `parentId`, at least one of them. A completed state is refused, and so is a state Ensemblr can't classify. A canceled or duplicate state is refused too, except in a `/factory:maintain explore` run while nobody has started the issue. `duplicateOf` (an issue's id or key) links the original and goes only with such a state; a duplicate state needs it. A refusal applies nothing in the call. Take finished work to In Review. `{tool:linear_get_metadata}` has the ids. `parentId` (an issue's id or key) makes this issue its sub-issue: naming the parent it has writes nothing, another parent than that or the issue itself is refused, and `""` detaches it. The parent is written after the other fields; if that step fails, the answer says they were applied. Answers `{status, message, issue?}`. Refused while planning.

## saveMemory
Saves a note to the memory every agent reads, on every Harness and Machine: a `name` (`a-z`, `0-9`, `-` and `_`, at most 64), its `type` (`user`, `feedback`, `project` or `reference`), a one-line `description` (at most 200 characters), its `text` (at most 8 KB) and its `place`: `repository` for everything said about one codebase, `all` for what is true of the user or in every repository. Only a conversation the user opened saves for `all`. A name in use answers `saved: false` with the stored memories: read them, then save again with `replaces` naming the ids your text covers. Never a secret. Refused while planning.

## recallMemory
Reads remembered notes of this repository and of all repositories: those named in `names` (at most 10) or those holding every word of `query`, at most `limit` (1 to 20, 10 when left out), each with its text. A search by `names` or `query` also reads the memories not yet sorted to a repository (`place` is `unsorted`, with their old `folder`): judge whether one fits. With neither, the current index, which leaves them out: at most 200 entries without texts. Answers `{memories, more, note}`.

## deleteMemory
Deletes a memory that turned out wrong, by its `id` from `{tool:recall_memory}` and its `place` (`repository` or `all`, the one it lives in). Refused while planning.

## getAppSettings
Reads the editable sections of the app's settings: general, models, providers, git, appearance and experimental. Change them with `{tool:update_app_settings}`.

## updateAppSettings
Changes the app's settings with a patch of the sections `{tool:get_app_settings}` reads: only the keys you pass change. Every change asks the user first. The compute queue's settings, the control layer's limits and the read-only tool lists can't be changed here, and the `concierge` section is refused: Ensemblr has no built-in Concierge any more. Answers the saved sections.

## askUserQuestion
Puts one to four questions to the user in your chat tab, in place of the composer, and blocks until they answer, with no time limit. Each question has two to six options with distinct labels (at most 80 characters; `other`, `next` and `type something` are reserved), an optional `header` (cut at 64 characters) and `multiSelect`; the user may also type an answer of their own. Answers `{answers, cancelled, summary}`, each answer `{question, picked, other}`. One questionnaire at a time: a second call while one is open comes back unanswered, and a turn that ends withdraws it; in both cases `summary` says it wasn't a decline, so you may ask again. Refused under AFK: decide, and record the assumption.

## exitPlanMode
Submits your plan for the user's review while Plan Mode is on: a `title` (at most 80 characters) and the whole `plan` as Markdown (at most 60000). Ensemblr saves it under `.context/plans/`, answers `{planPath, summary}` and ends your turn; the user's decision arrives as your next message. Submit the whole plan each time, never a summary or the changes since the last one. Refused when you aren't planning.

## getSessionBrief
`/invoke` only. The blocks Ensemblr puts at the start of the Session's next turn: `{rolePlaybook, upkeep, planRefinement, afkDirective, issueDirective, language}`, each null when it has nothing to say.

## checkPlanModeTool
`/invoke` only. Whether a tool call (`tool`, and `command` for a shell call) would pass Ensemblr's gate now: `{allowed, reason?}`, the verdict its permission request gets. It doesn't see a user's Stop: while one holds, the gate refuses the Session's calls though this answers that they pass.

## reportToolInventory
`/invoke` only. The names of every tool the Session holds (`tools`), so Ensemblr shows them and spells its control tools as the Session does. Answers `{}`.

## redactText
`/invoke` only. `text` (at most 500000 characters) with every live control token and every secret value of the Workspace replaced by `[redacted:NAME]`: `{text, redacted}`.

## getLinkedIssue
The issue this Workspace was created from, on Linear, Kaneo, GitHub or GitLab: `{issue}`, holding its `tracker` (`linear`, `kaneo`, `github` or `gitlab`), `identifier`, `url`, `title`, and the `accountId` and `organization` to pass to that tracker's tools, null where there is none. A Linear issue also carries its `description`, cut at 8000 characters; when Linear can't be read, its `description` is null and the other fields are what the Workspace recorded. `issue` is null when the Workspace came from no issue.

## mintConciergeToken
`/invoke` only, for the Ensemblr Bridge's token. A 120-second Concierge Task token for one Harness process of the Concierge Task `task` (1 to 64 letters, digits or hyphens), whose `title` is one trimmed line of at most 120 characters, scoped to the Ensemblr Projects the Task links (`projects`, 1 to 64 ids): `{token, projects}`, `projects` being those Ensemblr has, each `{projectId, name}`. It stands for the Concierge, reaches only those Projects, and replaces the Task's earlier one. When Ensemblr has none of them it is refused with `not-found` and nothing is minted. Renew it with `renewConciergeToken` while the process lives. Refused with `denied-quota` while 64 are live.

## releaseConciergeToken
`/invoke` only, for the Ensemblr Bridge's token. The Concierge Task token `token` goes, as its process stops: `{released}`, false when it had gone already.

## takeConciergeMessages
`/invoke` only, for the Ensemblr Bridge's token. The long poll for agents' `message_concierge` messages: it acknowledges the last answer's messages (`acks`, at most 32, each `{id, delivered, reason?}`), redelivers any unacknowledged messages, then waits up to `waitMs` (1000 to 60000, 25000 by default) for a new batch and answers `{messages}`, at most 8, oldest first. A newer poll makes an open one answer no messages at once.

## approveConciergeSettings
`/invoke` only, for the Ensemblr Bridge's token. Grants the live Concierge Task `token` one 120-second permit for the exact strictly parsed `updateAppSettings` `input`: `{approved: true}`. The matching settings call consumes it once; another input, a replay, an expired permit or a replaced token is refused with `denied-permission`.

## renewConciergeToken
`/invoke` only, for the Ensemblr Bridge's token. Starts the live Concierge Task `token`'s 120-second lease again: `{renewed: true}`. An expired, released or replaced token is refused with `denied-permission` and must be minted again.

## exchangeUpdates
`/invoke` only, for the Ensemblr Bridge token. Request and reply carry optional `available` and `restarting` version hints. Each daemon checks and installs updates independently.

## listConciergeProjects
`/invoke` only, for the Ensemblr Bridge's token. Every Project Ensemblr has, for Concierge's picker of the Projects a Task links: `{projects}`, each `{projectId, name}`, by name.

## listSharedMemories
`/invoke` only, for the Ensemblr Bridge's token. The Shared memory's all-repositories memories, newest first, for a starting Concierge Task's prompt: `{memories}`, each `{name, kind, description, text}`, at most 200, `text` null past 64 KB. Empty while Shared memory is off.

## kaneoListIssues
Requires the owning `organization`. Searches that organization's issues by `query` and `teamId` (the numbering project id), using `accountId` when several accounts match: `{status, message, issues, omittedIssues}`, without descriptions. Check `status` first: `not-connected` means the user hasn't linked Kaneo, which is not an empty list. `refresh: true` reads past the cache. `{tool:kaneo_get_issue}` reads one issue whole; `{tool:kaneo_get_metadata}` has the ids of teams, states, users, projects and labels.

## kaneoGetIssue
Requires the owning `organization`. Reads one Kaneo issue by `issueId` (a ticket id within `organization`), with its comments: `{status, message, issue, omittedComments}`. `issue.parent` is `{id, identifier}`, or null without one. The answer has no `parent` on an instance without task relations. Check `status` first: `not-connected` isn't an empty answer.

## kaneoGetMetadata
Requires the owning `organization`. Reads the ids a Kaneo update takes: `{status, message, states, teams, users, projects, labels, viewer}`, where `teams` are numbering projects and `viewer` is the user the account is connected as. Check `status` first: `not-connected` isn't an empty answer.

## kaneoCreateComment
Requires the owning `organization`. Comments on a Kaneo issue (`issueId`) with `commentBody`, at most 8000 characters. Answers `{status, message, commentId?}`. Comment for the whole of the work, not for each part of it.

## kaneoCreateIssue
Requires the owning `organization`. Files a Kaneo issue in numbering project `teamId` with a `title` (at most 255 characters) and optionally a `description` (at most 32000), `assigneeId`, `labelIds` (up to 10), `priority` (0 to 4) and `stateId`. Search with `{tool:kaneo_list_issues}` first: Ensemblr refuses the issue (`status: "refused"`, nothing filed) unless you have listed issues, the team is known, the account matches, and the state is a backlog, triage or unstarted one. `{tool:kaneo_get_metadata}` has the ids. Answers `{status, message, issue?}`. Refused while planning.

## kaneoUpdateIssue
Requires the owning `organization`. Changes a Kaneo issue (`issueId`): its `stateId`, `assigneeId`, `priority` (0 to 4), `title` (at most 255 characters), `description` (at most 32000) or `parentId`, at least one of them. A completed state is refused, and so is a state Ensemblr can't classify. A canceled or duplicate state is refused too, except in a `/factory:maintain explore` run while nobody has started the issue. `duplicateOf` (an issue's id or key) links the original and goes only with such a state; a duplicate state needs it. A refusal applies nothing in the call. Take finished work to In Review. `{tool:kaneo_get_metadata}` has the ids. `parentId` (an issue's id or key) makes this issue its sub-issue: naming the parent it has writes nothing, another parent than that or the issue itself is refused, and `""` detaches it. The parent is written after the other fields; if that step fails, the answer says they were applied. On an instance without task relations, a call naming `parentId` fails and writes nothing. Answers `{status, message, issue?}`. Refused while planning.
