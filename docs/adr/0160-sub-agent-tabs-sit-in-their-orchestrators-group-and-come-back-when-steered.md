# Sub-agent tabs sit in their Orchestrator's group and come back when steered

The chat tab strip sorted every Session of a Workspace by its rank alone. A sub-agent's tab was as wide as any chat's, with its name, a chat bubble and a close button, and it landed wherever its rank put it. Two Orchestrators running side by side mixed their sub-agents in one row, and a user could close a sub-agent mid-turn from its tab. Once closed, a sub-agent stayed closed for its Orchestrator: `send_follow_up` answered not-found, and `focus_tab` told the agent to send a follow-up, which failed the same way. Nothing in the app showed who started whom. The owner asked for 0.2's compact sub-agent tabs, for a sub-agent's tab to close only once it stops working, for an Orchestrator to bring back a closed sub-agent, for the tabs to group by Orchestrator, and for 0.2's Agents panel.

## Decision

**A summary names its parent.** `SessionSummary.parent` carries `Lineage::parent` for a sub-agent (depth 1 or 2) and is `None` for a root, so the app can draw the tree without reading the log. Promotion clears it with the depth.

**Tabs sort as trees.** The strip lists each root by `(rank, id)`, then its sub-agents depth first, each parent's own by `(rank, id)`, then the draft tabs (`model::chat::sub_agent::in_trees`). A sub-agent whose parent is closed nests under its nearest open ancestor, so a Leaf stays in its Orchestrator's group after its Manager closes; with no ancestor open it stands alone. A hairline divides two groups where either has sub-agents, also when tabs in "N more" lie between them; plain chats sit together as before. A root's drag moves its group, because the group follows the root's rank; a sub-agent's tab neither drags nor takes a drop.

**A sub-agent's tab is its icon until it is open.** A Manager shows Lucide's bot and a Leaf its leaf, with the usual state mark in their place while it works, waits or failed. Its name shows in a tooltip and, once it is the open tab, beside the icon.

**A working sub-agent's tab can't be closed by the user.** While its state is Starting, Running or waiting on the user, its tab shows no close button, Close Tab skips it and its menu's Close is off. Idle or failed, it closes as any tab once it is open. Its icon alone carries no close button, so a click there always opens it. Its Orchestrator can still close it through `close_tab`.

**An Orchestrator brings a closed sub-agent back.** `send_follow_up` to a closed sub-agent the caller started reopens it (`SessionReopened`, as the user's Reopen does) before sending, and answers `reopened: true`. The permission checks run first, so a refused call reopens nothing. `focus_tab` on a closed sub-agent of the caller's own tree, a child or a grandchild, reopens it and brings it forward; the app opens the tab once the reopened summary arrives, which can be after the focus request. A closed root stays closed to agents; the user reopens it.

**The right panel has an Agents tab.** It lists the Workspace's open Sessions and its recently closed ones (the Closed tabs list's) in their trees, each with its kind, state, model, context and last line. A click opens a Session's tab, reopening a closed one first. `focus_panel` with `agents` shows it. With four tabs, a panel too narrow for every label shows the tabs behind as their icon and count, named in a tooltip, and the shown tab keeps its label.

## Considered options

- **Group by tree root, flat.** One level of nesting is simpler, but a Manager's Leaves would interleave with its siblings, and the Agents panel needs the parent anyway.
- **Let the user close a working sub-agent after a confirmation.** It keeps one close rule for every tab, but the Orchestrator owns the sub-agent and is usually waiting on it; closing it mid-turn leaves that wait to time out.
- **Put the Agents overview in the left sidebar under each Workspace.** Every Workspace row would grow with its agents, and the control layer's `focus_panel` already names `agents` as a right-panel tab.

## Consequences

- An older app reading a newer daemon ignores `parent`, and a newer app reading an older daemon gets `None` and shows flat tabs.
- A tab closed while its turn still runs reopens only after that turn ends: until then `send_follow_up` and `focus_tab` answer a conflict and tell the agent to wait.
- If the message fails after the reopen, the tab stays open and the agent gets the failure.
- `ensemblr-daemon`'s conversation and focus tests cover reopening; `model::chat::tabs` and `model::agents` test the order, the dividers, the close rule and the panel's rows.
