# A new Task starts with the Access level and Approval mode the user last chose

Every new Task started at Full access and Ask. The Linux UI hardcoded Ask, `concierge-client` hardcoded Full access, and the CLI did both unless given `--access` or `--auto`. A user who works in Home access and Auto had to switch both back on every Task they started. The user asked for a new Chat to inherit the Access level and Approval mode of the one before.

## Decision

**The daemon remembers the last choice.** When a client's `SetAccessLevel` or `SetApprovalMode` succeeds, the daemon remembers that level or mode for this Machine. A request the Task refuses, such as a lower level on a machine without a sandbox, changes nothing. A Task started with explicit values, an Automation's Run and the daemon's own changes don't touch the remembered values either: they come only from the user switching a Task.

**`CreateTask` can leave both out.** `access` and `approval_mode` are optional. A request that names a value gets that value. One that leaves it out gets the remembered one, or Full access and Ask when nothing is remembered, the same defaults as before. The Linux UI's New Chat, New Cowork task, a Project's new Task and the Quick panel's Chat all leave both out, through `Client::create_task_with_defaults`. `concierge chat` leaves out what its flags don't name; `--ask` joins `--auto` so a user can still ask for Ask explicitly.

**They live in the store's meta table.** Two keys, `new_task_access` and `new_task_approval_mode`, hold them as words. They are a preference of this Machine, not history: they aren't events, they never sync, and rebuilding the projections leaves them alone. They survive a daemon restart because the store does. A value a later version wrote that this one can't read counts as nothing remembered.

**A remembered level is never widened.** If the remembered level needs a sandbox this machine can't provide, `CreateTask` fails with `SandboxUnavailable`, exactly as it would for that level named outright. The client sees why and can name a level instead. Quietly starting at Full access would give Claude more than the user last chose.

**The warm spare still serves only Full access.** ADR 0023's spare is a `claude` started for a plain Chat at Full access. A Chat that starts at a remembered lower level isn't plain, so it starts its own `claude`, as a Cowork task does. The Approval mode doesn't matter to the spare: every `claude` starts with Claude Code's default permission mode and the daemon decides each request by the Task's mode, so a Chat in Auto takes a spare started for Ask.

Update (ADR 0036): the Approval mode matters to the spare now. Every `claude`'s system prompt names the Task's mode, so the spare is started for the remembered mode and replaced when that changes.

## Considered options

- **Remembering in the UI, in `main-window.json`.** That file keeps the Main window's layout. The Approval mode and Access level change what a Task may do, and the CLI and the Mac app would each need their own copy of the same rule. Behaviour both UIs need belongs in the daemon (ADR 0002, 0003).
- **Recording the choice in the log.** The log is history and syncs between Machines (ADR 0011). A default for this Machine's next Task is neither, and another Machine may have no sandbox for the level.
- **Inheriting from the Task open at the time.** The UI would have to say which Task that was, and a Chat started from the Quick panel has none. The last change the user made is simpler to explain.
- **Falling back to Full access when the remembered level can't be sandboxed.** That widens access without the user asking.

## Consequences

- `PROTOCOL_VERSION` is 9: `CreateTask`'s `access` and `approval_mode` are optional.
- `Client::create_task_holding` takes both as `Option`; `create_task_at` and the older calls still send explicit values.
- The Linux UI no longer has a constant for a new Task's Approval mode.
- `concierge chat` without `--access` starts at the remembered level, which on a machine without a sandbox can now fail where it used to start at Full access.
- The Mac app (phase 15) gets the same defaults by leaving both values out.

Update (ADR 0063): The Mac app is this same GPUI app, so what this ADR left for the Mac app needs no work of its own.
