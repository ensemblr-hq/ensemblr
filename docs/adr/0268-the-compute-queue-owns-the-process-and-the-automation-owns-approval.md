# The Compute queue owns the process and the Automation owns approval

Status: accepted (2026-12-25). Applies to Ensemblr. Extends ADR 0203, 0250 and
0251.

A Workspace job has its environment when it enters the Compute queue. An
Automation run needs the Project's Secrets when a slot opens, and the user can
turn it off while it waits for either.

## Decision

A job brings a ready environment or work that prepares one. The queue owns the
slot from launch until the job's end is published. It starts the process, and
only the queue signals and reaps its group. A deferred job's preparation is
polled once the job has a slot, and a cancel drops it.

The Automation supplies the preparation and the action that revokes the run's
Control token. The queue runs that action once, at the first of these: a cancel
or the daemon's stop, the job's timeout before its first signal, the leader's
exit before the log drains, or a failed start. A cancel is marked before the
action runs, and the preparation holds that mark while it mints the token, so a
cancelled run is left with no live token.

The preparation checks the queued command against the current approval under
the Project's gate. It hands the held gate to the queue, which keeps it until
the process has its watcher, so a disable that takes the gate first prevents
the start. The queue starts the process under update admission, and a run still
preparing when an install begins is cancelled.

The approval rule is a method in `ensemblr-core`, used before and after a fetch
and at the start. A fetch records only new invalidations. Only enabling the
Automation again clears one.

## Considered options

Giving each caller a slot to fill would make both callers responsible for a
cancel that lands between the spawn and the registration. Revoking the token
when the job's end is published would leave it usable through the stop grace
and the log drain.

## Consequences

The queue settles a job without reading Automation state. A run waiting for
Secrets can be cancelled while a Project's removal holds its gate.
