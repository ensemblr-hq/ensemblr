# A Task's Harness stops once the Task has nothing to do

Amends ADR 0001's "one long-lived child process per Task" and extends ADR 0023's idle stop for a Chat that took the warm spare.

Until now a Task's `claude`, `codex` or `pi` ran from its first message until the Task was archived or deleted, a change needed a restart, or the daemon stopped. Only a Chat that took the warm spare and got no message within 5 minutes let go of its process (ADR 0023). Every Automation Run makes a new Task, so an Automation on `*/15 * * * *` left 96 idle `claude` processes a day. ADR 0023 measured one idle `claude` at about 290 MB, which comes to about 28 GB after a day, plus a sandbox and its proxy for each one below Full access. With the Ensemblr Connector on, each one also kept an Ensemblr Task token and renewed it every 30 seconds. Ensemblr allows 64 live tokens, so after 64 such Tasks every new Task's token was refused. Chats added to this: every Task the user wrote to kept its process until the daemon restarted.

## Decision

**A Task's Harness stops once the Task has had nothing to do for its idle time.** Nothing to do means no turn, no message waiting for the Harness or being prepared for it, no Subagent at work and no title being made. The countdown starts when the Task gets there, and the next message written to the Harness cancels it. The actor reuses the warm spare's timer, `unused_until`, and the arm of its loop that stops a spare nobody wrote to.

**A Run's idle time is zero (`RUN_IDLE`).** Nobody waits to write to a Run, so its Harness stops as soon as its turn and its Subagents are over. The Run's outcome is recorded before the stop, so it still ends as Completed, Failed or Interrupted.

**A Chat's idle time is 10 minutes (`CHAT_IDLE`).** A reply within that time goes to the running Harness and skips a start. `Config::with_chat_idle` sets another, for tests.

The idle time is chosen each time a turn ends: zero after the turn that is a Run, a Chat's after any other. A message the user writes into a Run's Task later is treated like one in a Chat.

**The next message resumes the session**, as after a Stop that escalated to the process (ADR 0046) or a change of Access level: `claude --resume`, Codex's thread, Pi's session file. A Codex or Pi Task whose Harness never kept a session starts a new one, as it would after a daemon restart.

**A Chat that took the warm spare keeps its own countdown**, 5 minutes for its first message (ADR 0023). Once a turn has run in it, it counts down like any other Chat.

## Considered options

- **Stop a Run's Harness when the Run ends, and leave Chats as they were.** That ends the pile-up of Runs, but every Task the user wrote to still holds a process until the daemon stops.
- **Stop every Harness as soon as its turn ends.** Each reply in a conversation would then start the user's MCP servers, run their `SessionStart` hooks again and wait about 2 seconds for `claude` to start (ADR 0023's measurement).
- **A limit on running Harnesses, stopping the least recently used.** It bounds the memory but not the Ensemblr tokens held under the limit, and a busy Automation still keeps the limit's worth of idle processes.

## Consequences

- A busy Automation keeps only the Harnesses of the Runs at work. A stopped Harness releases its Ensemblr token.
- A reply after more than 10 minutes waits for its Harness to start again. The resumed session has what Claude Code saved, so the conversation carries on.
- The MCP servers the user's setup starts, and their `SessionStart` hooks, run again for each Harness that starts after an idle stop.
- An idle stop leaves the Task Idle. It isn't reported as a failure, and nothing is written to the history.
