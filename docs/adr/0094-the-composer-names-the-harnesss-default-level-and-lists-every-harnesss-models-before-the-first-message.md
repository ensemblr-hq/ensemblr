# The composer names the Harness's default level and lists every Harness's models before the first message

Amended by [ADR 0327](0327-pis-models-follow-its-sign-ins-and-the-other-harnesses-are-listed-every-few-hours.md): the daemon lists models again while it runs, not only when it starts.

Partly supersedes ADR 0091. The model picker said "Opus 5.5 · Default" for a thinking level left to the Harness, and the user couldn't tell whether that meant Low or Max. Codex's model menu had no row for Codex's own pick, so a Task on Codex's default model had nothing checked, and once the user picked a model nothing led back to Codex's. Pi listed no models until a Task on Pi had sent its first message. And the two-line placeholder ADR 0091 introduced looked crowded.

## Decision

**Each Harness says which level it runs a model at, and the composer names it.** `ModelOption` carries `default_level`. The Harness crates write it in a model's extra fields under `defaultReasoningEffort`, the key Codex's `model/list` already uses, and `concierge-harness` reads it from there.

- Codex: its own `defaultReasoningEffort` for each model.
- Claude Code: a session started without `--effort` asks `get_settings` after the handshake. Its `applied.effort` is the effort the next request goes out with, and it is marked on each listed model whose `resolvedModel` is `applied.model`. Claude Code works that level out from the user's settings, the account and the model, so only `claude` can say it; Concierge doesn't try. The other models stay unnamed.
- Pi: `get_state`'s `thinkingLevel`, fitted to each model's levels, for a session started without `--thinking`.

The picker reads "Opus 5.5 · Extra high" for a Task left on Claude Code's level, and the first row of the level submenu reads "Claude Code default · Extra high", with "Follows Claude Code if its pick changes." under it. "Default" is left only for a level the Harness didn't name.

**The daemon keeps what a Harness said about its defaults.** A session the Task started on a model or level of its own can't say what the Harness would have picked. The list of offered models and a Task's own options take a missing default model and a missing default level from what an earlier report said, while the model still offers that level.

**A Harness without a `default` of its own gets one.** When a list marks a default model but has no `default` entry, as Codex's and Pi's do, the daemon puts a "Default" row first. Its description names the model it stands for, and it has that model's levels and default level. Picking it is picking no model, the same as Claude Code's `default`, and the daemon fits a Task's level to it the same way.

**The daemon lists Codex's and Pi's models when it starts.** The warm spare already lists Claude Code's (ADR 0023). For Codex and Pi, when this Machine has them, the daemon starts a short-lived process in the home directory at Full access, with no sandbox, as the catalog probe does for `claude` (ADR 0056). Codex runs `codex app-server` through the handshake and `model/list`, and starts no thread. Pi runs `pi --mode rpc --no-session` and answers `get_state`, `get_available_models` and `get_commands`; it keeps no session and loads none of Concierge's extension. Neither is sent a message, so neither costs API usage. The answer is reported as that Harness's offer, which the store keeps for the next start (ADR 0040). A probe that fails or finds no models is logged, and the cached list stays.

**The placeholder is one line.** It reads "Ask Claude anything. Type / for commands or @ for files." Send's tooltip still names the send key.

## Considered options

- **Working out Claude Code's default effort in Concierge** from `effortLevel` and `modelSettings` in the user's settings. Claude Code also weighs server flags and per-model defaults that no settings file shows, so the name would be wrong for anyone who never ran `/effort`.
- **Asking `get_settings` once per model** by switching the warm spare through every model. Every row would name a level, but the spare would leave the model a new Chat starts on, and each start would cost a round trip per model.
- **Marking Codex's default model in its own row**, as "GPT-6.1-Sol (default)", instead of adding a "Default" row. The menu would check the model a Task runs on, but picking any model pins it, and nothing would lead back to following Codex's pick.
- **Running the probe inside a sandbox.** A probe is no Task: it has no Folders and no Access level, and it runs the user's own `codex` or `pi` the way they run it in a terminal. The catalog probe set this precedent.

## Consequences

- A Task left on the Harness's level and a Task that picked the same level look the same in the picker. The submenu checks the default row for the first.
- On Claude Code only the model a session runs on gets a named level, so the "Default (recommended)" row and the model it stands for show it, and the other models still say "Claude Code decides how long to think." A Task that switches model keeps the level named at its start until its `claude` starts again.
- Every Claude Code start left at its own effort sends one more control request. A `claude` that doesn't answer within five seconds costs the name of the level, not the start.
- If a Task's session reports in the two seconds or so before a probe does, the probe's answer replaces it. For Pi the commands then lack Concierge Skills until that Task's own session reports again; a Task's own composer never reads them from the probe.
- Pi's level is fitted to each model with Concierge's rule (ADR 0040). Pi clamps with its own rule, so on a model that lacks the level the two can name different ones.
