# Workspace names use readable words

Amended by [ADR 0295](0295-ensemblr-0-2-support-ends.md): the repair at startup is gone.

Workspaces created from a branch or given a slug-style name could show the raw branch segment in the sidebar. Issue titles and first messages already gave Workspaces names in words.

## Decision

Use `naming::display_name` for Workspace names derived from labels. Labels containing whitespace keep the existing prose cleanup. In a label without whitespace, hyphens, underscores and slashes separate words. The formatter capitalises the first character if it is a letter and preserves the remaining case. Callers that supply a branch use its last segment. A pull request supplies its full title, so `CI/CD` becomes `CI CD`.

A leading key such as `aa-290` stays together as `AA-290`, and the first word after it follows the same capitalisation rule. A key uses two to five ASCII letters followed by at least two digits. Common branch words such as `fix`, `http`, `issue` and `node` are excluded regardless of case. Other words of that shape can still resemble keys. Names fit in 64 characters, cutting at a word where possible.

Creation uses this rule for placeholders, adopted labels, and explicit names whose trimmed text contains a hyphen or underscore and has no whitespace. The original creation input still determines the branch and folder slug. A valid explicit name such as `---` stays as entered if no usable words remain. Cutover formats the legacy name when it exactly matches the last branch segment. A name typed into Rename Workspace stays exactly as entered because the user chose that display text.

This amends ADR 0152 for display names derived from labels and branch names. First messages, issue titles and generated titles continue to use `brief`. Agent-proposed branches still follow ADR 0184.

## Alternatives

Formatting names in the sidebar would leave other clients and tools showing the stored label. Rewriting old events would make rollback harder. Existing events already support a name-only update.

## Consequences

At startup the daemon checks live local records, excluding Workspaces moved away. A cut Workspace can have a slug-style display name that differs from its branch after a collision, a continuation, or truncation. An adopted Workspace's slug-style name must match the last branch segment exactly, since cutover may have imported a name the user typed. If the Workspace adopted an existing branch, the comparison uses the original branch from its source, even after a continuation. Other adopted Workspaces use the current branch for the slug comparison.

The old whole-branch display also qualifies when the Workspace adopted an existing branch directly, the original branch contains a slash, and the stored name contains a hyphen or underscore. For example, `octocat fix-login` from `octocat/fix-login` becomes `Fix login` even after the branch has moved to `octocat/fix-login-v1`. Pull request names are excluded from this whole-branch comparison.

A user naming event carrying a name protects the record. A historical branch-only rename can leave the same event as a typed name, so it gets the same protection. Existing placeholders stay as they are because no `NamedBy` value preserves the placeholder flag. The first message still names an eligible placeholder.

The repair appends an ordinary `Named` event preserving the naming state. It only writes when the computed name differs. One Workspace's failure is logged and startup continues. The repair leaves branches, folders and the event and store versions as they are.
