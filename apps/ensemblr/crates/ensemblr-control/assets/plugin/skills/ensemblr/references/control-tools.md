# Ensemblr's control tools

Tools are written bare here; Claude Code, Codex and Muse Code prefix each with `mcp__ensemblr__`. Your own tool list is the truth about which you hold.

## By what they are for

| To | Use |
| --- | --- |
| Start a sub-agent in a chat tab of its own | `ensemblr_start_conversation`, with a short `title`; keep its `agentSessionId` and `chatTabId` |
| Start one in a Child worktree of its own (an Orchestrator only) | `ensemblr_start_conversation` with `worktree: "new"` and a `worktreeName`, or a live child's `worktreeId` as `worktree`; the answer adds `worktreeId`, `name`, `branch`, `rootBranch` and `path`, and for a new child `rootUncommitted` |
| See the Child worktrees: branch, ahead and behind, uncommitted files, Sessions, state | `ensemblr_list_worktrees` |
| Merge a child back into the root, or throw it away (an Orchestrator only) | `ensemblr_merge_worktree`, `ensemblr_discard_worktree` |
| Open an empty chat tab first | `ensemblr_spawn_chat_tab`, then `ensemblr_start_conversation` with its `chatTabId` |
| Pick a model and thinking level for it | `ensemblr_list_models` |
| Wait for sub-agents to finish | `ensemblr_wait_for_agents`, never a polling loop |
| Steer one | `ensemblr_send_follow_up` |
| Read its report, or audit what it ran | `ensemblr_get_last_message`, `ensemblr_read_conversation` (`stat: true` first) |
| Learn how full a context window is | `ensemblr_get_conversation_status`, yours when you name no Session |
| Tell the Session that started you something | `ensemblr_notify_orchestrator` |
| Tell the user's Concierge something | `ensemblr_message_concierge`; `delivered: "notification"` means Concierge didn't take it and the user sees it in Ensemblr, so say it in your final message too |
| Close a tab you opened | `ensemblr_close_tab` |
| Ask the user to decide | `ensemblr_ask_user_question` |
| Submit a plan in Plan Mode | `ensemblr_exit_plan_mode` |
| Keep and read what every agent should know, while Shared memory is on | `ensemblr_save_memory`, `ensemblr_recall_memory`, `ensemblr_delete_memory`; a review and an automation run only recall |
| Name your tab, the Workspace, what you did | `ensemblr_set_name`, `ensemblr_set_branch_name`, `ensemblr_set_summary` |
| Run a heavy command | `ensemblr_run_queued`, then `ensemblr_wait_for_job`; `ensemblr_cancel_job` drops one |
| Start, type into, read and stop terminals | `ensemblr_start_terminal`, `ensemblr_write_terminal`, `ensemblr_read_terminal_output`, `ensemblr_stop_terminal` |
| Find a run script or a terminal | `ensemblr_list_run_scripts`, `ensemblr_list_terminals` |
| Read the change | `ensemblr_get_workspace_diff` (`stat: true` first, then whole or one `filePath`); `worktreeId` reads a child's change against the root's branch |
| Read, leave and resolve review comments | `ensemblr_get_diff_comments`, `ensemblr_add_diff_comments`, `ensemblr_resolve_diff_comments` |
| Have the change reviewed, when the user asks | `ensemblr_start_review` |
| Merge the pull request, when the user asks | `ensemblr_merge_pull_request` |
| Show the user something | `ensemblr_focus_tab`, `ensemblr_focus_dock_tab`, `ensemblr_focus_panel`, `ensemblr_open_tab` |
| See the Workspaces and their tabs | `ensemblr_list_workspaces`, `ensemblr_list_tabs`, `ensemblr_get_workspace_status` |
| Move the Workspace on the Board | `ensemblr_set_workspace_status` |
| Name the issue the Workspace came from | `ensemblr_get_linked_issue`: Linear, Kaneo, GitHub or GitLab, with the `accountId` and `organization` to pass on |
| Read Linear | `ensemblr_linear_list_issues`, `ensemblr_linear_get_issue`, `ensemblr_linear_get_metadata`, whose teams carry the `key` that `[linear] teams` names; `get_issue` answers the issue's `parent` and `project` |
| Write to Linear | `ensemblr_linear_create_comment`, `ensemblr_linear_update_issue` (whose `parentId` sets the parent, `""` detaches it), `ensemblr_linear_create_issue` |

The Concierge alone holds `ensemblr_list_projects`, `ensemblr_create_workspace`, `ensemblr_focus_workspace`, `ensemblr_get_app_settings` and `ensemblr_update_app_settings`.

## Answers that aren't failures

- A wait that ends with `timedOut: true` is a lap. `ensemblr_wait_for_agents`, `ensemblr_run_queued`, `ensemblr_wait_for_job`, and a spawn or follow-up with `wait: true`, wait five minutes at most; what they watched keeps running. Wait again on what is still pending.
- `interrupted: "user-message"` means the user wrote to you while you waited. Answer them first, then wait again. Nothing was stopped.
- `applied: false` from a naming tool means the name stays as it is, by design. Don't retry.
- Linear answers carry a `status`. `not-connected` means the user hasn't linked Linear, which is not an empty result; `refused` means Ensemblr's rules stopped the write and nothing changed.
- A merge that fails answers `failed` with the reason, as its result.
- `ensemblr_merge_worktree` refused with `conflict` changed nothing, on either side. Its message names the next step: usually, have the child's agent merge the root's branch into its own and resolve the files it names, then merge again.

## Failure codes

A refused or failed call answers `{ok: false, code, error}`; `error` says what to do instead. A refused merge adds `refusal`, the same reason as data for the app.

| Code | Means |
| --- | --- |
| `invalid-args` | The arguments don't fit the tool: an unknown or missing key, a wrong type, a rule between fields. The message names the keys it takes. |
| `denied-scope` | You may not use this tool, or not on that target: your role withholds it, the mode does (Plan Mode, AFK), or the target is outside what you may reach. A sub-agent that passes `worktree` gets it too. |
| `denied-permission` | The Workspace's Permission mode refused it, or the user declined. |
| `denied-quota` | A limit of your tree is reached: its depth, terminals open, jobs unfinished, or a lifetime spawn cap the user set in config.json. |
| `denied-rate` | Too many in the last minute. Wait, then try once more. |
| `not-found` | What you named doesn't exist, or isn't available in this build. |
| `conflict` | It collides with something already there, such as a run script holding its slot. |
| `timeout` | The call outlasted Ensemblr's deadline. Its effect may still land: check the state before you retry. |
| `internal` | Ensemblr failed. Say so in your report. |

## Limits

A delegation tree goes two levels below its root: an Orchestrator, its Managers, their Leaves. It may start 10 sub-agents in a minute, hold 8 terminals open and start 10 a minute, and keep 6 compute-queue jobs unfinished and queue 20 a minute. It has no limit on sub-agents over its life unless the user sets one. The user can change these in Ensemblr's settings.

## Kaneo

- `ensemblr_kaneo_list_issues`
- `ensemblr_kaneo_get_issue`
- `ensemblr_kaneo_get_metadata`
- `ensemblr_kaneo_create_comment`
- `ensemblr_kaneo_create_issue`
- `ensemblr_kaneo_update_issue`

`ensemblr_kaneo_get_issue` answers an issue's `parent`, and `ensemblr_kaneo_update_issue` sets it with `parentId` (an id or a ticket key) or detaches it with `""`. Name `organization` on every call, by its id or the slug in an issue's URL; issue operations take the ticket `issueId`. `teamId` names the numbering project. List before creating; never move issues to final or archived columns.
