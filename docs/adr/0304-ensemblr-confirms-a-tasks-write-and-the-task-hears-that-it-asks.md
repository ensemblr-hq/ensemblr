# Ensemblr confirms a Task's write, and the Task hears that it asks

Applies to both apps. Amends [ADR 0175](0175-a-workspaces-infisical-link-comes-from-its-projects-checkout-and-a-confirmation-ends-with-its-call.md) and [ADR 0124](0124-the-concierge-bridge-mints-a-token-per-concierge-task-and-takes-agents-messages-by-long-poll.md). PS-500.

At Approval required, a Concierge Task's `create_workspace` always failed, because a card needs a Workspace's window and the call names no Workspace yet. Its `start_conversation` and `send_follow_up` waited for the card with no deadline, so a Task's turn could stay open for good. Concierge said nothing while a card waited.

## Decision

**A Task's `create_workspace` asks in a dialog that names no Workspace.** The dialog names the Task, the Project and the new Workspace, and opens over the Main window whichever screen is in front, also with no Workspace. It is modal because the question belongs to no place in the window: a card drawn into the layout had nowhere to sit. It opens once no other dialog is up, takes nothing from a key pressed by accident, and closes by itself when the question is withdrawn. Any other call that names no Workspace is still refused, and Read only still refuses without a card. Concierge's own Approval mode does not stand in for Ensemblr's Permission mode.

**Every confirmation of a Task's own call ends before the server's deadline**, for blocking ops too. The bound is the one ADR 0175 gives a non-blocking op, so the user has one setting, and the same time to switch apps for every card of a Task. It covers the asking only: after an Allow, `wait: true` waits as long as before. Blocking calls from Ensemblr's own agents, including Sessions a Task started, still wait.

**A Task's card goes with its token.** When the lease is released, replaced or runs out, Ensemblr withdraws the card and refuses the call. An Allow that arrives at the same moment runs nothing. Renewing the token moves the moment the lease runs out.

**The Bridge's poll says which Tasks Ensemblr asks about.** Every answer of `Taken` gains `confirmingTasks`, the sorted ids of the Tasks whose own call has a card waiting. When that set changes, the open poll ends, or else the next one does, once. The field is a new result field, so an older side ignores or omits it. No title, token or card id crosses the Bridge, and nothing is stored.

## Considered options

- **Refuse `create_workspace` with a better message.** The Task still couldn't create one at Approval required.
- **A card under the title band.** It moves the whole window down and competes with whatever is on screen.
- **Ask in the window of a Workspace picked for the user.** The card would sit in a Workspace the call has nothing to do with.
- **Give blocking calls a deadline of their own.** That is a second setting for the same question.
- **Let Concierge answer the card.** Concierge's Approval mode would then decide Ensemblr's Permission mode, and this decision keeps the two apart.

## Consequences

- A user who is away sees the card go, and the Task is told that nobody answered. Nothing runs twice.
- Concierge learns of a card within one poll, and only while Ensemblr answers polls.
