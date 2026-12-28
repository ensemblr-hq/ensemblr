# A Concierge reply target survives an Ensemblr restart

Amends ADR 0256. PS-496.

## Decision

Ensemblr saves each root Session's Concierge reply target and the Task named in its last delivered brief in `local_settings`, under `concierge_reply/<session>`. No store migration or `user_version` change is needed. The previous release ignores these rows. Pending message claims remain in memory: a follow-up queued across a restart still goes out without a brief and changes no reply target.

The daemon restores targets before starting Session actors and prunes targets whose Sessions are gone. Deleting a Workspace clears its Sessions' saved targets in the deletion transaction and removes them from memory. Closing a tab preserves its target. A Move carries no target to another Machine's Concierge.

A review opened by a Concierge Task receives the start brief with its first Review prompt, through the same delivery claim as other starts. A review opened by a Session receives no Concierge brief. A delivered brief is remembered across restarts, so a follow-up from the same Task does not repeat it.

A dead control token explains that it has ended and that the tools return with the Task's next turn. Concierge also tells a running Task when failed Ensemblr calls and a changed connection together establish that Ensemblr restarted.

## Consequences

Root and sub-agent reports retain their Task after a restart. Reply targets remain machine-local and are never copied into Move packages. A failed write is logged while the in-memory target continues serving the current run. Tokens and queued claims still expire with the daemon run.
