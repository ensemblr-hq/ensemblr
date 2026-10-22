# The model picker names the Harness's default model

Partly superseded by ADR 0094. The picker now names the level the Harness runs a model at instead of "Default", Codex and Pi get a "Default" row of their own, and the placeholder is one line again: "Ask Claude anything. Type / for commands or @ for files." Marking the Harness's default model still stands. The text below is kept as the record of the earlier decision.

A Task that names no model runs on its Harness's default, and the composer's model picker said only "Default". The user couldn't tell which model that was without opening the menu, and on Codex not even then. They asked for the Harness's mark, the model and the thinking level, with "Default" only for what is left to the Harness. A longer label also left less room for the hint in the button row ("Enter to send · / for commands · @ for files"), which was already cut short.

## Decision

**The daemon marks the model a Task that names none runs on.** `ModelOption` carries `is_default`. `concierge-harness`'s `default_model` reads it from what each Harness lists: the model Codex marks `isDefault`, or, on Claude Code, the first other model whose `resolvedModel` is the one `default` resolves to (`opus` when `default` is Opus 5.5). Pi says neither, so it marks no model. The mark is part of the cached list of offered models (ADR 0040), so a restarted daemon still has it. An older daemon sends no mark, and the picker says "Default" as before.

**The picker shows the mark, the model and the level.** It reads "Opus 5.5 · High" for a level the Task picked and "Opus 5.5 · Default" for the Harness's own level, because Claude Code doesn't say which level that is. The Harness's mark comes first, except while the Harness picker beside it already shows it (ADR 0088). A model the picker can't name shows "Default" once, never "Default · Default".

**The hint moves into the empty field.** The field is two lines tall and the placeholder used one. Its second line now says how to send and what "/" and "@" do, and it disappears once the user types. Send's tooltip names the send key for when the field has text. The button row keeps its note only for "Not while Claude is using your computer."

## Considered options

- **Reading the name from the description of Claude Code's `default`**, "Opus 5.5 · Best for everyday, complex tasks". It would need no protocol change, but the app would parse Claude Code's prose, and Codex has no such entry.
- **A `default_model` field on `ClaudeOptions`.** The daemon's cache keeps only the models, so the field would be empty after each restart until a Harness reported again.
- **Showing Codex's default level by name.** Codex lists a `defaultReasoningEffort` for each model, but Claude Code doesn't, and a label that means a level on one Harness and "unknown" on another is harder to read.

## Consequences

- A Task left on the defaults and a Task that picked the same model look the same in the picker. The menu still checks "Default (recommended)" for the first.
- On Claude Code the name is the model the handshake resolves `default` to. Nobody has checked a Claude Code whose own settings choose a model. If its handshake still resolves `default` to the account's usual model, the picker names that one, not the model the session runs on.
