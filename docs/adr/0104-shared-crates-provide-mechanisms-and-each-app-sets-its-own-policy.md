# Shared crates provide mechanisms, and each app sets its own policy

ADR 0102 puts Concierge and Ensemblr on shared crates. Both apps drive the same Harnesses, but they want different things from them. Concierge waits for the user on every question, even in an Automation Run (ADR 0038, 0084). Ensemblr's AFK mode refuses questions and tells the agent to act on its best reading (Ensemblr 0.2 ADR 0060). Concierge sandboxes every Task below Full access; Ensemblr can't, for now (ADR 0109). A shared crate that settled these choices would force one app's answer on the other.

## Decision

**A shared crate offers a mechanism and reports what happened; the app's daemon decides.** A Harness driver starts a session, streams its events, reports a question, a permission request or a plan submission, and carries out what the daemon answers. It never answers anything on its own. The rules for what is allowed, what is asked and what waits belong to `concierge-daemon` and `ensemblr-daemon`.

**Concierge is the baseline, not a rule.** When a shared crate already does something one way for Concierge, Ensemblr starts from it, and is free to do something else wherever that is better for Ensemblr. Each app gets what is best for it, not what is easiest to share. If the better answer needs a new mechanism, the shared crate grows an option; it doesn't grow Ensemblr's policy.

**Plan Mode and AFK are Ensemblr's alone.** Concierge needs neither. Their classifiers, guards and per-turn directives live in Ensemblr's crates. The shared drivers only expose what they need: a way to refuse a tool call with a message, and the turn preamble.

**A question goes to the daemon, which picks the answer.** The driver reports the question with its options. Concierge holds it for the user. Ensemblr shows it to the user unless the session is in AFK, where it refuses it with instructions to proceed and to record the assumption.

**The Claude driver loads what an interactive `claude` loads, unless the app narrows it.** By default that is the user's, the project's and the local settings, so the user's own `CLAUDE.md`, skills and hooks apply in both apps. An app may pass a narrower set. Ensemblr adds its own skill and Claude Code mods with `--plugin-dir`, staged without touching the user's setup (Ensemblr 0.2 ADR 0053, 0085).

**Permission requests are answered by the daemon in both apps, each by its own modes.** Concierge answers them by Access level and Approval mode. Ensemblr answers them by its permission modes, Workspace trusted, Approval required and Read only (ADR 0109). The driver carries the request and the answer and nothing more.

**The sandbox is a mechanism Concierge uses and Ensemblr doesn't, in v1.** `ensemblr-sandbox` stays shared, so a sandboxed Ensemblr workspace can use it later (ADR 0109).

## Considered options

- **Shared crates with a policy each app configures.** Every new difference between the apps would add a flag to a shared crate, and the flags would decide behaviour neither app's daemon can see.
- **Ensemblr adopts Concierge's policy wherever one exists.** That is the easiest path, and it would remove AFK's purpose and impose a sandbox that breaks development work (ADR 0109).
- **Separate drivers per app.** Two drivers for each Harness would drift, and every Harness update would be done twice.

## Consequences

- A shared crate's API speaks in events and answers. A test for policy lives in the app's daemon.
- A difference between the apps is visible in one place, the daemon, and an ADR in each app's terms explains it.
- Concierge's behaviour doesn't change when Ensemblr adds a policy. Its tests are the check.
- The Claude driver needs an option for its setting sources. Concierge passes the default.
