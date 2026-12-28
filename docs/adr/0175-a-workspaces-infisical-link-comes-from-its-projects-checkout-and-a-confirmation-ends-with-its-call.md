# A Workspace's Infisical link comes from its Project's checkout, and a confirmation ends with its call

Amends ADR 0125 on where a Workspace's `[infisical]` link is read, and ADR 0122 on how long a control call's confirmation waits.

> Amended by ADR 0304: a Concierge Task's blocking calls get the confirmation deadline too, and its card ends with its token's lease.

A Workspace's link was read from its worktree's `.ensemblr/settings.toml`, else the worktree's `.infisical.json`, and the file was read again when it changed. The worktree belongs to the Workspace's agents. An agent could write `[infisical] project_id = "<any project>"` there and start a sub-agent; the launch resolved that project with the user's Machine Identity, which is picked without asking when only one matches the site, and put its values in the sub-agent's environment, where `env` prints them. On macOS that skipped the keychain prompt the agent would get if it read the client secret itself.

Under Approval required, a control write waited for the user's Approve or Decline card with no timeout. The server gives a non-blocking op its deadline (`app.agentControl.dispatchTimeoutMs`, 120 s by default), then tells the agent `timeout` and lets the call run on detached. The detached call kept its card, so a late Approve ran it after the agent had been told it timed out and had often called again. Each retry added a card, and approving them all made duplicate Linear issues and comments.

## Decision

**A Workspace's worktree may name only a project the user chose.** When the app's Infisical settings send `WriteInfisical` over the daemon's socket, the daemon keeps the link's `project_id` and normalized `site_url` as approved for the Workspace's Project, in the local table `infisical_approved`, before it writes the worktree's `.ensemblr/settings.toml`. No control op sends `WriteInfisical`, so an agent's calls never approve a project. The `[infisical]` in a Workspace's worktree is used when its project and site match an approved one or the link in the Project's checkout. Otherwise the daemon logs a warning, once per Workspace and project, and falls back to the Project's checkout: its `[infisical]`, else its `.infisical.json`, unless dismissed. A worktree's `.infisical.json` is never read, and dismissing a detected link looks only at the checkout. Every other setting keeps its layers.

**A non-blocking op's confirmations end just before its deadline.** The dispatcher waits on them for the deadline less a tenth of it, at most one second. Past that it answers `denied-permission`, saying the user didn't answer in time and nothing was done. Dropping the wait withdraws the card and refunds the guardrails' reservation, as a hang-up already did. A blocking op's confirmation still waits for the user, since its caller is still connected.

## Considered options

- **Read the link only from the Project's checkout.** The first version of this decision did that. The app's Infisical settings write the link into the Workspace's worktree, so a link the user set there was ignored until it reached the base branch and the checkout.
- **Keep the worktree as the source and ask the user once for each new `project_id`.** Each new project would need a card and a remembered answer, and a project the user approved for one Workspace would stay open to every agent in the Project.
- **Leave the confirmation running and tell the agent to check before retrying.** The `timeout` message already says that, and agents retried anyway. The card was still live when the user came back.

## Consequences

- A link set through the app's Infisical settings reaches the Workspace's processes at once, and still does after the daemon restarts. A link committed on a branch reaches them only once the Project's checkout links the same project, or the user links it through the app.
- An agent can no longer give itself or a sub-agent another project's secrets by editing its worktree. It can still move the link between projects the user approved for the Project, or change its environment or path within one.
- A user away for longer than the deadline sees the card go away and the agent ask again; nothing runs twice.
