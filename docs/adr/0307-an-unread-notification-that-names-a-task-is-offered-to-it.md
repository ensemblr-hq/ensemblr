# An unread notification that names a Task is offered to it

Applies to Ensemblr. Amends [ADR 0252](0252-undelivered-concierge-messages-become-persisted-notifications.md). PS-503.

A message Concierge didn't confirm became an unread notification that didn't say whom it was for. When Concierge came back, the Task never got it, and the user had to carry it over by hand. ADR 0252 rejected a retry because the user could get the same request in two places.

## Decision

**A message has one id for life.** Ensemblr makes it, and it is the id in the mailbox, of the notification and of every later offer. Concierge starts no second turn for an id it has seen, and acknowledges it again.

**A notification keeps the Task it was meant for** when Ensemblr knows it, unless Concierge refused the message.

**Concierge's next poll is offered the unread notifications that name a Task**, oldest first and at most eight, as messages only that Task may take. Ensemblr keeps no record of an offer: it offers the row at every poll until Concierge acknowledges it, the user opens it or Concierge refuses it. Once taken, the notification clears in every window, together with its Workspace's needs-you mark. A refused one stays unread and is never offered again. A notification that names no Task behaves as before.

**A late acknowledgement clears the notification.** Both the sender giving up and every acknowledgement run under the notifications lock. So an acknowledgement that arrives as the wait runs out is either taken by the sender, which then saves nothing, or finds the saved row.

## Considered options

- **A queue or a retry loop of its own.** The unread row already holds the message and survives a restart, and the poll already runs.
- **Keep the row after Concierge takes it, marked as delivered.** The user would see a message somebody else is already handling.
- **Offer a refused message to the Bridge Task.** It was written for one Task.

## Consequences

- An agent hears the same answers as before. A message reported as `notification` may still reach its Task a moment later.
- A notification the user opens while it is on its way to Concierge is not taken back.
- The notification's JSON gains `task`. No migration is needed: the previous release ignores it, and a row that release saved reads as one with no Task.
