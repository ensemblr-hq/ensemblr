# Ensemblr tells a Concierge Task how its orchestrators' turns end

Amends ADR 0124 and ADR 0256. PS-501.

Only agents wrote to Concierge, with `message_concierge`. A Task whose orchestrator finished, failed, was stopped or asked the user a question without calling it heard nothing, and had to poll or be told by the user.

## Decision

Ensemblr writes to a root's reply target (ADR 0256) by itself:

- When a turn of the root ends: finished, failed, or stopped. A finished turn carries the start of the root's last message, a failed one the failure and what the Harness said about it. A plan that waits for review is told as waiting, not as finished.
- When the running turn first waits for the user's answer or approval: waiting, and that the user answers in Ensemblr. Once a turn, and whether or not the tree wrote to the Task in that turn. The turn's end is still told, except a plan that waits for review when the Task already heard that the turn waits.

Nothing is sent about a turn's end when somebody in the root's tree called `message_concierge` for that Task in the turn, whether Concierge took it or it became a notification. That never holds back the message that the turn waits for the user, a plan that waits for review included. Nothing is sent while that Task waits for the turn with `wait_for_agents` or `wait: true`. A sub-agent's turns, and a root with no reply target, send nothing. A turn whose prompt never reached the Harness, and every end while the daemon stops, send nothing.

The message goes into the mailbox agents' messages use (ADR 0124), with `automatic` and `task_only` set, and Ensemblr drops its handle on it. No notification is saved for one Concierge doesn't take, because the Session's own state already shows it in Ensemblr. It spends none of the `message_concierge` budget. Concierge heads it "Message from Ensemblr", and its text says Ensemblr wrote it, so an older Concierge, which ignores `automatic`, still shows who wrote.

Who was told and who waits are read with the turn's end under the lock of the conversation registry, before the queue can start the next turn. A Task's waits are in that registry: a prompt's sender registers before the prompt is sent, and `wait_for_agents` registers each target. A wait leaves the registry under the same lock that says what it answers, so a turn that ends after a wait gave up is told as usual.

## Consequences

- A Task needn't poll its orchestrators. A message it gets while it works waits for its turn to end.
- An outcome is lost when Concierge is away, or when Ensemblr stops before Concierge takes it. Nothing is retried. The notes of who was told live in memory, and so does the open turn, so a restart sends nothing twice.
- A message can start a Task's turn, which can steer the root, which ends a turn and writes again. ADR 0256 already accepts that loop.
- A turn the user started by typing in Ensemblr sends its outcome too.
