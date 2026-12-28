# A failed installed check recovers or retires the update

Applies to both apps. Amends [ADR 0220](0220-the-apps-update-themselves-through-a-shared-crate-and-ensemblr-0-2-updates-into-ensemblr.md).

An installed candidate could keep failing verification on every start. Startup
kept its marker, and rollback required that same candidate to verify. The
transaction could neither finish nor allow a newer release to be installed.

## Decision

**A permanent failure of the installed candidate starts recovery immediately.**
The owning daemon holds the instance and install locks, checks the recorded
identity again, and restores the backup only when the marker allows rollback
and the backup passes its identity, content and version checks. The failed
candidate is displaced, never launched. Its current stamp is checked again
before the exchange; its content need not pass the check that caused recovery.

**A transaction that cannot recover is retired.** A format-changing update
never restores the backup. A backup that fails verification or cannot report
its recorded version is never restored. The daemon clears the marker so a
newer release can be downloaded and installed. Retirement changes neither
copy and does not mark the release as successfully installed or rolled back.

**An inconclusive read keeps the transaction.** A temporary resource error,
an interrupted read, or another I/O failure that does not establish a missing
backup leaves the marker for the next start. A failure reading the installed
identity also keeps it. The daemon never treats that failure as permission to
restore an unchecked copy.

The existing exchange protocol still records rollback before swapping names.
A crash before the exchange leaves a candidate to recover again. A crash
after it leaves the verified original installed; the next start finishes
rollback history and clears the marker. History write failure keeps that
record for retry, as ADR 0220 already requires.

A failure before exchange leaves the candidate installed and the record in
place: the daemon reports the failure and serves, then retries on a later
start. This includes an unwritable marker, a refused exchange and an
inconclusive backup read. Retirement uses the same best-effort marker removal
as other inactive transactions. On macOS, both copies use
`MacError::rejects_candidate()` to distinguish rejection from an unreadable
signature.

Recording a probation attempt is the exception: if that write fails, startup
stops before opening stores or serving. Serving without a durable attempt
would leave the next start unable to recognise a crash in the same boot,
so a crash loop could keep starting the candidate without triggering rollback.
This is not a recovery failure; recovery of an attempt already recorded still
serves on errors before exchange as described above.

Once the verified original is back at the install path, startup returns a
relaunch even if writing history or clearing the marker fails. A full history
therefore leaves the original installed with `rolling_back` set; the next
start serves it and retries settlement. A crash after exchange but before
history has the same result. Once history and marker writes work again, the
failed version is recorded and the marker is cleared without another swap.
The failed-exec path uses the same rule and starts the verified original even
when rollback settlement fails.

## Considered options

- Keep retrying the failed check indefinitely. This blocks every newer update.
- Require the failed candidate's contents to verify before restoring the backup.
  This prevents recovery from the failure this decision addresses.
- Restore across a database-format change. The older daemon could lose access
  to data already written by the new version.

## Consequences

Both daemons use this recovery through `ensemblr-update`. The format guard,
backup checks, admission gate and update feeds stay as they are. A candidate
that fails before its own startup code runs still cannot recover itself.
