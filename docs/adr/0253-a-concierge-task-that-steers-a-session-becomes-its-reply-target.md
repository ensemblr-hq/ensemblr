# A Concierge Task that steers a Session becomes its reply target

Amends ADR 0124 and ADR 0180 for Ensemblr. PS-425.

A Concierge Task can steer an Ensemblr orchestrator it did not start: it reads its status, sends follow-ups and merges its pull requests. That orchestrator's `message_concierge` named no Task, so Concierge handed the message to the Bridge Task, or with none picked refused it, and since ADR 0252 Ensemblr turned it into an unread notification. The Task doing the steering never heard back.

## Decision

A `send_follow_up` from a Concierge Task token records that Task as the reply target of the target's Session tree, once the message is accepted. It goes in the map that already holds the Task that started a root (`Started`, keyed by the tree's root), and the last steering Task wins. Every `message_concierge` from the tree, sub-agents included, then names it.

When the Task differs from the one recorded for the root (none, or another Task id), the follow-up's prompt gets a steering brief in front, in the target's Harness spelling: the Task's title, that it is steering now, and to report back with `message_concierge`. The same Task again gets no brief. Session, terminal, Bridge and automation callers record nothing.

A Concierge origin may also resume a stopped root Session and reopen a closed one (lineage depth 0), in any Project its token links, which a Session caller does only for its own sub-agents. A follow-up from a Concierge origin to a stopped sub-agent stays refused. An accepted follow-up resets the target Session's lifetime `message_concierge` count, so a root steered round after round does not go quiet; the per-minute cap stays.

`start_review` from a Task that finds its open review with no recorded starter adopts it, recording the Task as for a follow-up, and answers as a reuse; a review recorded for another Task is still refused. A Task's `start_review` answer tells it to wait with `wait_for_agents`, steer with `send_follow_up` and merge only when the user asked.

## Considered options

- Let any read or merge claim the tree: a Task that only watches status would take the reply target from the Task doing the work, and the target would flap.
- An explicit `task` argument or an adopt op: more surface, and the Task still has to remember to call it.
- Concierge guessing the target from what its Tasks did: it duplicates what Ensemblr already knows, and Concierge cannot see a Session's tree.

## Consequences

The map stays in memory for the daemon's run, as before. A restart drops the target and the next follow-up from the Task restores it, with a fresh steering brief. The ledger's `message_concierge` rows are on disk, so the reset survives a restart. Until then messages fall back to the Bridge Task or a notification, as for any tree with no known Task. ADR 0180's paragraph that a Session tree reports back to the Task that started it now reads "started or last steered". `NO_TASK`, the Bridge Task's glossary entry and the guide say so.
