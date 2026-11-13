# The composer changes a Task's Harness only through the model picker

Partly supersedes ADR 0088 and ADR 0091.

ADR 0088 put a Harness button beside the composer's model picker while a Task could still change its Harness. ADR 0144 then gave the model picker a rail with every usable Harness, where picking another Harness's model moves the Task there before its first message. From then on the composer offered the same choice twice, and the user asked for the button to go.

## Decision

**The model picker is the composer's only way to change a Task's Harness.** The Harness button and its menu are gone. Before the first message the picker's rail lists every usable Harness, and picking one of their models moves the Task to that Harness and onto that model, as ADR 0144 says. After the first message the other Harnesses stay on the rail with their models listed but held, and the list says why.

**The model control always shows the Harness's mark.** ADR 0091 left the mark out while the Harness button beside it showed it. The control now reads "✳ Opus 5.5 · High" before and after the first message.

**The Quick panel keeps its Harness picker.** Its box has no model picker, so its own picker stays the way it chooses (ADR 0088).

## Considered options

- **Keeping the button only when the picker can't move the Task**, which happens when a Harness has never listed its models. The daemon lists Codex's and Pi's models when it starts (ADR 0094) and the warm spare lists Claude Code's, so a Harness with no list is one whose probe failed. The button would show only when something is broken, and a control that comes and goes is harder to learn than none.
- **Keeping the button as a mark alone.** It would still ask the question the picker's rail already asks.

## Consequences

- A Harness whose model list is empty can't be chosen from the composer. Settings still sets the Harness new Tasks start on, and the CLI's `chat --harness` still picks one.
- `TaskModel::set_harness` and `ComposerState::set_harness` are gone. The picker calls `TaskModel::move_to`, which sends the Harness, then the model and the level.
