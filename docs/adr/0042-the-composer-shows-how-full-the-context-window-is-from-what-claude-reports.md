# The composer shows how full the context window is, from what `claude` reports

THE-264 puts a context window meter in the composer: a ring that fills as the conversation grows and changes colour past 80%, and a panel with the tokens used, the window's size, a bar and the percentage. The open questions were where the two numbers come from, what to do before Claude Code has said, and whether the reading should outlive the daemon.

A recorded session and two live calls on Claude Code 2.1.292 show what the stream says:

- Every assistant message carries the API's `usage`. Its `input_tokens`, `cache_read_input_tokens` and `cache_creation_input_tokens` add up to everything the model read for that answer, which is the whole conversation so far. The same message can arrive more than once with the same `usage`, one for each content block.
- Every `result` carries `modelUsage`, keyed by model id, and each entry has the `contextWindow` Claude Code works with for that model: 200,000 for Haiku 4.5 in the recordings. A turn that ran a subagent or one of Claude Code's own background calls on another model has an entry for that one too. Its token counts are the session's totals, not the conversation's size, so they say nothing about how full the window is.
- `/compact` sends a `status` of `compacting`, then a `compact_boundary` system message whose `compact_metadata` has `pre_tokens` and `post_tokens` (48,396 and 19,848 in the live call), then a `result`. No assistant message comes until the next turn.
- The `models` list in the handshake has no window sizes.

## Decision

**The tokens used come from the Task's own latest answer.** `concierge-claude` adds `AssistantMessage::context_window_used`, the sum of the three input counts. A subagent's answers don't count, because its conversation is its own, and neither does an answer with no usage, such as the ones Claude Code writes itself.

**The window comes from the turn's result, and from the model's name until then.** `TurnResult::context_window(model)` reads the `modelUsage` entry for the model of the Task's answers, by its id or its `canonicalModel`, or the only entry when there is one and it is of the same family (Opus, Sonnet, Haiku). A lone entry of another family is a background call's, as in a resumed session whose turn made only a Haiku call, and the name-based guess stands. Before the first result, and when a result says nothing, `concierge_claude::context_window` guesses from the name with the table Claude Code 2.1.292 itself uses: a million tokens for any id with the `[1m]` suffix and for Opus 4.7 and later, Sonnet 5 and later, Fable and Mythos, and 200,000 for the rest. The result corrects a wrong guess at the end of the turn, for example a Sonnet 4.6 that runs with the million-token beta.

**A compaction drops the reading to `post_tokens` straight away.** If a `compact_boundary` has no `post_tokens`, the Task has no reading until Claude's next answer.

**The daemon keeps the reading in memory.** The Task actor holds it and sends `Update::ContextWindowChanged` to the Task's subscribers whenever it moves, and `TaskState` carries it for a new subscriber. It isn't history: an event per answer would grow the log every Machine syncs (ADR 0009, 0011) with a number that is stale by the next answer. After a daemon restart a Task has no reading until Claude answers again, and the composer shows no meter until then.

**The meter belongs to the Task view, not the Task list.** The reading travels on the Task subscription, not in `TaskInfo`, so a list subscription doesn't hear about every answer in every Task.

**The Linux composer draws it beside the microphone.** The ring is in the muted text colour and turns the brand's orange past 80%. The theme's `warning` is a second orange next to the brand's, so the meter reuses the accent. The panel opens on click and adds a line saying Claude Code compacts the conversation when the window fills. The Quick panel has no toolbar to put it in and its Chats are short, so it has none.

## Considered options

- **Adding `output_tokens` to the tokens used.** The answer is in the conversation from the next request on, and the next answer's input counts it then. Adding it now would count it twice once that answer arrives.
- **The window from `modelUsage` only.** The meter would be empty for the whole first turn of every Task, and wrong for a resumed session whose result names only a background model.
- **The `/context` command.** It prints a breakdown as text for people to read. Parsing it would mean sending a command after every turn and depending on its wording.
- **Recording the reading as a Task event.** It would survive a restart, but at the cost of an event per answer synced to every Machine, for a number only the open Task view shows.
- **Putting it in `TaskInfo`.** Simpler for clients, but every answer in every Task would reach every Task list subscriber.

## Consequences

- `TaskState` has `context_window` and `Update` has `ContextWindowChanged`. Both read as absent from an older daemon. `PROTOCOL_VERSION` stays 13, as THE-264's thinking level work set it in the same release.
- The fallback table is a copy of what Claude Code 2.1.292 knows. A new model family gets the 200,000 guess until its first result, or until the table is updated.
- The Mac app (phase 15) gets the same reading through the client and draws its own meter.

Update (ADR 0063): The Mac app is this same GPUI app, so what this ADR left for the Mac app needs no work of its own.
