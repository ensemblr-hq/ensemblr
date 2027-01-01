# One timeline for both apps, set by each app's preset

Amended by ADR 0327: what an opened sub-agent card shows sits in its frame, a failed one shows the failure row, and both apps say a failure in the same sentence.

Concierge draws its Task history in `concierge-app`'s `task_view`, and Ensemblr draws its chat timeline in `ensemblr-app`'s `ui/chat/timeline/row/`. The two grew apart:
- A finished tool call carries a check in one and no mark in the other.
- The gaps between entries differ.
- Approvals sit in the history in one app and in the composer's place in the other.
- A settled turn folds its work in Concierge and stays open in Ensemblr.

ADR 0129 put both apps on one component set. The owner wants the chat timeline to be part of that set too, with the same entries, the same states, the same spacing, the same way a turn settles and the same treatment of the final answer.

The apps still do different work. Concierge does everyday work for people who don't write code, so its tool calls read in plain words and its answers read like documents. Ensemblr does coding work, so its tool calls show the command, the path and the line range, and its answers lean on code and diffs.

## Decision

**One timeline, in `ensemblr-ui`.** The `timeline` module in `crates/ensemblr-ui` holds a plain view-model and the components that draw it:
- **The entries:** prompt, answer, thinking, tool call, sub-agent, task list, approval and question cards, their resolved lines, changes, checkpoint, notice, failure, and loading.
- **A tool call's kinds:** read, write, edit, search, shell, web, MCP, sub-agent and other.
- **Its states:** running, done, failed, waiting for approval and stopped.

The components lay out the column, its spacing and the settled turn's single work line. They also draw the final answer with its Copy actions, and they open a result in one click. The module depends on no crate of either app: neither `concierge-*` nor Ensemblr's own (ADR 0102).

**Each app maps its own events into the view-model.**
- Concierge maps its daemon's Task history.
- Ensemblr maps its Session's entries.

The components take actions as callbacks the app supplies (open, copy, branch, restore, recover, answer, allow) and never call a client. Words that name a Harness come from the app as text. The Markdown plugin `markdown::Claude` becomes `markdown::Answer`.

**What differs between the apps is a preset, never a fork.** Each app passes a `Preset` whose fields set wording and density. No field changes a layout rule. Concierge's preset and Ensemblr's preset differ in these fields:

| Field | Concierge | Ensemblr |
| --- | --- | --- |
| `tool_line` | Plain sentences ("Read march.pdf", "Searched Gmail for invoices") | The verb, then the target in mono ("Bash cargo test -p core") |
| `target` | The Folder-relative name, with the full path in the tooltip | The workspace-relative path and its line range |
| `input_shown` | Behind Details when the line opens | Up front: a shell call's command is its target |
| `edit_counts` | Off | +/− at the line's end |
| `rich_results` | None | Diffs and test results |
| `changes` | The turn's Outputs as file tiles | A diff summary |
| `durations` | On hover and on the working row | On every line |

Every other part of the timeline is the same in both apps. A new difference between them gets a new preset field and a row in this table.

**Concierge moves first.** Concierge's Task history and its Quick panel draw through the shared timeline now. Ensemblr keeps its own rows until climb 4, which moves it onto the module without redesigning it. That is why the view-model already carries what only Ensemblr uses for now: diffs, test results and checkpoints.

## Considered options

- **Keep two timelines and align their tokens.** The tokens are already shared (ADR 0129). Two copies of the rows still drift apart one fix at a time, as they did before this decision.
- **Make one timeline that looks identical in both apps.** Concierge's users would read shell commands and JSON. Ensemblr's users would lose the paths and counts they scan for.
- **Fork the components per app.** That is two timelines again, kept in one crate.

## Consequences

- A timeline fix or a new entry kind lands once and reaches both apps, once Ensemblr has moved.
- Concierge's history changes look:
  - A finished call carries no mark.
  - Runs of one-line entries stack flush.
  - Prompts get 24 px above them.
- Ensemblr changes nothing until climb 4. Then its answers move from 14/20 to the shared reading step, 15/24.
- `docs/timeline.md` is the spec: every entry, state, spacing rule and preset field.
