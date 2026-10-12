# A Task's thinking level changes in the running `claude`, and going back to the default restarts it

THE-264 puts the thinking level, Claude Code's `--effort`, in the composer. Each model in the Model picker opens a submenu of the levels it offers, and the pick applies from the Task's next message. ADR 0040 already gives a new Task its level and starts `claude` with it, and the store has a `ThinkingLevelChanged` event that nothing recorded yet. The open question was how a running `claude` learns a new level. Claude Code 2.1.292 has no control request of its own for it. There is no `set_effort`, and `set_max_thinking_tokens` sets a token budget, not the effort.

It does have `apply_flag_settings`, the request its own remote control uses to change settings in a running session. Sent `{"effortLevel": "low"}`, the session switches to that effort, and `get_settings` reports `applied.effort: "low"` afterwards, with no restart and no turn. Every level from `low` to `max` works. A word it doesn't know gets a success answer and is ignored. A null doesn't go back to the default: on an account whose settings pick `xhigh`, the session reports `medium` afterwards, whether `claude` started with `--effort` or not. These results come from Claude Code 2.1.292 over stream-json, without sending a message.

## Decision

**The running `claude` takes a new level from `apply_flag_settings`.** `Request::SetThinkingLevel { task, level }` records `ThinkingLevelChanged` and reports the Task again. The actor then sends `apply_flag_settings` with the level's word. The next request to the model uses it, so a turn under way may finish at the new level. `concierge-claude` sends it as `Session::set_thinking_level`, which takes a level and has no way to ask for the default.

**Going back to the default restarts `claude` before the next message.** A `claude` that runs at a level of its own, from `--effort` or from an earlier change, stops and starts again on the same session with `--resume` and without `--effort`, the way it does after an Access level change. A message sent while a turn runs still goes to the running `claude`, which keeps its level. Picking the level it runs at again before the next message cancels the restart. A `claude` that refuses the request, or doesn't answer within five seconds, restarts the same way, but with `--effort` for the Task's level. If Claude Code rejects that level at start, the Task fails with Claude Code's own message, as ADR 0040 describes, so a level never fails silently.

**The Task keeps the level the user picked, and `claude` gets the closest one its model offers.** ADR 0040 fits a new Task's level to its model, and the actor does the same for a running Task: it uses the model's `supportedEffortLevels`, takes the lower of two equally close levels, and gives a model without levels none. `claude` is sent the fitted level, and the daemon remembers it, so a change that fits to the level `claude` already runs at sends nothing. After a model switch the actor sends the fitted level again, because the switch may have moved it.

**The daemon accepts any level, and the UI offers only the model's.** The submenu lists Claude Code's default and the levels the model offers, in the words Settings uses, and the button reads "Opus 5.5 · High" with the fitted level. A model whose levels Claude Code doesn't list is a plain item, and picking it keeps the Task's level. Picking a level in another model's submenu sends `SetModel`, then `SetThinkingLevel`. If Claude Code refuses a level at start, the Task fails with Claude Code's own message, as ADR 0040 describes. If the daemon refuses the request, the refusal shows under the history.

**History shows the change.** `EntryKind::ThinkingLevelChanged` carries the new level, or `null` for the default. The Linux timeline says "Thinking level changed to High." and `concierge attach` prints the change.

## Considered options

- **Restarting `claude` for every change.** Simple and certain, but every pick would stop the process and whatever it runs in the background, for a change Claude Code can make in place.
- **Sending `null` to go back to the default.** Claude Code sets `medium`, not the default the user's settings pick, so the Task would run at a level nobody chose.
- **`update_settings` with `effortLevel`.** It writes the user's own Claude Code settings, so it would change every Claude Code session on the machine, not one Task.
- **Refusing, in the daemon, a level the model doesn't offer.** Trying another model would then cost the Task the user's level. Fitting keeps the choice and still never sends a level the model would refuse.

## Consequences

- `PROTOCOL_VERSION` is 13.
- `Session` has `set_thinking_level`, and its test double implements it.
- After the level goes back to the default, a Task's next message waits for a fresh `claude` to start.
- Claude Code ignores an `effortLevel` it doesn't know without saying so. The daemon only sends levels it fitted to what the model lists, so this doesn't come up.
- The Mac app (phase 15) gets the same submenu through `set_thinking_level` on the client.

Update (ADR 0063): The Mac app is this same GPUI app, so what this ADR left for the Mac app needs no work of its own.
