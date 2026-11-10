# A Workspace takes a few words of its first message, then of its title

A cut Workspace took its provisional name from its first message: the display name was up to 64 characters of it, and the branch slug up to 40, filler words included (Ensemblr 0.2 ADR 0050, phase 4). ADR 0147 left that as it was when the Text generation model started titling Sessions. In the sidebar both lines ran out of room, as in `psoldunov/board-backlog-issue-pasted-i…`, and a pasted file's name could become the branch. The owner asked for much shorter names.

## Decision

**An automatic name is at most four words, and its slug at most 24 characters.** `ensemblr_core::naming::brief` takes the first line of the text that has something on it and drops filler words ("a", "the", "to", "please" and the like) unless nothing else is left. It then keeps words while there are at most four and their kebab-case slug fits in 24 characters. The display name is the same words as written, joined by spaces, so the name and the branch say the same thing. "Add a dark mode toggle to the settings page" becomes "Add dark mode toggle" on `<prefix>add-dark-mode-toggle`.

**The first message names the Workspace at once, and the first Session's title names it again.** The first message's provisional name stays as before (ADR 0050), only shorter. When the Text generation model titles the Workspace's first Session (ADR 0147), the daemon renames the Workspace and its cut branch from that title through `brief`, as a provisional name again. It does this only while an agent or the user could still name it automatically (`naming::may_name`), so a user rename or an agent's `set_branch_name` in the meantime stays, and only while the branch tracks no remote branch: a title can come a minute or two late on the fallback model, and a pushed branch keeps its name. When no model answers, or the first message is a slash command, the first message's name stays. An agent may still name the Workspace after either rename.

**An issue's title is cut the same way.** A Workspace made from a GitHub or Linear issue takes its provisional name from the issue's title, so "Fix the login page" becomes "Fix login page" on `<prefix>fix-login-page`. Its first message doesn't name it again, since it already has a provisional name.

**Names the user or an agent gives are not cut.** A user rename still derives its branch with `naming::slug`, up to 40 characters, and `set_branch_name` takes the branch as given. An adopted pull request's branch keeps its name, and its label names the Workspace through `naming::display_name`.

## Considered options

- **Only cut the first message shorter.** It needs no model, but four words of a first message are often its least telling ones ("Noticed lot issues"), and a message that opens with a pasted file names the branch after the file.
- **A separate ask for a Workspace name.** A second one-shot per Workspace would cost another run of the user's Harness for what the Session's title already says. The title is at most six words, so four of them, filler dropped, fit.
- **Keep the composer placeholder until an agent names the Workspace.** Short and stable, but a Workspace whose agent never calls `set_branch_name` keeps a name that says nothing about its work.

## Consequences

- `ensemblr-core`'s `naming` gains `brief`, `Brief`, `BRIEF_WORDS` and `BRIEF_MAX`; `slug` keeps its 40 characters for user renames and new Workspaces given a name.
- `ensemblr-daemon`'s `workspaces::retitle` renames from the title. The Workspace lock is a try-lock, so it tries a busy Workspace again for up to three seconds and otherwise leaves the first message's name.
- A Workspace's branch can move twice in its first seconds: once from the first message and once from the title. A terminal or tool that read the branch name in between sees the older one.
- The wire is unchanged: both renames are `Named` events with `NamedBy::Provisional`.
