# An Environment signs in for itself, and the user can copy an integration's sign-in to another

Amends ADR 0125. Amended by ADR 0259: the members of a Fleet share their Linear, Kaneo and Infisical accounts, so the copy is left for `gh`, `glab` and Environments reached only over SSH.

ADR 0125 keeps a Machine's accounts in its keyring and never syncs them. With Environments on several Machines (ADR 0189), a server the user never sits at needs its own sign-ins to Linear, Infisical, GitHub and the Harnesses. It has no browser to finish a sign-in in and no keyring to store the result.

## Decision

**Each Environment signs in for itself.** Linear accounts, Infisical accounts, `gh` and the Harnesses belong to the Environment that uses them, as before. The app the user sits at carries a sign-in that needs a browser: it opens the page on its own Machine and hands the result to the Environment. Linear's OAuth callback, which the daemon binds on its own loopback today, has to arrive through the app when the Environment is on another Machine. Harness and `gh` sign-ins run in a terminal on that Environment.

**The user can copy a Linear, Infisical or `gh` sign-in to another Environment.** It is an action the user takes for one Environment, from an app connected to both. The token travels through the app, over connections that are already encrypted (ADR 0190). Nothing else copies a sign-in, and nothing keeps the two copies in step afterwards. A token revoked on one Environment says nothing to the other.

**Harness credentials never move.** Ensemblr still never reads, stores or carries the credentials of Claude Code, Codex or Pi (ADR 0001, 0087, 0089).

**A headless Environment uses the weaker file store.** With no Secret Service, the user accepts ADR 0125's file store on that Machine, and copied tokens land in it. The Integrations pane's warning about that store covers them too.

## Considered options

- **Nothing is ever copied, as ADR 0125 has it.** No token crosses between Machines. The user repeats every sign-in on every Environment, and each one on a headless server needs a browser somewhere else.
- **Copy every sign-in, the Harnesses' included.** One sign-in would serve every Environment. It breaks the rule that Ensemblr never touches a Harness's credentials.
- **Keep sign-ins in step across the Fleet.** That is replication, which ADR 0189 removed, and a revoked token would have to be chased to every Machine.

## Consequences

- A token crosses between Machines when the user asks for it. Before this, a secret went from the app to its daemon once and nowhere else.
- Copying a `gh` sign-in is the first time Ensemblr reads `gh`'s token. `gh` keeps it in its own configuration or keyring, so the copy reads it on one Environment and gives it to `gh` on the other.
- A sign-in copied to a headless server is stored in a file that anyone who can read the user's files can read.
- If a service rotates a token when it is refreshed, two Environments holding the same one could sign each other out. The phase checks this for Linear before the copy ships, and falls back to a fresh authorization for the second Environment if it does.
- Whether `claude` and `gh` can sign in from a terminal on a headless server, with no browser there, is unconfirmed. The phase checks it.
