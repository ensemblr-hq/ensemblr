# Local slash commands end their turn, and Stop escalates to the process

Sending `/mcp` left a Task working forever, and Stop did nothing. Claude Code runs some slash commands itself, without the model: `/mcp`, `/context`, `/usage`, `/color` and others. Recorded against Claude Code 2.1.296, such a message gets the turn's `init`, then an assistant message with the model `<synthetic>` and a top-level `local_command_run` naming the command, then a `result` with `local_command` set and zero usage. It never gets a replay of the message, and the daemon counts a message as taken only on its replay (`Turn::waiting`). The result ended the turn but the message stayed waiting, so the Task stayed Working. Stop sent an interrupt, Claude Code acknowledged it with nothing to interrupt, and no result followed.

Four changes, all in the daemon and `concierge-claude`:

- **A local command's result acknowledges its message.** A `result` whose `local_command` is set counts as Claude taking one message: the daemon takes one off `waiting` (never below zero) and ends the turn as usual. Its zero usage doesn't touch the Context window reading.
- **What it prints is a Command output, not a message from Claude.** `concierge-claude` reads the synthetic answer, and the `system` message with subtype `local_command_output` that Claude Code's types also define, as `Event::CommandOutput`. Other synthetic assistant messages, such as API errors, stay Claude's. The store records `TaskActivity::CommandOutput`, kept out of full-text search like a notice, and clients get `EntryKind::CommandOutput` with the command and its text. The Linux UI shows it under the command's name, smaller and quieter than Claude's answers and set off by a rule, with selectable Markdown, since `/context` prints about 50 KB of tables.
- **Stop always ends the turn.** Once Claude Code acknowledges an interrupt, the Task gives the turn 5 seconds (`WIND_DOWN`) to end. If it hasn't, or if the interrupt isn't acknowledged within 5 seconds or fails, the daemon terminates `claude`: SIGTERM to its process group, then, if the process hasn't exited 2 seconds later, SIGKILL to the group, then it reaps the process. It signals the group and never the process alone, because under a sandbox or a wrapper that process isn't `claude`. Once the process has exited, what it left running is its own business, as after `stop()`: the group can't be signalled safely after the process is reaped. The turn ends as interrupted, and the Task goes back to Idle. The next message starts `claude` again with `--resume`, the way an Access level change does. The deadline is an arm of the actor's loop, so the Task keeps answering clients while it waits. When it passes, the daemon first reads what `claude` already sent, since the turn's result may be among it, and stops `claude` only if the turn still hasn't ended. A message sent during those 5 seconds is held rather than written to `claude`, where it would end with the interrupted turn: it goes to the same `claude` once the turn ends, or, if `claude` is stopped, to the one that starts straight away with `--resume`. Either way the Task stays Working instead of going back to Idle.
- **Commands that only work in the terminal are marked.** Each turn's `init` lists `terminal_slash_commands`, Claude Code's own list of commands whose UX needs its terminal. `CommandOption` gets `terminal_only`, and the "/" completion keeps those commands but dims them, tags them "Terminal only" and lists them after the others. Concierge keeps no list of its own (ADR 0026).

## Considered options

- **Ending the turn on any `result` and clearing `waiting`.** Simpler, but a result can arrive while a message written mid-turn still waits to be taken, and that message would lose its turn.
- **Recognizing local commands by name before sending them.** That needs a list of Claude Code's built-ins, which changes with every release. The `result` already says which command ran.
- **Hiding terminal-only commands from the completion.** Some still print something useful in a Task. Marking them tells the user what to expect without taking the command away.
- **Making Stop fail when `claude` doesn't answer**, which it did before. That left the user with a Task they couldn't stop.

## Consequences

- `Session` has `terminate()`, beside `stop()`, which waits for the process to exit by itself.
- `TurnResult::local_command`, `SlashCommand::terminal_only` and `Event::CommandOutput` are new in `concierge-claude`.
- `EntryKind::CommandOutput` and `CommandOption::terminal_only` are new, and `PROTOCOL_VERSION` is 15. A daemon and a client from either side of the change refuse each other at the handshake; they ship together.
- A turn stopped this way ends without Claude Code's own record of the interruption. The resumed session continues from what Claude Code saved before it was terminated.
- The Mac app needs its own view of a Command output entry when it renders history (phase 12).

ADR 0060 keeps the text of the messages `claude` hasn't taken, in `Turn::unread` in place of `Turn::waiting`, and sends them to the next `claude` once when one exits without reading them.

Update (ADR 0063): The macOS app renders a Command output entry with the same GPUI code.
