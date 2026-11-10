# A sub-agent's tab is read-only until the user promotes it

A sub-agent's chat tab had the same composer as any chat, so the user could write into a conversation its Orchestrator was sequencing. An Orchestrator's `send_follow_up` went into the sub-agent's queue and waited for its turn to end, so a correction reached a sub-agent only after it had finished the work the correction was about. Four Delegation settings (`allowCrossRuntimeDelegation`, `delegationInitiative`, `roleAssignments`, `claudeSubagentMode`) showed as "Not available yet" in Settings although the daemon read three of them. A tree could start 20 sub-agents in its lifetime, and the playbooks told agents to spend that budget sparingly. The owner asked for 0.2's read-only sub-agent tab, for follow-ups that skip the queue, for the Delegation settings to work, for a way to take a sub-agent over, for no cap on how many sub-agents an Orchestrator starts, and for Managers to use Leaves when their work calls for them.

## Decision

**A sub-agent's tab has no composer.** `SessionSummary.depth` carries where a Session sits in its tree (0 for an Orchestrator, a peer, a review or a chat the user opened; 1 for a Manager; 2 for a Leaf). At depth 1 or 2 the app draws a read-only strip in the composer's place with the model, the thinking level and the context gauge, as 0.2 does, and nothing that sends into the Session.

**The user can promote any sub-agent to an Orchestrator.** The strip's Promote button sends `Request::PromoteSession`. The daemon records `WorkspaceEvent::SessionPromoted`, which folds the Session's lineage to `Lineage::ROOT`: its parent no longer owns it, waits for it by default or resumes it, and stopping the parent no longer stops it. A token and a role playbook are fixed when a Harness starts, so a running Harness is told `Command::Retire`: its turn stops, its queue is held, and it lets go once the turn has ended. The daemon waits up to five seconds for that, then sets the summary's depth to 0, and the tab gets its composer. The next message starts the Harness again, with its history, as a root. Sub-agents the promoted Session had started stay its own.

**An Orchestrator's follow-up skips the queue.** `send_follow_up` sends with `SendHow::Steer`: a running turn takes it at once, and an idle Session starts a turn with it. It answers `delivered: "steered"`, `"started"`, or `"queued"` when the Harness can't take a steer now (Codex in some turns). With `wait`, it waits for the turn that took the message.

**The Delegation settings take effect.** Cross-Harness spawns and `list_models`' role tags already read their settings; the Settings pane now edits them, with a model picker per advisory role for `roleAssignments`. `delegationInitiative: on-request` adds a block to the per-turn preamble of a root that isn't AFK (`ensemblr_policy::brief::on_request_block`) asking it to do the work itself until the user asks it to delegate. The block is advisory, as 0.2's is: a spawn the user asked for and one the agent chose look the same to the gate.

**An Orchestrator starts as many sub-agents as the work needs.** `app.agentControl.spawnsPerTree` has no default any more: a tree has no lifetime cap unless config.json sets one, so 0.2's files keep their meaning. The depth bound and `spawnsPerMinute` (10) still stop a runaway tree, and `denied-rate` tells the agent to start the rest a minute later. The Orchestrator's playbook drops the spawn budget, and the Manager's tells it to start a Leaf for each piece of its part that can run beside the others and for each self-contained read whose detail it needs only the conclusion of.

## Considered options

- **Flip the composer on and keep the Harness running.** No restart, but the Harness would keep a Leaf's or a Manager's token and playbook: the spawn ops stay withheld from it, and it is told it reports to a parent that no longer owns it.
- **Promote without stopping the turn, and restart once it ends.** Less disruptive, but the actor drains its queue when a turn ends, so a message the user wrote meanwhile would start a turn in the old process before the restart. Stopping the turn matches what taking a conversation over means.
- **Drop the per-minute spawn rate too.** Nothing would then stop a looping agent from filling the machine with Harness processes; ten a minute delays a wide fan-out by a minute at most.
- **Refuse `send_follow_up` mid-turn instead of steering.** Simpler, but it leaves the Orchestrator polling, and 0.2's follow-up submits to a running conversation.

## Consequences

- An older Machine that syncs `SessionPromoted` ignores it and keeps the sub-agent, as it does `SessionReopened`.
- `retire` in `ensemblr-daemon`'s `sessions::edit` polls for the actor's end with a bound. A Harness that never ends a stopped turn keeps a sub-agent's token until it does.
- `ensemblr-daemon/src/control/ops/conversation/tests/delegation.rs` covers the steer and the promotion; `ensemblr-policy/tests/brief.rs` covers who gets the on-request block.
