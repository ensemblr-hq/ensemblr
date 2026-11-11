# Codex's skills are its slash commands

ADR 0087 left Codex without slash commands: its app-server listed none, so the composer offered none for a Codex Task, and ADR 0110 carried that into Ensemblr. A new chat with Codex said "This agent hasn't listed any slash commands", while a Claude Code chat in the same Workspace listed the user's skills. Codex 0.167's app-server lists the skills it would load (`skills/list`), from the repository, the user's `~/.codex/skills` and `~/.agents/skills`, plugins and its own system skills, and `turn/start` takes a `skill` input that loads one into the turn.

## Decision

**A Codex session's slash commands are its enabled skills.** `ensemblr-codex` asks `skills/list` for the session's directory once the handshake is done: the catalogue's probe asks too, so a draft lists them, and a session asks again after `skills/extraRoots/set`, so the app's own Skills are among them. Each name is listed once; where two roots hold the same name, the first Codex lists wins, which is the repository's. A command's description is the skill's short description, or its description when it has none.

**A message line that starts with `/<name>` of a listed skill loads that skill.** The turn, or the Steer, sends the text as written and adds a `skill` input naming the skill's `SKILL.md`, the way Codex's own TUI sends a `$<name>` mention. Any line counts, since the daemon may put its preamble before what the user typed. A name that isn't a listed skill stays plain text.

## Considered options

- **Codex's TUI commands, such as `/compact` and `/review`.** The app-server doesn't run them from a message's text. Each needs its own request (`thread/compact/start`, `review/start`) and its own handling in the daemon, so they wait for a decision of their own.
- **Leave the text alone and let the model find the skill.** Codex tells the model which skills exist, so it might load one when it reads `/<name>`, but nothing makes it. The `skill` input loads it every time.
- **Rewrite `/<name>` to `$<name>`.** Codex's TUI uses that spelling, but the history would then show something the user didn't type, and the `skill` input already does the work.

## Consequences

- Concierge's composer offers a Codex Task's skills too, since both apps run Codex through `ensemblr-codex`.
- Starting a Codex session costs one more request, `skills/list`, before the thread starts. A Codex that refuses it or doesn't answer still runs, with no commands.
- A draft in a Workspace that has never had a Codex Session lists the probe's skills, read in the home directory, so the repository's own appear once a Session there has started, as for Claude Code.
- ADR 0087's line that Codex offers no slash commands no longer holds.
