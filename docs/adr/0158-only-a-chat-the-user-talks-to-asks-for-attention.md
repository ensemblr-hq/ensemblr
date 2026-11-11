# Only a chat the user talks to asks for attention

The unread dot came from a Session's unread count alone. Every entry that arrived while the user looked elsewhere counted, so a Session showed the dot through its whole turn while it worked. Every sub-agent showed one too, and the user rarely opens a sub-agent's tab, because its Orchestrator reads its reports. The dot reached the chat tab, the Workspace's sidebar row and its Board card, and a sub-agent that finished, waited or failed also raised a desktop notification. The owner asked for Ensemblr to ask for their attention only when an agent asks them something, finishes its turn with a final answer, or fails, and only for an Orchestrator or a chat they started. Managers and Leaves should raise nothing.

## Decision

**Unread shows only on a depth-0 Session whose turn has ended.** `SessionSummary::shows_unread` in `ensemblr-protocol` is true for a Session at depth 0 with unread entries whose state is Idle, Failed, or waiting for the user (an approval, Questions, a plan review). It is false while a turn starts or runs, once the Session is closed, and always for a sub-agent. The chat tab's dot, its heavier name and its Finished mark read it. So does the daemon's fold of a Workspace's Activity, which the sidebar row, the Board card, the tray and the CLI show. The daemon still counts every entry, so a turn that ends unread shows the dot at once, and reading the tab clears it as before.

**A sub-agent counts toward its Workspace only as working or idle.** In the daemon's fold, a Manager or a Leaf whose turn is open is Working, including one waiting for an approval. Otherwise it is Idle. It never makes its Workspace need the user, fail or finish, and the tray's waiting count leaves it out. Its own tab keeps its working, needs-you and failed marks, since they describe that tab; it loses only the dot and the Finished check.

**Desktop notifications come only from depth-0 Sessions.** The app's notifier skips every Session at depth 1 or 2. A promoted sub-agent is at depth 0 (ADR 0157) and notifies from then on.

## Considered options

- **Hide sub-agents in the app only.** Fewer files change, but the sidebar, the Board, the tray and the CLI all read the daemon's fold, so a sub-agent would still set its Workspace's mark.
- **Keep a sub-agent's approval request as Needs you.** It does wait on the user, and its Orchestrator's `wait_for_agents` doesn't return for it. The owner asked for nothing from sub-agents, though, and under Approval required a Workspace with many sub-agents would ask over and over. It shows as Working instead, and its own tab still shows the request.
- **Leave sub-agents out of the fold entirely.** The Workspace would then read idle while a Leaf still runs after its Orchestrator ended its turn.

## Consequences

- A sub-agent stuck on an approval shows as working until the user opens its tab. Under Approval required that can hold up a tree with no signal; the Orchestrator's wait times out and laps instead of returning.
- `shows_unread` is the one rule. The tab strip (`ensemblr-app`'s `ui/chat/tabs.rs`), the daemon's `hub/activity.rs` and the notifier's `app/notify/sessions.rs` read it or the depth it checks. Tests sit beside each: `ensemblr-protocol`'s `session.rs`, `ensemblr-daemon`'s `hub/tests/summaries.rs` and `ensemblr-app`'s `app/notify/sessions.rs`.
