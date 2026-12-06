# Workspace placeholder names come from Ensemblr 0.2's pool

ADR 0103 lets agents read Ensemblr 0.2's docs and schemas, never its
`apps/desktop/src/**`. Those docs name a few placeholder Workspace names
(`poulenc`, `gregson-williams`, `bach`) but not the pool they come from, so
this repository wrote its own list of 174 classical composers. The user asked
for 0.2's list instead and pointed at the file that holds it.

## Decision

**`COMPOSERS` in `ensemblr-core`'s `naming` module is 0.2's pool.** Its 195
surnames come from `apps/desktop/src/shared/workspace-name-pool.ts` at
`c4d816e`: classical, film and game composers, and the Greek and Cypriot
tradition. 0.2 wrote them in ASCII; here each is spelled the way the
composer writes it (ADR 0233), in the order of their slugs. A double surname
keeps its hyphen in the title: `Gregson-Williams`, on the branch
`<prefix>/gregson-williams`. How a placeholder is picked stays this
repository's own: a seed from the Workspace's id, then the next name nobody
has taken.

**The exception covers this one list.** It is a list of names, and 0.2 is
Apache-2.0 too, so carrying it over brings in no code and no new license. The
rest of 0.2's `src/` stays closed under ADR 0103, and a reviewer still treats
any other carry-over as the defect that ADR names.
