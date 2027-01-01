# A Steer lets a finished pickup's Workspace go, and the log names what keeps one

Applies to Ensemblr. Amends [ADR 0283](0283-a-hand-over-starts-the-next-pickup-at-once-and-a-finished-pickups-workspace-is-archived.md) and [ADR 0285](0285-a-finished-pickup-checks-for-archive-before-its-next-interval.md).

ADR 0283 archives a pickup's Workspace once none of its issues is marked any more, unless one of its Sessions was sent a second message. That counted every message. A note the user sent to a triage Session while it worked kept the Workspace for good, even when the Session took the note in, answered and moved all its issues on (PS-536). Three of 21 triage Workspaces on one Machine stayed for that reason. Two more stayed and nobody could say why, because the daemon didn't log which guard had kept them.

## Decision

**Only a message that starts another turn keeps the Workspace.** A Steer joins the turn that runs, and the answer that ends that turn covers it. So a steered Session gets the archive check of ADR 0285 and its Workspace goes as it would have without the message. That holds for its sub-agents too, whoever steered them. These still keep the Workspace: a message sent after the answer, a queued one sent as its own turn, and a follow-up to a sub-agent that had finished.

**A Steer that nothing answered keeps the Workspace.** A Session that was steered has to end with an answer, a sub-agent's included. One that was stopped, failed or ended on a tool call may never have read the message. The pickup's own Session has to end with an answer anyway, as ADR 0283 says, and a sub-agent nobody steered doesn't.

**The daemon log names the guard that keeps a Workspace.** Once the block's newest run says that none of a Workspace's issues is marked and the Workspace stays, the daemon writes one line with the Project, the Workspace, the block and the first guard that stopped the archive. It writes each guard of a Workspace once until the daemon restarts, so a pin that lasts for days is one line. A Workspace that is being archived or deleted already, by the user or by the daemon, isn't logged as kept.

The timeline already marks each prompt as a Steer or not, so nothing new is stored and older Sessions are judged by the same rule.

## Considered options

- Compare the turn each prompt belongs to: a Steer has the number of the turn it joined, so this says the same as the mark with more work.
- Let a message after the answer go too, if the Session answered again: the user came back to a finished Session, and may still be reading it.
- Show the reason in the app: a row for every Workspace that stays is a screen of its own. The log is enough to find out what keeps them.
- Log at every tick: a pinned Workspace would fill the log with the same line every 30 seconds.

## Limits

- The log names the first guard it meets, and the cheap checks come first. A pinned Workspace with uncommitted files is logged as pinned, and the files are logged once the pin is gone.
- A Steer that reaches the Harness just as its turn ends can start a turn and still be marked as a Steer; the Codex driver does this on purpose, so that the message isn't lost. Its answer then lets the Workspace go. None of the 807 Steers stored on the Machine that was checked had started a turn.
- A Workspace open in a window stays until that window shows something else, on any Machine of the Fleet and also while the window is inactive, as before.
- Nothing is logged for a Workspace whose issues the block hasn't looked for since it stopped working, such as one a message kept from its archive check. The block's next regular run looks. Nothing is logged either while the Project has no automation on, or on a Machine that doesn't run its automations, since no tick looks at its Workspaces then.
