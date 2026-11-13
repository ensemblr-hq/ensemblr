# Agent branch names keep the configured prefix

Automatic Workspace names used the configured branch prefix, while `set_branch_name` treated every agent proposal as an exact branch name. An agent could therefore remove the GitHub username or custom prefix the user selected in Settings.

## Decision

Agent-proposed branch names resolve the same Workspace settings layers and GitHub login as automatic names. The daemon prepends that prefix unless the proposal already starts with it. Nested suffixes remain intact, and both the proposed name and the resulting branch are validated. An empty prefix leaves the name alone.

This amends ADR 0152: agent names are still not shortened, but they are placed under the configured prefix. Existing ownership and naming checks remain. A name the user explicitly requested (`userRequested: true`) continues through the exact manual rename path. The tool description explains the distinction.

## Alternatives

Telling every agent to read and add the prefix would leave correctness dependent on instructions and duplicate the daemon's settings resolution. Applying a prefix to manual exact renames would remove an existing user override.

## Consequences

Every Harness gets the same behavior through the daemon. Already named or adopted branches are not migrated. Repository and personal overrides keep their existing precedence over the app setting. If GitHub login cannot be resolved, the existing resolver falls back to an empty prefix.
