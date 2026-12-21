# Linked Ensemblr Projects follow the repository origin across Machines

Amends ADR 0180, following ADR 0189.

Ensemblr registers each clone with a Machine-local Project id. Concierge syncs
its links, so matching by id alone left a linked repository missing on another
Machine, offered it again, and minted a token for an id that Ensemblr did not know.

## Decision

A Linked Ensemblr Project resolves to this Machine's listed Project by equal id
first, then by equal normalised `origin` when both have one. The first matching
listed origin wins. Names never establish identity. Two locally listed clones
keep their separate ids and rows.

The Bridge supplies the origin through Ensemblr's existing normaliser, without
scheme, username, password or port. Concierge keeps it as an optional field in
its domain, protocol and event records. Missing origins remain valid. Event
format and migration versions stay unchanged. Older daemons ignore the field;
when they rewrite a link list, they lose it.

Before minting a Task token, Concierge resolves links against this Machine's
Ensemblr list and filters the answer by those resolved ids. A failed list falls
back to stored ids. This changes neither the token's scope rules nor the Bridge's
Machine boundary (ADRs 0112 and 0124).

The picker shows one chip per resolved id, leaves linked Projects out of offers,
and removes every link resolving to a Project when it is unchecked. Each list
change fills a surviving link's missing origin from its match, preserving the
stored id, name and any existing origin. Checking an already linked local clone
adds no link and leaves those stored identities intact. The daemon compares ids
when deciding whether a change narrows a running Task's reach, so adding a link
must retain every surviving id. This also keeps links readable on another Machine
with an older daemon. A legacy link heals when changed on a Machine that knows
its id; the daemon emits no sync event just to enrich a link.

## Limits

Legacy links without origins still match by id until healed. When Ensemblr is
closed, stored duplicate links remain separate chips. SSH host aliases and old
forge URLs after a rename do not match automatically. Folders are unchanged.

A Project's Outputs tab separately folds records that resolve to the same local
path. Created wins over Changed, and a remote holder is retained for a missing
mapped file. Unmapped files on different Machines remain distinct.
