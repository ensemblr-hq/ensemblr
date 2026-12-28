# A recorded Move keeps its unfinished local work

Applies to Ensemblr. Amends [ADR 0194](0194-a-move-commits-when-the-source-archives-its-copy.md). PS-505.

ADR 0194 §5.4 makes Commit roll forward. A daemon stopped right after
recording an arrival lost the old archive's place and never copied the files or
started setup.

## Decision

The record's transaction also writes what is left into the arrival ledger's
`created` JSON, with no schema change. Commit and daemon start finish it:

1. Copy the files to copy and remove the old archive, both best effort.
2. Keep setup pending after step 1 ends and start it through the same single-run
   guard used by ordinary opens. Its pending Move ID follows it to settlement.
3. Settle that arrival only when setup has a durable result: no command, a
   matching successful mark, a definitive nonzero exit, or success. Success
   saves its mark and removes only that arrival's pending finish in one
   transaction, after checking the completion still belongs to the live arrival.

A stop, signal, failed launch, unavailable inputs or failed transaction leaves
setup pending. Every next start or Commit retries an interrupted attempt,
however often it was interrupted. After settlement, neither retries it; an
ordinary reopen can retry a failed setup. The latest Arrived event identifies
which arrival may start setup, independently of journal update times.

An arrival the Workspace has left since has nothing left to do.

## Consequences

An interrupted setup script runs again and may repeat effects it made before
its mark was saved. Copying only adds what is missing, so a repeat is safe.
Concierge has no Move ledger.
