# A Task's Harness can change until its first message

ADR 0087 fixed a Task's Harness when the Task was created, and only the Main window's new-Task screen offered a choice. Every other way to start a Task took the default from Settings: the sidebar, Ctrl+N, a Project's New Task, the Quick panel and a shared draft. Running one Task on Codex meant changing the default, starting the Task and changing the default back (THE-305). The daemon creates a Task before its first message, so the Task already exists while the user is still deciding what to write.

## Decision

**A Task's Harness can change until its conversation starts.** The conversation starts with the user's first message, or with a session its Harness started, whichever comes first. Neither program can resume the other's session, so from then on the Harness is fixed, as ADR 0087 says. Settings still decides which Harness a new Task starts on.

**`SetHarness` moves the Task, and the daemon refuses it once the conversation has started.** It is also refused while a message is on its way (a turn being prepared, a message held behind another Machine's turn, a turn running elsewhere), for a Harness this Machine doesn't have, and in a Task another Account started. `TaskInfo::can_change_harness` tells clients whether the daemon would take it.

**The change is one event, `harness_changed`, with the model and thinking level the Task starts on.** Each Harness offers its own models, so the Task gets what a new Task on that Harness would: the defaults from Settings on Claude Code, Codex's own default on Codex. A Collaborator's copy follows the Harness but starts on the Harness's defaults, because its model is its own (ADR 0086). The history shows no line for the change, since nothing has been said in the Task yet.

**The fold decides, so every Machine agrees.** The store marks a Task's conversation as started when it folds a message from the user or a `session_started`, and ignores a `harness_changed` that comes after either in log order. When one Machine switches the Harness while another sends the first message, the log's order settles it the same way on both, and a message that arrives late rebuilds the Task like any late event (ADR 0073). Only the Account that started the Task may write the event, as with its Folders.

**Switching stops what the old Harness started.** The warm `claude` a plain Chat took (ADR 0023) stops, and the composer is offered the new Harness's models. The first message starts the new Harness as usual.

**The composer offers the choice.** A new Task's composer shows its Harness next to the model picker while the Task can change it and more than one Harness is installed. The Quick panel creates its Chat together with the first question, so it shows the choice in its box until that question goes out. The new-Task screen's "Runs on" picker is gone, because every Task now gets the choice in its own composer. The CLI's `chat` creates a Task and sends its message in one go, so `--harness` remains its only way to choose.

## Considered options

- **Refusing in the daemon only, and folding every change.** Two Machines could cross: one sends the first message on Claude Code while the other moves the Task to Codex. Every Machine would then try to resume a Claude Code session with Codex and fail each turn.
- **Creating the Task with its first message.** Drafts, Attachments copied into the Scratch, the warm spare and Folders all need the Task to exist before anything is sent.
- **Recreating the Task on the other Harness.** It would get a new id and lose its place in the sidebar, its draft and its Collaborators.
- **Keeping the picker on the new-Task screen as well.** Two places would make the same choice, and one of them would apply only to Tasks started from that screen.

## Consequences

- ADR 0087's "the Harness never changes after" now means after the first message.
- A switch that sorts after the first message in the log changes nothing anywhere, including on the Machine that wrote it, which then shows the Task back on the Harness the first message used.
- One crossing still goes wrong. Machine B moves the Task to Codex, and Machine A, before it hears of that, sends the first message on Claude Code, but B's change sorts first. The Task ends up on Codex with a Claude Code session behind it, and its next turn fails and says the thread can't be resumed, as ADR 0087 has a Codex Task do. It takes two Machines of one Account acting on an empty Task within one sync delay of each other.
- The store's schema adds `tasks.conversation_started` and the fold version goes to 16, so existing databases rebuild their projections once. The daemon and its clients move to protocol version 32.

Update (ADR 0097): a new Task stays in the This Machine only stream until its first message, so no other Machine sees an empty Task and the crossing above can't happen. The Account that message moves it to can be switched until then, the way the Harness can.
