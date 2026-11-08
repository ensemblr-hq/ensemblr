# A Text generation model titles Sessions through the user's own Harness

Ensemblr asked no model for text of its own. A Session's chat tab took the first line of its first message, cut at 40 characters, and a Workspace took a provisional name from the same line (phase 6, spec 11). Nothing wrote a commit message, a pull request body or a summary. The owner asked for chat titles from a model, run on a cheap model of its own rather than the Session's, the way T3 Code's "Text generation model" setting works.

## Decision

**A Session's title comes from the Text generation model.** The first line still names the chat tab at once. Then, in the background, the daemon asks the Text generation model for a title and puts it in place of the first line, unless the user or an agent renamed the tab meanwhile. A slash command gets no generated title. Workspace names and branches keep coming from the first line, as before.

**Three settings in config.json hold it** (ADR 0107's split: they are the user's, for every Project): `app.models.textGenerationModel`, `app.models.textGenerationThinkingLevel` and `app.models.titleInstructions`. They go through the same config subscription and patches as every other setting, so the wire gains no message.

**Unset, the model is a small one a ready Harness reports.** `ensemblr_core::text_generation::default_model` reads the model catalogue, the list the picker shows, and takes the first model whose id or name carries a small model's family word (`haiku`, `luna`, `mini`, `nano`, `flash`, `lite`) as a word of its own: from Claude Code first, then Codex, then Pi. A newer Haiku or Luna is found with no change to the code. When no Harness reports one, no model is asked and the first line stays. The app shows the resolved default with the same function. An unset thinking level is the model's quickest.

**A model that fails falls back to the Session's own.** A chosen model whose Harness doesn't run, that doesn't start, crashes, asks a question or takes over 60 seconds is logged, and the Session's own Harness, model and level are asked next. If that fails too, the first line stays. The user sees no warning, in keeping with ADR 0139.

**Each ask is a one-shot through the user's own CLI, with no tools.** The daemon starts the Harness the way it starts a Session, through `ensemblr-claude`, `ensemblr-codex` or `ensemblr-pi`, so their credentials stay with them (ADR 0001, 0087, 0089). It runs in an empty folder under the daemon's data directory with `gate_tool_calls` on and `setting_sources` left at `None` (ADR 0104), and never turns on a Harness's plan mode. Every tool call is asked of `ensemblr_policy::gate` as a Read only, AFK leaf (ADR 0121) and then refused whatever the gate says, so nothing runs and the model only writes text. The process stops after its one turn.

**The user's title instructions are preferences inside the prompt.** They are trimmed, cut to 500 characters, and placed after the prompt's own rules in a `<preferences>` block that says to follow them where they don't conflict with the rules. They never replace the rules, which keep the title to one short line. Empty instructions leave the prompt as it was.

## Considered options

- **Claude Code's own `generate_session_title` request, as Concierge does (ADR 0028).** It runs on the Session's process, so it needs Claude Code to be the Session's Harness, and Codex and Pi have no such request. It can't run on a model the user picks.
- **A Harness's own no-tools flag.** Claude Code and Pi have one and Codex's app-server doesn't, and adding one to `SpawnSettings` touches every driver. The gate already sees every call, so refusing there covers all three Harnesses at once.
- **Titles on the Session's own model by default.** It works with no setting, but spends the Session's model, often the most expensive one, on a few words. A Session whose Harness is the fake would also play its script again, which the benchmark would measure.
- **Refusing title instructions over 500 characters when they are saved.** That needs a new diagnostic code, so a new protocol version, for a limit the Settings field already shows. The daemon cuts them where it uses them instead.

## Consequences

- `ensemblr-core`'s `text_generation` holds the default, the prompt and the answer's cleanup; `ensemblr-daemon`'s `sessions/titles.rs` holds the ask and its fallback, each with tests on the fake Harness.
- Each title is a short extra run of the user's Harness and counts against their account. On Claude Code it also leaves a session in Claude Code's history for the daemon's text-generation folder.
- Concierge keeps titling Tasks through Claude Code's request (ADR 0028). Moving it onto this setting would replace that request with a separate process inside the Task's sandbox, which is a change of its own.
- Ensemblr has no way to regenerate a title yet. One would ask the same way.
