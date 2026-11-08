# Ensemblr drops Terminal agents, the architecture diagram, the composer's Markdown preview, the system title bar and Plan usage

Partly supersedes ADR 0110: its "What 0.2 called a harness is a Terminal agent" section no longer holds. The rest of ADR 0110 stands.

On 2026-11-07 the owner asked for three features to go entirely, later that day for a fourth, and then for a fifth. Each was half there and cost more to keep than it gave:

- **Terminal agents** (`app.experimental.tuiHarnesses`): Claude Code, Codex or Vibe running as their own TUI in a dock terminal. With the setting on there was still no obvious way to start one, and the three Harnesses already run as Sessions in chat tabs with the gate, Plan Mode and the timeline. A TUI in the dock had none of those.
- **The architecture diagram** (`app.experimental.architectureDiagram`): its two control tools existed as table rows only and answered `internal` (ASSUMPTIONS, phase 12 Q12). Its format was never designed.
- **The composer's Markdown preview**: the Preview toggle under the field and its Toggle Markdown Preview command. Sent messages already render as Markdown in the timeline.
- **Plan usage in the context gauge's popover**: under the context window, a "Plan usage" heading, a row for each rate-limit window the Harness reported, named by its raw key (`five_hour`) with a dash where it gave no percent, and the Session's cost so far. A raw key and a cost total don't belong next to the context window, and nothing else read them.
- **The system title bar** (`app.appearance.titleBar`): Settings › Appearance had a Window section on Linux that chose between Ensemblr's frame and the system's. Nothing read the choice; it was marked "No effect yet" and promised to take effect after a relaunch. Ensemblr ships only its own frame, which looks the same on every desktop.

## Decision

All four are removed everywhere: the settings rows and keys, the commands, menu items and shortcuts, the dock's agent tabs and picker, the control tools `launchHarness`, `getArchitectureDiagram` and `updateArchitectureDiagram` with their playbooks, the wire types (protocol version 12), the CLI's `terminal start --agent`, and their tests, scenes and docs. Without the two flags the control layer has no feature switches left, so `Features`, the `ENSEMBLR_CONTROL_TUI_HARNESSES` and `ENSEMBLR_CONTROL_ARCHITECTURE` variables, and the per-call settings read that fed them go too. A Workspace terminal is now always an interactive shell, and it keeps its terminal origin. The Window section goes with its setting; the Main window always asks for client-side decorations on Linux and the inset title bar on macOS. The shared `window_frame` in `ensemblr-ui` still handles a window the compositor decorates, for Concierge and for a desktop that refuses client-side decorations, but Ensemblr no longer offers a way to ask for one.

Old state still loads. `config.json` may keep any of the three removed keys: `spec::RETIRED` lists them, so they load with no diagnostic, and nothing reads them. A Terminal agent row an older daemon kept in the `terminals` table is forgotten at the next start, with its saved scrollback.

Plan usage goes with its plumbing: `SessionSummary`'s `plan` and `cost_micros`, the protocol's `PlanUsage` and `PlanWindow`, and the daemon's folding of rate-limit windows and running cost totals. The popover keeps the context window's count, bar and share used. A rate-limit report still says when a rate-limited turn may try again. The protocol stays at version 14, which hasn't shipped. A summary from a daemon that still sends the two fields loads, and the fields are ignored.

The review's preview tabs, where a file or a diff opens from the Changes panel, are a different feature and stay.

## Consequences

- The conformance fixture of 0.2's tools loses the three removed tools; Ensemblr no longer matches 0.2 there.
- `config.schema.json` no longer lists the three keys, so an editor validating an old file against it flags them, though the app loads the file cleanly.
