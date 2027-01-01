# A Harness failure is a code that earns its recoveries, with the Harness's words beside it

Amended by ADR 0327: the codes live in `ensemblr-base`, their sentences in `ensemblr-ui`, and Concierge uses both.

Builds on ADR 0115, 0121, 0203 and 0210. Claude Code, Codex and Pi report about two hundred error states between them: before a Session starts, while it starts or resumes, during a turn, and when the process dies or goes silent. The daemon mapped them to eight `TurnFailure` codes and a handful of request failures, dropped the Harness's own words, and sent some to the wrong code: a refused model change read as "That chat isn't running." The app answered most of them with Retry, which repeats the failure.

## Decision

**One taxonomy, sorted by recovery.** A failed turn carries one of fifteen `TurnFailure` codes. A Session whose Harness didn't start or resume carries a `StartCause` or a `ResumeProblem`. Retrying, compacting and not responding are live status. A refused setting change and a control request the Harness didn't answer in time get their own request failures. Two Harness states share a code when they share a recovery and a cause the user must understand; they get separate codes when either differs. Phase 23's plan holds the table from each Harness's states to the codes.

**The drivers classify, the daemon maps.** Each driver turns its protocol's error states into harness-neutral events in `ensemblr-harness`: a classified failure, a retry, a compaction phase, a warning. Only the driver reads its protocol (ADR 0087, 0089). The daemon maps each event to the core code one to one, and falls back to `AssistantError` and `TurnResult` when a driver sent no classified failure.

**The Harness's words travel beside the code, never in place of it.** A failure keeps a detail: the provider's or the Harness's text, or a crashed process's stderr tail, at most 4 KiB, control sequences stripped, the Workspace's known secret values redacted, with the HTTP status when the Harness gave one. The timeline stores it with the failure, so it survives a restart and appears in the diagnostics bundle. The app shows it only under a disclosure, in an output box. The code alone picks the sentence and the recoveries. This keeps ADR 0115 whole: the daemon still writes no sentence a person reads, and the detail is evidence the provider wrote, shown as it is.

**Each code owns a fixed set of recoveries.** Retry, Continue, Edit prompt, Sign in, Switch model, New Session, Open status page, Open diagnostics, Open Connectors, Restart. The app holds the table, one arm per code, so a new code fails to compile until it has its recoveries and its words. Ensemblr runs no recovery by itself, with the one exception below. A Harness's own automatic retries are shown, not added to.

**Continue at reset is the one message Ensemblr sends that nobody typed.** When a turn stops on a rate limit and the Harness reported when the exhausted window resets, the daemon sends the Session "Continue", the words the row's Continue button sends, once, 30 seconds after the reset. It does so only when the user armed it from the row, or while AFK is on, which is the user's standing instruction to carry on without them. The message takes the normal send path and passes the same check as a typed one. Its timeline entry says who armed it. Any message that reaches the Session first, turning the switch off, AFK turning off (for one AFK armed), closing the Session or a daemon restart disarms it, and a continue the user armed never arms again on its own.

**Each failure lives where its scope is.** A failed turn is a row in the timeline. A Session that can't start or resume is a block at the end of its chat tab. A transient state is a trigger in the activity strip above the composer. A refused setting change is the composer's problem strip. Marks, tooltips and notifications share each code's words. Toasts are for transient request failures only. Nothing is a window-wide banner.

**Restart is a user action.** The user can end a Session's Harness process group and have it resume on the next message. It is allowed in every mode, and it isn't on the agent control table, like stopping background work (ADR 0210).

**Not responding is a status, never an action.** The daemon reports a running turn as not responding after three minutes with no Harness event while no tool call, approval or question is open. It offers Stop and Restart and does nothing on its own.

## Why

A user who hits an error needs two things: what happened, in words they can act on, and a button that does the next useful thing. A code per recovery gives both, and the app can test that every code has them. A code per provider error would give the app close to a hundred cases that share a dozen answers, and every new CLI version would add more. A single code with only the provider's text would leave the app unable to offer anything but Retry.

The drivers already parse their protocols and are the only crates allowed to. Classifying there keeps Claude's names, Codex's tags and Pi's stop reasons out of the daemon, and gives Concierge the same events when it wants them.

A rate limit is the one failure with a known end, and the recovery after it is always the same message. A user who has walked away, or who turned AFK on, otherwise comes back to a Session that sat idle for hours after the window reopened. The bounds keep the exception small: one message per failure, sent only for a reset the Harness reported for the window that ran out, armed only by the user or by AFK, and checked like any message the user sends.

The provider's text is what a support request needs and what the user searches for. Keeping it behind a disclosure lets the row stay one sentence while losing nothing. A cap and the redactor keep it from growing the store or carrying a secret the Workspace knows.

## Alternatives weighed

- **A code per provider error.** Exact, but the app would carry most of a hundred arms that render the same buttons, and each Harness release would change the set. Rejected for codes per recovery, with the provider's text as detail.
- **Keep the flattened codes and show the text.** The smallest change, but a full context window and an overloaded provider would still both offer Retry, and only one of them is helped by it. Rejected.
- **Provider text only in the daemon's log, with an Open log button.** Keeps the store smaller, but the text would be gone from the row after the log rotates, and reading a log is a worse first step than reading the row. Rejected for a capped copy on the row, with the log kept as well.
- **Ensemblr retries transient failures itself.** The Harnesses already retry with backoff. A second loop on top would double the requests and could repeat a turn's side effects. Rejected. Continue at reset isn't a retry: it waits for a time the provider named and sends a new message once.
- **Continue at reset always on, or only in AFK.** Always on would send messages for users who wanted to stop at the limit. Only in AFK would leave a user who is present but stepping away no way to ask for it. The user chose both AFK and an opt-in switch on the row, off by default.

## Consequence

`TurnFailure` grows from eight codes to fifteen, and timeline failure and notice entries gain an optional detail. Old logs read unchanged, and the protocol version moves.

`SessionNotRunning` now means only that the Session's process is gone. Code that relied on it for a refused change or a timeout changes with this phase.

The timeline stores up to 4 KiB more per failed turn. The Workspace's redactor knows only the secret values Ensemblr handed the Harness; a secret the provider echoes that Ensemblr never saw stays in the detail as the provider wrote it.

A start or resume problem and an armed Continue at reset are live state on the Session's summary and aren't logged. After a daemon restart both are gone: the next message tries the start again, and nothing re-arms a continue until the user turns the switch on or turns AFK on again.

The carry-on text "Continue" moves from the app's strings to `ensemblr-core`, so the daemon and the row's button send the same words.

Setup reports a model list that fails as Models unreadable instead of keeping Ready, so a Harness can show as not ready where it used to look fine.
