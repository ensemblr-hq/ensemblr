# A user's Stop holds until the next message

Amended by [ADR 0269](0269-the-updater-holds-the-one-gate-for-new-work-and-a-harness-session-is-one-object.md).

Applies to both apps. Revises ADR 0053 and clarifies ADR 0210.

A user pressed Stop, saw the turn end as interrupted, and a few seconds later the agent was working again. Only a second Stop ended it. Stop interrupted the turn that ran and nothing else, while the Harness still held work: a Steer written to Claude Code during a long tool call, a queued message in the Codex or Pi driver, the report of a stopped Subagent, or a Subagent that Claude Code 2.1.332 and later leaves running through an interrupt. It started a run for that work by itself, and both daemons took the run as ordinary work.

## Decision

**A user's Stop holds until the next message.** While it holds, a run the Harness starts by itself is interrupted once and dropped: nothing it says reaches the history, the status stays idle and no second stopped notice appears. The agent's own tool calls and questions are refused. A Subagent's are not, and background events are recorded as usual. In Ensemblr the refusal comes from `ensemblr_policy::gate`, like every other: the Stop is one of the facts it judges a call by, and it records nothing and sends no Steer. The approvals and questions the stopped turn was waiting on the user for are withdrawn, so a late Allow reaches nothing.

**One Stop interrupts three such runs at most.** A Harness that keeps starting them, as Codex can to carry on with a goal, would spend a model request on each where nobody sees it. The fourth is left to run, so it shows and can be stopped.

**The next message ends it.** A message, a queued message sent now, a resumed queue, an automatic continue the user armed, or setting or resuming a goal releases the Stop once it reaches the Harness. Pausing or clearing a goal does not. A message sent while the stopped turn, or a run after it, is still ending is held and sent when that run ends, so it is not written into a run that is going away. In Ensemblr it waits in the queue and goes ahead of what the Stop holds there, and the queue doesn't drain by itself after a stopped turn. If it can't be sent when the run ends (an update closing admission, a failed write), the whole queue stays held in its saved order, and Resume sends what the Stop held first. A new Harness process starts with no Stop.

**Stop drops what was waiting.** The Codex and Pi drivers drop the messages queued behind a turn when they are asked to interrupt it, even if the turn completes first. Concierge drops what it had written and Claude Code hadn't taken, so none of it is sent again.

**Concierge stops the Subagents Claude Code leaves running.** Where the CLI spares them on interrupt, Stop also sends `stop_task` for each one.

**Ensemblr's Stop orders itself after a starting Session.** It waits for the Session's start lock, so it reaches the actor after the first message, and it stops the Session and its sub-agents at once. A sub-agent it can't stop is logged and doesn't fail the user's Stop.

One small state machine in `ensemblr-harness` (`StopHold`) holds the rule, and each daemon keeps one per running Harness. Claude Code forgets an interrupt that arrives before its turn starts, so a Stop sent that early is repeated when the turn starts.

## What changes for earlier decisions

ADR 0053 has Claude Code hand Claude the report of a stopped Subagent in a turn of its own. After a user's Stop that turn is now interrupted. ADR 0210 still holds: background work survives Stop. What it now also means is that the agent starts no run of its own until the user writes. The run Claude Code starts when background work finishes after a Stop is dropped, and so are the first ones Codex starts to carry on with a goal, up to the three above.

## Considered options

- **Kill the CLI on Stop and resume the conversation.** It can't fail to stop, but it kills the background work ADR 0210 keeps and loses what the process held in memory.
- **Interrupt again only within a few seconds of the stopped turn.** No ADR changes, but the window is a guess, and a report that arrives later still runs the agent.

## Limits

A run dropped this way leaves no trace in the history, although the Harness keeps it in its own conversation. A Steer that Claude Code takes up only in such a run is not replayed into the history's branch points. Ensemblr still waits for the stopped turn's result without a deadline.
