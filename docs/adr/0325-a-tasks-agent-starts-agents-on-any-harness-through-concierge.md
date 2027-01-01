# A Task's agent starts agents on any Harness through Concierge

Applies to Concierge. Amends [ADR 0053](0053-subagents-are-recorded-under-their-call-and-keep-their-task-at-work.md) and [ADR 0089](0089-a-task-can-run-on-pi-and-other-providers-come-through-it.md).

A Task runs on one Harness for its whole life (ADR 0088), and its agent could get help only from that Harness's own Subagents. Claude couldn't ask Codex for a second reading, a Codex Task couldn't hand a cheap job to a model that comes through Pi, and a Pi Task had no Subagents at all. The user had to start a second Task and carry the text across by hand (PS-531).

Ensemblr solves the same problem with Sessions that start Sessions (ADR 0111, 0270). Concierge may not depend on that crate (ADR 0102), and it has no tree of Tasks: a Task is one conversation with one answer. So the help belongs inside the Task.

## Decision

**The daemon gives a Task's agent five tools: `list_harnesses`, `start_agent`, `send_to_agent`, `wait_for_agents` and `stop_agent`.** They are one MCP server, `concierge-agents`, on the loopback address. Each launch of a Task's Harness gets a token of its own, which reaches that Task and ends with the process. A call still on its way when its process ends is dropped, so it can't be taken for one of the next process. The Harness's own Subagents share the token, so they can start agents too, also after the Task's turn. The server refuses a request with an `Origin` or another `Host`, so a web page can't reach it. Which launches get it is decided by the `connectors` module's plan (ADR 0056). It holds no Harness credential: each agent's Harness reads its own.

**An agent is a Harness process that the Task's actor owns.** It works in stints. `start_agent` begins one, and so does a `send_to_agent` to an agent that ended. The process ends with the stint, and a follow-up resumes the Harness's session once nothing of that process is left. A message to an agent at work waits for its current turn. We rejected hidden Tasks: every list, Sync, sharing and the sidebar would have had to learn to leave them out.

**In the history an agent is a Subagent of the call that began its stint.** What it writes and calls is recorded under that call, and its answer is the call's result, as ADR 0053 has it for Claude Code's own. One new activity, `agent_started`, keeps the Harness, the model and a few words on the work. An older Concierge skips an activity it doesn't know and shows the rest as a tool call with its result, so `EVENT_FORMAT` stays. A stint that was stopped gets no result, which is how a stopped Subagent already reads.

A stint starts only for a call that the Harness's own events have shown, so nothing runs without a row. The MCP request and the event come on two channels and don't name each other. The server matches them by tool and arguments, waits up to three seconds for that, then takes the oldest call of the same tool that started nothing, and refuses after three seconds more.

**An answer reaches the Task's agent once.** A `wait_for_agents` call takes it, and when several calls wait for the same agent each gets it. It counts as read only when a call was there to take it. A follow-up to an agent whose answer nobody read brings that answer along. If nobody waits and the Task's agent has no turn, a message from Concierge starts one and hands it over, as Claude Code does by itself for its own Subagents. The Task stays at work until then, and so do an update and an idle restart (ADR 0269). After the user's Stop nothing is handed over (ADR 0247), and nothing is written to a process that is being stopped, as when the Task is archived. `wait_for_agents` still has those answers while the daemon runs. Stop ends every agent, and an agent's row has a Stop that ends that one alone.

**An agent gets at most what its Task has.** It starts through the same `launch` as the Task's Harness, at the Task's Access level, Approval mode, Grants, Connectors and Folders, in a sandbox of its own below Full access. Three things it never gets. Computer use, because one Task holds the pointer at a time. Ensemblr's server, because a Bridge token belongs to the Task. And these tools or its Harness's own Subagents, so agents are one level deep and everything that runs has a row. It does read the linked Ensemblr Projects that the Task reads, and never writes them, as the Task doesn't (ADR 0187). The first call to an MCP server that the catalog didn't know when the agent started is decided by the Task's Connectors, and refused when they can't be read. Lowering the level, detaching a Folder or turning a Connector off ends the agents that held it, together with the Task's own process. Each agent has a state folder of its own, `agents/<task>/<session>`, since two processes of one Harness can't share one.

**Prompts and Questions say who asks.** An agent's request ids carry its call, so an answer can't reach another agent's. A prompt shows the agent's Harness and its work, and a native Subagent's does too. Codex gives its Subagents no id, so its driver adds the call that started the one that asks (`SUBAGENT_CALL`), which it knows from the turn the hook names. Muse's driver names a Subagent by the id it reported the start under. Ensemblr gets that one too, since both apps share the driver.

**At most four agents work at once in a Task.** A fifth is refused, and its agent is told to wait for one to end. The number is a constant: nobody has asked for another yet, and each agent is a process with a sandbox.

**Two settings, for every Task on the Machine.** "Cross-Harness orchestration" lets agents run on another Harness than the Task's. Off, the tools start them on the Task's own. A second switch for each Harness that has Subagents of its own (Claude Code, Codex and Muse Code) turns those off, so that it starts agents only through Concierge. All are on by default, which keeps today's Tasks as they are. A change applies from a Task's next turn and cuts off none that runs. They are stored with the defaults for new Tasks, beside Muse's Contributor mode, and no Project or Task overrides them yet.

**"Subagent" is the one word for both kinds.** A helper from the Harness's own tool and one from Concierge's look the same in a Task and behave the same, so a second word would split rows that don't differ.

## Consequences

- An agent is a whole Harness process with its own context, so it costs more than a native Subagent and starts slower. The Task's instructions tell its agent to use its own Subagents for help on the same Harness, and these tools for another Harness or a chosen model.
- An agent uses the user's plan or key on its Harness. Concierge shows neither the cost nor a limit before it starts one. A usage limit that stops an agent is the reason on its row.
- An Automation's Run still ends with its Task's first turn (ADR 0053). Agents it started go on, and their hand-over is a turn after the Run.
- After a daemon restart the history shows every agent, and none of them can be sent a follow-up: what they were lives in the actor.
- What one Harness calls a model means nothing to another. `list_harnesses` gives the names, and a model the Harness doesn't offer is refused with those it does.

## Considered options

- **Each agent a Task of its own.** It would reuse the whole Task view. It would also need a parent, a place in the sidebar or a rule to hide it, a rule for deleting, and its answer carried back anyway.
- **The Harness CLIs from the agent's shell** (`codex exec`, `claude -p`). It works today at Full access. Nothing of what they do reaches the history, their prompts reach nobody, and in a sandbox they can't sign in.
- **Ensemblr's control layer.** It starts Sessions in git worktrees, and ADR 0102 keeps it out of Concierge.
- **A tool on stdio for each Harness.** A sandboxed Harness would start a program of ours inside its sandbox, which needs the daemon's socket, and that socket answers far more than these five calls. The loopback server answers only them.
