# The Bridge Task's Ensemblr Connector gates unsolicited messages

Amends ADR 0124.

## Decision

A message with no usable initiating or steering Task reaches the picked Bridge Task only when that Task's effective Ensemblr Connector is not Off. The check uses the same layers as its next Harness start: the Task, its Automation when applicable, its Project, then the defaults. A layer that does not name Ensemblr does not turn it on.

Off refuses the message with a reason, so Ensemblr keeps a notification. It leaves the Bridge Task picked. Turning the Connector on permits the next message without another pick. The Connector report includes `task_off` for the picker; changing its effective setting or moving the Task updates the report.

This gate does not require the sending Ensemblr Project to be linked. A message naming a usable initiating or steering Task still reaches that Task with its Connector Off. A notification marked `taskOnly` cannot fall back to the Bridge Task.

## Consequences

The picker explains why a picked Bridge Task receives no messages. Message routing and Harness launch share the Connector decision, so inherited choices cannot disagree. Refused notifications remain in Ensemblr and are not offered repeatedly to the same Off Task.
