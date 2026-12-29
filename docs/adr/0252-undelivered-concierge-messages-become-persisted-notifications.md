# Undelivered Concierge messages become persisted notifications

Amends ADR 0112 and ADR 0124 for Ensemblr. Phase 31, PS-424.

> Amended by ADR 0307: a notification that names a Task is offered to it at Concierge's next poll, and a late acknowledgement clears it. The retry rejected below and the last sentence no longer hold.

An Ensemblr Session can need the user when Concierge is absent, has no Bridge Task selected, or cannot acknowledge a message. Refusing that message loses the request on a headless Environment.

## Decision

`messageConcierge` first tries the existing Ensemblr Bridge. A delivered acknowledgement answers with `status: "delivered"` and `delivered: "concierge"`, without creating a notification. `Refused::NotListening` and either failed outcome (a negative acknowledgement or the acknowledgement wait expiring) instead persist the message as an unread notification and answer with `status: "delivered"` and `delivered: "notification"`. `Refused::Full` remains `denied-rate`.

The daemon owns the notification. It stores it in the Environment's machine-local database before reporting success, publishes it to connected apps and replays unread notifications to later connections, including after a daemon restart. Opening a notification clears it for every app. The sender's Workspace has a needs-you mark while any unread notification remains. Merely viewing the Workspace does not acknowledge the notification.

The existing senders, arguments (including `reason`), payload bounds and guardrails remain: agent Sessions and terminal Origins may call the op, at most ten messages per Session and three per minute. The absence of Concierge no longer bypasses those guardrails. The automation Origin gains no access to this op.

## Earlier decisions

ADR 0112's and ADR 0124's rule that nobody listening produces `not-found` and retains nothing is superseded. Their Bridge token, polling, acknowledgement, mailbox capacity and selected Task rules otherwise remain. The fallback creates no Concierge Task and adds no dependency on a `concierge-*` crate.

## Considered options

- Keep refusing messages with no Concierge: an unattended Orchestrator cannot reach the user through Ensemblr alone.
- Keep notifications only in app memory: nothing survives a closed app or daemon restart.
- Retry Concierge after falling back: the user could receive the same request in two places. The fallback terminates this delivery attempt.

## Consequences

The Control answer adds `delivered: "concierge" | "notification"` beside `status`. The internal protocol adds notification data, unread replay and live updates, and an opening acknowledgement request; the client folds unread state. The Workspace activity model gains an unread-message needs-you cause. These wire additions share the phase's protocol version bump; this ADR does not change `PROTOCOL_VERSION` separately.

An append-only machine-local migration creates `concierge_notifications` (schema version 23). Historical `LOCAL_V15` already removes sync tables and remains unchanged. A snapshot, whether a subscription's replay or a live update, carries the newest 200 unread notifications. Older unread rows stay stored, keep their Workspaces' needs-you marks and join the snapshot as newer ones are opened, so the inbox can never outgrow the socket's frame. Notifications remain until explicitly opened; a timeout or closing a window does not dismiss them. A failed store write fails the call instead of claiming delivery. Late Bridge acknowledgements cannot retract a notification already persisted after the wait expired.
