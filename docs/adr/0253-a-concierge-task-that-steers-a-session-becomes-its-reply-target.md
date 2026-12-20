# A Concierge Task that steers a Session becomes its reply target

Amends ADR 0124 and ADR 0180 for Ensemblr. PS-425.

A Concierge Task can steer an Ensemblr orchestrator it did not start: it reads its status, sends follow-ups and merges its pull requests. That orchestrator's `message_concierge` named no Task, so Concierge handed the message to the Bridge Task, or with none picked refused it, and since ADR 0252 Ensemblr turned it into an unread notification. The Task doing the steering never heard back.

## Decision

A `send_follow_up` from a Concierge Task token to a tree's root records that Task as the reply target of the tree. It goes in the map that already holds the Task that started a root (`Started`, keyed by the tree's root), and the last steering Task wins. Every `message_concierge` from the tree, sub-agents included, then names it. A follow-up to a sub-agent is a plain message: it records nothing and carries no brief, since the root would never learn of it and a running sub-agent's tools are fixed when it starts. Deciding, recording and sending one follow-up happen under one steering lock in `Started`, released before any turn wait, so two Tasks steering one root cannot leave the root briefed for one and replying to the other. The record is written before the send and put back if the send fails, but only while it is still the sender's. A cancellation that drops the call after the record and before the send leaves the record in place: the next follow-up from that Task, or another, replaces it.

When the Task differs from the one recorded for the root (none, or another Task id), the follow-up's prompt gets a steering brief in front, in the target's Harness spelling: the Task's title, that it is steering now, to report back with `message_concierge`, and that sub-agents it starts from now on may write to it too. The same Task again gets no brief. Session, terminal, Bridge and automation callers record nothing.

A Concierge origin may also resume a stopped root Session and reopen a closed one, in any Project its token links, which a Session caller does only for its own sub-agents. A root is a Session at depth 0 with no parent: a peer or a review that a Session owns sits at depth 0 too, and stays that Session's. A follow-up from a Concierge origin to a stopped sub-agent stays refused. A Concierge follow-up names only a Session, so dispatch resolves that Session's Workspace for a caller with no Workspace of its own, and the Workspace's Permission mode and confirmation apply to it as to a Session's write. An accepted follow-up starts the target Session's lifetime `message_concierge` count over, so a root steered round after round does not go quiet. The reset is a marker row in the ledger that the lifetime count ignores everything before, while the per-minute cap still counts the last minute's rows. A Task and a root can steer each other without end, which the reset makes no worse: a Task could already steer a root forever, and the reset only restores the reply channel.

`start_review` from a Task that finds its open review with no recorded starter adopts it, recording the Task as for a follow-up, and answers as a reuse; a review recorded for another Task is still refused. The check and the record are one map operation, and a Task's review is opened and recorded under the steering lock, so another Task cannot adopt it half made. A Task's `start_review` answer, opened or adopted, tells it to wait with `wait_for_agents`, steer with `send_follow_up` and merge only when the user asked.

## Considered options

- Let any read or merge claim the tree: a Task that only watches status would take the reply target from the Task doing the work, and the target would flap.
- An explicit `task` argument or an adopt op: more surface, and the Task still has to remember to call it.
- Concierge guessing the target from what its Tasks did: it duplicates what Ensemblr already knows, and Concierge cannot see a Session's tree.

## Consequences

The map stays in memory for the daemon's run, as before. A restart drops the target and the next follow-up from the Task restores it, with a fresh steering brief. The ledger's `message_concierge` rows are on disk, so the reset survives a restart. Until then messages fall back to the Bridge Task or a notification, as for any tree with no known Task. ADR 0180's paragraph that a Session tree reports back to the Task that started it now reads "started or last steered". `NO_TASK`, the Bridge Task's glossary entry and the guide say so.
