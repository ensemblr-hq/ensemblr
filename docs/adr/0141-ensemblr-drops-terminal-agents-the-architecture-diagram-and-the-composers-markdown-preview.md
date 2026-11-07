# Ensemblr drops Terminal agents, the architecture diagram and the composer's Markdown preview

Partly supersedes ADR 0110: its "What 0.2 called a harness is a Terminal agent" section no longer holds. The rest of ADR 0110 stands.

On 2026-11-07 the owner asked for three features to go entirely. Each was half there and cost more to keep than it gave:

- **Terminal agents** (`app.experimental.tuiHarnesses`): Claude Code, Codex or Vibe running as their own TUI in a dock terminal. With the setting on there was still no obvious way to start one, and the three Harnesses already run as Sessions in chat tabs with the gate, Plan Mode and the timeline. A TUI in the dock had none of those.
- **The architecture diagram** (`app.experimental.architectureDiagram`): its two control tools existed as table rows only and answered `internal` (ASSUMPTIONS, phase 12 Q12). Its format was never designed.
- **The composer's Markdown preview**: the Preview toggle under the field and its Toggle Markdown Preview command. Sent messages already render as Markdown in the timeline.

## Decision

All three are removed everywhere: the settings rows and keys, the commands, menu items and shortcuts, the dock's agent tabs and picker, the control tools `launchHarness`, `getArchitectureDiagram` and `updateArchitectureDiagram` with their playbooks, the wire types (protocol version 12), the CLI's `terminal start --agent`, and their tests, scenes and docs. Without the two flags the control layer has no feature switches left, so `Features`, the `ENSEMBLR_CONTROL_TUI_HARNESSES` and `ENSEMBLR_CONTROL_ARCHITECTURE` variables, and the per-call settings read that fed them go too. A Workspace terminal is now always an interactive shell, and it keeps its terminal origin.

Old state still loads. `config.json` may keep either removed key: `spec::RETIRED` lists them, so they load with no diagnostic, and nothing reads them. A Terminal agent row an older daemon kept in the `terminals` table is forgotten at the next start, with its saved scrollback.

The review's preview tabs, where a file or a diff opens from the Changes panel, are a different feature and stay.

## Consequences

- The conformance fixture of 0.2's tools loses the three removed tools; Ensemblr no longer matches 0.2 there.
- `config.schema.json` no longer lists the two keys, so an editor validating an old file against it flags them, though the app loads the file cleanly.
