# A control call is judged once, from one look at the records

Applies to Ensemblr. Amends ADR 0122, which had the daemon's dispatcher check the scope after the decision function. ADR 0111's axes, ADR 0121's gate and ADR 0251's scope are unchanged. Whether a caller may make a call was answered by one pure function, several daemon functions around it and some of the handlers. Each read the records for itself, and their order was the rule. A Manager's reach was checked by whichever handler remembered to, after the user had already been asked to approve the call.

## Decision

**The daemon looks once and `ensemblr-control` decides.** `look` reads the caller, the Workspace the call acts in and everything the call names, under one records lock, into a plain `Seen`. Live modes come from the running Sessions, read just before. `policy::decide` answers from that, the token's Origin and the arguments. The dispatcher adds no scope check of its own.

**Refusals come in three layers:**

1. The op isn't this caller's. An automation run hears `denied-permission`, everyone else `denied-scope`. The server asks this before it parses arguments.
2. What the call names isn't this caller's: a spawn option, a Project, a Workspace, a Session. Always `denied-scope`.
3. Not now: Plan Mode, AFK, then the Permission mode.

A lasting refusal is told before a passing one, so an agent doesn't wait for a mode to change only to be refused for good. A Concierge Task that names an unlinked Project no longer learns that Project's Permission mode.

**Every op says what it names.** `OpArgs::names` lists the Workspace, Project and Sessions in a call and whether it looks at those Sessions, steers them or waits on them. Its match has no catch-all arm, so a new op doesn't compile until it answers.

**Reach is asked again after a confirmation.** An approval can take minutes, and in that time a sub-agent can be promoted or its Workspace can go. The daemon looks again and asks layer 2. It doesn't ask layer 3 again, because approving this exact call is the user's latest word and outranks a mode set before it.

**Handlers keep what depends on the target's state.** They answer `not-found` for an id that names nothing or a Session that closed since the look, and decide whether a closed or stopped one may resume. Terminals, jobs and worktrees are named by ids only their handlers can resolve, so their scope is checked there.

## Considered options

- **Judge in the daemon, holding the records.** It needs no snapshot type, but the policy matrix can't see scope and each refusal test needs a repository and a daemon.
- **Give the pure function a lookup trait.** It answers from several moments again, or holds the records' lock while it writes messages.
- **Judge everything again after a confirmation.** A user who approves a card while AFK or Read only is on would see the approved call refused.

## Consequences

- Two golden tables in `ensemblr-control` hold the policy: ops by caller and moment, and ops by caller and whose thing is named.
- A call that can't run never reaches the user as a confirmation and reserves no budget.
- A withheld op is refused before its arguments are parsed, for every caller.
- The Concierge's `focusTab` works. It has no Workspace of its own, and the handler used to require one.
