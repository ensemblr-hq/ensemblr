# A Task keeps only the Ensemblr links it can use, and says which it can't

Amends ADR 0186.

A Task's token for Ensemblr is minted when its Harness starts, for the Projects the Task and its Concierge Project link (ADR 0180). The token could be wrong afterwards in three ways. Another Machine could move the Task out of its Project while the Harness was idle, and the old token was renewed until the next message. Ensemblr could refuse or not answer the request, which left a Harness without the tools for good while its prompt still offered them. Ensemblr could also leave out links it didn't know without saying so.

## Decision

**A move narrows at once, idle or not.** A move another Machine made counts like a change of links or Connectors. The Task is read again even while nothing works, and leaving a Project stops the Harness, which releases its token. When the Task can't be read just then, the Harness still stops and the Task leaves the Project in memory, so no Harness starts with that Project's links.

**A failed request is asked again at the next turn.** A refusal, a timeout or a token that reaches none of the Projects marks the start, and an idle Harness so marked starts again before the next message. Ensemblr not running marks nothing, because the watch on its link already covers that. A Task with its Connector Off or with no links asks nothing.

**The prompt offers what the token reaches and names what it doesn't.** Tools are promised only for the Projects in the token, identified as ADR 0262 says, by id and then by origin. The other links are listed by name as out of reach, whether Ensemblr lacks them, refused or wasn't there.

**A doubly linked Project says so.** One chip reads **Task and Project** and has a button that removes the Task's own link. After that the Project's link stays, and the chip shows only it.

## Consequences

- A Task that links only Projects Ensemblr doesn't know starts its Harness again every turn until the link goes.
- A message written while a turn runs reaches the Harness that runs it, without the tools. The turn after starts with a new request.
- Ensemblr's daemon and the Bridge's wire are unchanged, since the reply already named the Projects a token reaches.

## Considered options

- **Ask again inside the running turn.** A Harness takes its MCP servers only when it starts, so a new token needs a new start anyway.
- **Keep retrying on a timer.** It would restart an idle Harness with nobody waiting for it.
