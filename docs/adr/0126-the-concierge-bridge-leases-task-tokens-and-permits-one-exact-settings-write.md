# The Concierge Bridge leases Task tokens and permits one exact settings write

> Amended by ADR 0180: Release-only discovery, control file v2, linked Projects, a read-only Ensemblr root and reports to the initiating Task.

ADR 0124 trusted Concierge's own confirmation before an app-settings write and made a Concierge Task token live until release or daemon restart. A stopped or disconnected Concierge process could therefore leave a token usable. Ensemblr also had no proof that the settings input it received was the input the user approved. The mailbox removed a batch as soon as it answered a long poll, so a lost response could lose messages without an acknowledgement.

## Decision

**A Concierge Task token has a renewable 120-second lease.** The Bridge calls `renewConciergeToken` while the Task's Harness process is live. Resolution, quota accounting and registry inspection ignore expired tokens. Release, expiry and replacement remove any approval held by that lease. Each mint gets an opaque lease identity, so an old token or approval cannot affect a replacement for the same Task.

**A settings write consumes one exact permit.** Ensemblr's policy returns `Confirm(AppSettings)` for a Concierge origin, as it does for every other origin. Before Concierge sends `updateAppSettings`, its daemon calls the Bridge-only `approveConciergeSettings` with the Concierge Task token and the exact input the user approved. Ensemblr parses that input through `updateAppSettings`'s normal strict argument parser, rejects every unknown or non-agent-writable setting and validates each non-null value before storing one permit for the token's lease for at most 120 seconds. The write path reuses the same side-effect-free validation. The matching call consumes the permit atomically. Missing, mismatched, replayed, expired and replaced-token permits return `denied-permission`. A mismatch leaves the permit available for its exact input. Ensemblr does not open a second UI confirmation.

**The Bridge token has five operations.** `mintConciergeToken`, `releaseConciergeToken`, `takeConciergeMessages`, `approveConciergeSettings` and `renewConciergeToken` are served only over `/invoke`, are absent from `tools/list`, and are refused to every other origin. Their token fields and approved settings input do not appear in process arguments, logs or `Debug` output.

**The mailbox retains a handed-over batch until acknowledgement.** A later poll redelivers the unacknowledged messages before taking newer pending messages. A partial acknowledgement removes only the named messages. The 16-message capacity counts pending and in-flight messages together. A message's acknowledgement timeout removes it from either state.

## Considered options

- **Keep process-lifetime tokens and rely on release.** A crash or partition could leave reach until Ensemblr restarts.
- **Trust a flag from Concierge on the settings call.** A caller holding the Task token could set the same flag, and the flag would not bind the user's answer to an exact parsed patch.
- **Consume a permit on any mismatch.** A reordered or unrelated call could erase the user's valid approval before its matching call arrives.
- **Remove messages from the mailbox when a poll answers.** A lost HTTP response would still lose the only copy before Concierge could acknowledge it.

## Consequences

- Concierge must renew each live Task token before 120 seconds pass and must mint again after a failed renewal.
- A settings approval can authorize only one identical parsed patch and cannot cross a token replacement.
- An unacknowledged batch can be delivered more than once. Concierge must treat message ids as the acknowledgement identity.
- The registry and mailbox clocks are daemon-local. A daemon restart still rotates every token and clears every permit and message.
