# The context meter reads against the window the Harness compacts at

Amends ADR 0042's rule that the window comes from the turn's result, and from the model's name until then.

Two readings were wrong in Ensemblr. An Opus Session showed a 1,000,000-token window while the user's Claude Code settings set `autoCompactWindow` to 750,000. Claude Code 2.1.319 compacts at the smaller of the model's window and that cap, but the `contextWindow` in a result's `modelUsage` is the model's own window, so the meter showed a conversation at 700,000 tokens as 70% full when Claude Code would compact it at 750,000.

A Codex Session showed 200,000 tokens. Codex states `modelContextWindow` in every `thread/tokenUsage/updated` (258,400 for the model in our recordings), but `ensemblr-codex` passed it on only in the turn's result. Until then the daemon guessed from the model's name with Claude Code's table, which has no OpenAI model and falls back to 200,000. A sub-agent often lives a single turn, so its window never left the guess. Pi had the same gap with its models' `contextWindow`.

## Decision

**A driver states the window on each answer it knows it for.** `AssistantMessage::set_context_window` puts it on the answer, and the daemon's reading takes it over the guess from the name. A result's `modelUsage` still corrects it at the end of the turn. Codex states `modelContextWindow` once Codex has said it, and Pi its model's `contextWindow`.

**`ensemblr-claude` caps Claude Code's window where its settings do.** It reads the cap from the answer to `get_settings`: `CLAUDE_CODE_AUTO_COMPACT_WINDOW` from the settings' `env` or the environment the process starts with, then `modelSettings.<model>.autoCompactWindow` (matched by the canonical model name, so dated, `[1m]`, Bedrock and Vertex spellings match too), then the top-level `autoCompactWindow`. `"auto"` and an absent setting cap nothing, and a value outside Claude Code's 100,000 to 1,000,000 counts as absent. With a cap, every answer states the window capped, from the last result's `contextWindow` for its model or the guess before one, and each `modelUsage` entry's `contextWindow` is capped in the result.

**Ensemblr asks for the settings at every start** (`CliBackend::reading_compact_window`). Without it, a backend asks only when the session runs at Claude Code's own effort, as before, and takes the cap from that answer when it has one. Concierge's daemon doesn't opt in, so its scripted test `claude`s see no new request.

## Considered options

- **`get_context_usage` after every turn.** Claude Code's answer has `maxTokens`, the window it compacts at, whatever set it, experiments and model defaults included. It also builds the whole `/context` breakdown each time, and with fifty agents running that is too much work for a number the settings already give.
- **The daemon reads `~/.claude/settings.json`.** It would have to merge the user, project, local and managed files as Claude Code does, and only `ensemblr-claude` knows Claude Code.
- **A table of OpenAI models' windows next to Claude Code's.** Codex already says the window, and a table goes stale with each model.

## Consequences

- A change to `autoCompactWindow` reaches a Session at its next start; Claude Code's own experiments and model defaults (the window its `/context` calls `model-default` or `experiment`) aren't read, so the meter shows the model's window there.
- The window an answer states is an extra field on the event (`context_window`), which only these drivers write.
- Concierge's meter is capped too when its session asked for the settings, which it does when the Task runs at Claude Code's own effort.
