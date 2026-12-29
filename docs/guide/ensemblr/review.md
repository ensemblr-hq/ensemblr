# Review and pull requests

This page follows a Workspace's work from the first look at its changes to the merged pull request. You read the changes in the right panel, leave Review comments, ask an agent to review, open a pull request, watch its checks, merge it, and let the close-out finish the job. Ensemblr uses `gh` on GitHub and `glab` on GitLab. GitLab calls a pull request a merge request and Ensemblr shows that word there; [GitLab](gitlab.md) covers what differs.

The right panel has four tabs: **Agents**, **All files**, **Changes** and **Checks**. Each one is also in the **View** menu, and the Workspace's review actions are in the **File** menu (the **Pull or Merge Request** and **Changes** submenus) and in the command palette.

![On Linux, the File menu open on its Pull or Merge Request submenu, with Push Branch, Merge, Review Changes and the rest](images/review-file-menu-pull-request.png)

Each tab has controls of its own. In a narrow panel the tabs fill the width, and the controls are in one bar across the top of the panel, with the list scrolling under it. In a wide panel they are buttons beside the tabs. When the labels don't all fit, the tabs behind the one in front keep only their icon and count.

## Look at the changes

### All files

**All files** lists every file in the Workspace's worktree as a tree. Ignored files are shown dimmed. A large folder lists in pages of 500 entries: its last row, **N more**, loads the next page. An ignored folder, such as `node_modules` or `target`, lists only its first 200 entries, and paging doesn't reach the rest.

While the Workspace has a Child worktree, the bar starts with a worktree picker. A wide panel has it beside the tabs. A child's files list, update and open from the child's own folder, read-only. **Go to File…** still searches the root's files.

Press `Ctrl+P` on Linux or `⌘P` on macOS (**Go to File…**) to search the files by name. The **Go to file** field in the bar opens the same box; in a wide panel it is a magnifier button. A match opens in the preview tab. The box also shows a second key that attaches the match to the Session instead. With no match the box says **No file matches.**, and while the worktree is still being indexed it adds that more may match soon.

A file's row menu has **Open File**, **Keep Open**, **Attach to Chat** and **Copy Path**, and an **Open in** submenu of the editors and other apps found on this computer. A folder's menu has no open items.

![The All files tab with a folder tree, the Go to file field in the bar above it](images/review-files.png)

![A file's row menu in All files](images/review-file-menu.png)

An empty worktree shows **This worktree is empty.**, and a branch with no edits shows **No changes yet**.

![The All files tab saying the worktree is empty](images/review-files-empty.png)

![The Changes tab saying No changes yet](images/review-changes-empty.png)

![Go to File with a query and four matches](images/review-go-to-file.png)

### Changes

**Changes** lists the files the Workspace changed, each with its status letter and its added and removed line counts:

| Letter | Status |
| --- | --- |
| `A` | Added: new and staged |
| `U` | Untracked: new, not staged and not ignored |
| `M` | Modified |
| `D` | Deleted |
| `R` | Renamed |
| `!` | Conflicted: a merge, rebase, cherry-pick or revert stopped on it |

Conflicted files sit under their own **Conflicts** heading, above **Changes**. While an operation is stopped, the tab says which one ("A rebase stopped on conflicts.") and how to continue.

**Choose changes to show** picks what the list compares. In a narrow panel it is the picker in the bar, which names what is showing, such as **All changes**. In a wide one it is the three dots beside the tabs.

| Source | What it shows |
| --- | --- |
| **All changes** | Everything since the merge base with the Base branch, untracked files included. With no known Base branch the tab shows the uncommitted changes and says so. |
| **Uncommitted changes** | The worktree against `HEAD`: staged, unstaged and untracked. |
| **Commits** | One commit of the branch against its first parent. |

In a wide panel, while a source other than **All changes** shows, a chip names it in place of the three dots; click the chip to go back. In both, the menu ends with **Discard All Uncommitted Changes…**.

The bar in a narrow panel also shows how many lines the list adds and removes. It leaves them out while the Workspace has a Child worktree.

![The source menu with All changes, Uncommitted changes and the branch's commits](images/review-source-menu.png)

![The Changes tab with the picker in its bar reading Uncommitted](images/review-source-chip.png)

The list button, in the bar or beside the tabs, switches between a folder tree (**Group by folder**) and a flat list (**Show as a list**). When the Workspace has Child worktrees, a picker (**Choose the worktree whose files and changes to show**) names the worktree the panel shows, **Root** or a child, and switches it; see [Orchestration](orchestration.md). The picker is on **All files** and on **Changes**, and one choice serves both.

![The Changes tab showing a Child worktree, named in the picker](images/review-worktree-picker.png)

![The worktree picker's menu in the Changes tab, listing Root, agents-panel and model-tests](images/review-worktree-picker-menu.png)

A row's menu has **Open Diff**, **Open File**, **Copy Path**, **Mark Viewed**, **Attach to Chat**, **Attach Diff to Chat**, **Discard Changes…**, **Keep Open** and **Open in**. A folder's row, in the folder view, has **Attach to Chat** and **Copy Path**.

![A changed file's row menu](images/review-change-menu.png)

![A changed file's row menu with the Open in submenu listing editors, terminals and Finder](images/review-open-in-submenu.png)

![The Changes tab grouped by folder, with a folder's menu open](images/review-folder-menu.png)

### Discard changes

**Discard Changes…** on a row, or **Discard All Uncommitted Changes…** in the **File** menu or the source menu, asks first. The dialog says how many tracked files go back to the last commit and how many untracked files are deleted, and that this can't be undone. If agents are working in the Workspace, it warns that they may write again. If the files changed after you opened the dialog, it shows what the discard does now and asks again.

![The dialog asking before all uncommitted changes are discarded](images/review-discard.png)

![The dialog asking before the changes to README.md are discarded](images/review-discard-file.png)

![The Changes tab with a stopped rebase, a Conflicts group and every status](images/review-changes.png)

## Read a diff

A file's diff opens in a preview tab of the chat tab strip, as does a file from **All files**. Press `Ctrl+Shift+O` on Linux or `⇧⌘O` on macOS (**Keep Preview Tab Open**) to turn the preview into a tab of its own.

The diff header has a **Unified** / **Split** switch, a **View** menu, and a **Viewed** checkbox. In a wide header, icon buttons replace the **View** menu. **Split** needs 900 px of width. The switch and the menu together offer these toggles:

| Menu item | Effect |
| --- | --- |
| **Split Diff** | Old and new side by side, or one above the other. |
| **Wrap Lines** | Wraps long lines. |
| **Show Hidden Characters** | Draws spaces, tabs and line ends. |
| **Show Whole File** | Shows the file with its changes in place, not only the hunks. |
| **Show Markdown Source** | For a Markdown file, switches between **Preview** and **Source**. |

![The diff header's View menu with Wrap Lines, Show Hidden Characters and Show Whole File](images/review-view-menu.png)

Code is syntax highlighted, and inside a changed line the words that differ are tinted more strongly. Unchanged lines between hunks are folded into a gap. A gap's buttons, **↑ 20** and **↓ 20**, reveal twenty lines from either edge, and **Show N hidden lines** opens it all. A line's menu has **Comment on Line**, **Copy Line** and **Copy Hunk**.

Some files show a line instead of rows:

- A binary file shows its size before and after.
- A side over 20,000 lines shows the first 20,000 and says the rest is too big to show.
- A Markdown file previews with its frontmatter, and **Preview** / **Source** switches between the two.
- A picture shows as a picture you can zoom and pan. An SVG shows its text with **Source** on.
- A file outside the worktree carries an **Outside Workspace** badge and is read-only.
- A conflicted file opens in a conflict view that shows both sides, **ours** and **theirs**, with an **Ask the agent to resolve** button.

![A unified diff with a resolved thread, an open thread with replies and the comment box](images/review-diff-unified.png)

![The same kind of diff in the Split view, old lines on the left and new lines on the right, with comment threads under their lines](images/review-diff-split.png)

![A conflicted file in the split conflict view, ours on the left and theirs on the right](images/review-conflict.png)

![A line's menu in a unified diff, with the comment box further down](images/review-line-menu.png)

![A Markdown file outside the Workspace in its preview](images/review-markdown.png)

![A tall picture shown in a preview tab](images/review-picture.png)

### Keyboard

`Ctrl` on Linux is `⌘` on macOS, and `Alt` is `⌥`.

| Keys | Where | Action |
| --- | --- | --- |
| `Ctrl+Shift+E` / `⇧⌘E` | Anywhere | Show **All files** and focus its list |
| `Ctrl+Shift+G` / `⇧⌘G` | Anywhere | Show **Changes** and focus its list |
| `Ctrl+Alt+U` / `⌥⌘U` | Anywhere | Show **Changes** against **Uncommitted changes** |
| `Ctrl+P` / `⌘P` | Anywhere | **Go to File…** |
| `↑` `↓` | In a file list | Step to the previous or next row; a file opens in the preview tab |
| `←` `→` | In **All files** | `→` opens a closed folder or moves into an open one; `←` closes it or climbs to its parent. Neither opens a file. |
| `Enter`, `Space` | On an **N more** row | List the next page |
| `Shift+F10` | On a row, or a diff line | Open its menu |
| `↑` `↓`, `PageUp` `PageDown` | In a diff | Move the cursor row by one or twenty |
| `F7`, `Shift+F7` | In a diff | **Next Change**, **Previous Change** |
| `Alt+F7`, `Alt+Shift+F7` | In a diff | **Next Changed File**, **Previous Changed File** |
| `Enter` | On a diff line | **Add Comment** |
| `Ctrl+Enter` / `⌘↩` | In the comment box | **Post Comment** |

## Leave review comments

A Review comment is anchored to a file and a line. To add one, click a line's number in a diff, or move the cursor to the line and press `Enter`. Type in the box (**Leave a comment**) and choose **Comment**. Over a rendered Markdown file, the comment goes on the whole file (**On this file**) and the view switches to **Source**.

Three kinds of author appear on a thread:

- **You**: written in the app.
- **Agent**: written by an agent through the control layer. See [Orchestration](orchestration.md).
- A GitHub or GitLab reviewer, shown by login: the pull request's threads, pulled in read-only.

A thread's buttons depend on who wrote it:

| Thread | Buttons |
| --- | --- |
| Yours or an agent's | **Reply**, **Resolve**, **Add to chat**, and **Delete** on your own |
| GitHub's or GitLab's | **Open on GitHub** or **Open on GitLab**, **Add to chat** |

A resolved thread collapses to one line. Yours or an agent's says **Resolved by** whoever resolved it and has **Reopen**; a forge thread says **Resolved**. A comment whose line has moved out from under it is marked **Outdated**. Ensemblr relocates a comment when the file changes around it.

A forge thread's right-click menu in a diff has **Add to Chat** and **Open on GitHub** or **Open on GitLab**.

![A GitHub reviewer's thread on a diff with its menu: Add to Chat and Open on GitHub](images/review-diff-thread-menu.png)

**Reply** opens a dialog that quotes the comment. **Delete** asks first, since the replies go with the comment.

In the **Checks** tab a comment is one line. Click it to see the whole comment and its buttons, **Open diff** among them. Its right-click menu has **Add to Chat**, **Reply**, **Resolve** and, on your own, **Delete Comment**.

![A comment opened in the Checks tab with Reply, Add to chat, Resolve and Open diff](images/review-thread-open.png)

![A comment's right-click menu in the Checks tab](images/review-thread-menu.png)

![The Reply dialog quoting the comment](images/review-reply.png)

![The dialog asking before a comment is deleted](images/review-delete-comment.png)

**Add to chat** attaches the thread to the composer as a Markdown document. **Add All Comments to Chat** (in the **File** menu and the **Checks** tab) attaches the unresolved threads, at most ten; when there are more, it says how many it took. Sessions and the composer are covered in [Sessions](sessions.md).

Comments are saved with the Workspace and survive a restart. A comment can be up to 4,000 characters.

### Viewed marks

**Mark viewed** on a file row or in the diff header puts a **Viewed** mark on the file, **Mark not viewed** takes it off. The mark holds for the content you saw: when the file changes again, it loses the mark. Marks belong to the Workspace, not to one source, so they follow a file from **Uncommitted changes** to **All changes**.

## Ask an agent to review

**Review Changes** (**File** → **Pull or Merge Request**, the palette, or the **Checks** band's menu while a pull request is open) sends a review brief to an agent. The brief asks it to review the changes on the branch against its base as the reviewer who has to approve them, to follow the repository's own review skill or instructions first, to report what it finds with the most important first, and to change nothing.

The brief goes to the chat tab in front. If the Workspace has no chat tab to take it, Ensemblr opens a new Session named **Review**, on the review model and thinking level you set under **Review** in Settings (**Review model**, **Thinking**), and sends the brief there. The command is disabled when the Workspace has no changes.

![A Session named Review holding the review brief and the first two findings of the agent](images/review-session.png)

A repository can add its own steering text to the brief; see the **Code review** prompt in the repository settings. The same Review Session can also be started by an agent that you asked for a review. See [Orchestration](orchestration.md).

## Open a pull request

The **Checks** tab is the pull request's page. All of it comes from the `gh` or `glab` CLI, and Ensemblr stores no token of its own for either. If the repository has neither a GitHub nor a GitLab remote, the tab says **No GitHub or GitLab remote: nothing to follow**. If the CLI is missing or signed out, the tab says it can't ask GitHub or GitLab, shows the sign-in command to copy when that is the fix (`gh auth login`, or `glab auth login --hostname <host>`), and keeps showing the last list.

In a narrow panel, the bar at the top says when the forge last answered, such as **Updated 1 min ago**, with **Refresh** at its end. While Ensemblr asks, it says **Updating…**. It says **No checks here** when the repository is on neither GitHub nor GitLab, or when neither has ever answered. A wide panel has just the **Refresh** button beside the tabs.

![The Checks tab saying gh isn't signed in, with the command to copy](images/review-checks-signed-out.png)

The pull request band, at the right end of the title bar, holds one primary button, which always names the next step:

| Situation | Button |
| --- | --- |
| No pull request | **Create PR** |
| Uncommitted files | **Commit and push** |
| Commits not pushed | **Push** |
| A draft | **Mark ready** |
| Conflicts with the base | **Resolve conflicts** |
| A check failed | **Fix** |
| Checks running | **Merge** (outlined; merging now is a choice) |
| Everything passes | **Merge** |
| Merged | **Continue** and **Archive** |
| Closed unmerged | **Archive** |

The band says where the pull request stands: **Draft**, **Open**, **Checks running**, **Checks failing**, **Conflicts**, **Ready to merge**, **Merged** or **Closed**. **Uncommitted changes** or **Changes not pushed** takes that place while the Workspace holds work the pull request doesn't. The number beside it opens the pull request in the browser. The menu at its end holds the rest, as the state allows: **Update PR**, **Review Changes**, **Merge**, **Create Draft PR…** and **Create PR on GitHub**, which opens GitHub's compare page in the browser. On GitLab these read **MR** and **GitLab**.

![The pull request band's menu with Update PR, Review Changes and Merge](images/review-pr-more-menu.png)

With no pull request, the tab has **Title** and **Description** fields at the top. On an open one, the pencil (**Edit title and description**) on its title opens the same fields. Whatever you write is used; fields you leave empty are written by the agent. The repository's `[prompts]` settings steer that writing.

![The Checks tab before there is a pull request, with Title and Description fields and Create PR in the title bar](images/review-checks-no-pr.png)

Most of these actions go to an agent, which runs the Git and `gh` or `glab` commands: **Commit and push**, **Create PR**, **Create Draft PR…**, **Update PR**, **Resolve conflicts** and **Fix Failing Checks**. Each goes to the chat tab in front, else to the Workspace's last chat tab while it is open, else to a new Session. Ensemblr then says what it asked, in a toast. While agents are working, a spinner takes the place of the band's button, with the tooltip **Agents working: merging waits for them**, and merging and pull request changes wait.

Ensemblr does these itself, with no agent: **Push Branch** (it sets the upstream when there is none, unless you turn **Set the upstream on the first push** off), **Mark Ready for Review**, **Refresh Checks** and the merge.

With **Credit Ensemblr as a co-author** in Settings on, which is the default, the prompts for commits ask the agent to end each commit message with the line `Co-authored-by: Ensemblr <howdy@ensemblr.dev>`. Turn it off to stop that.

When a deployment preview exists for the pull request, the tab has a **Preview** row with **Open preview**, and the band has a chip that opens it. The chip's tooltip names Vercel or Netlify when the preview is theirs.

![The Checks tab and the title bar band for a pull request that is ready to merge](images/review-checks-ready.png)

## Watch the checks

Under the title and description, the tab says which branches the pull request joins and, in one line, what the merge is waiting for or how many commits it brings, with the open todos and unresolved comments. A GitLab merge request adds its approvals and GitLab's own reason. Below that are these sections, in order:

- **Git status**: files uncommitted, commits not pushed to the upstream, and how far the branch is ahead of or behind its base.
- **Conflicts**: files left conflicted by a stopped operation and files that would conflict with the base, each with **Ask the agent to resolve**.
- **Checks**: each check as **Passed**, **Failed**, **Running**, **Skipped** or **Cancelled**, with a tally such as `1 failing · 2 running`. Passed and skipped checks fold into one row.
- **Comments**: unresolved Ensemblr comments and GitHub or GitLab threads, with resolved ones folded below.
- **Your todos**: a private list for the Workspace. Add one with **Add a todo**, tick it with **Mark done**, take it out with **Remove**. Open todos are counted in the merge summary, but they never block it.

Ensemblr asks the forge again every 30 seconds while checks run, while the forge works out whether the pull request can merge, and for a few minutes after a push. Otherwise it asks every 120 seconds. In between, it checks for changes every few seconds and refreshes at once when it finds one. It also asks again soon after an agent or terminal runs a `gh pr` or `glab mr` command. The timed refresh stops for merged and closed pull requests, archived Workspaces and branches with no upstream. **Refresh** (or **Refresh Checks**) asks at once. If the forge can't be reached, the tab says since when, and that what shows may be out of date.

The tab lists every check the forge reports, required or not. A branch that no rule protects has no required checks, and that reads as an empty list, never as a failure. Which checks block a merge is decided in the merge summary: it asks the forge which checks branch protection requires, a check it learns is not required blocks nothing, and a check whose requirement is unknown still counts, so a failing or running one can block.

![The Checks tab and title bar band with two failing checks and the Fix button](images/review-checks-failing.png)

On GitLab the checks are the pipeline's jobs under their stages.

![The Checks tab of a GitLab merge request with a failing pipeline](images/review-gitlab-checks.png)

## Merge

**Merge…** opens a dialog in two steps. First Ensemblr asks what the merge would do (**Asking GitHub what a merge would do…**, or **Asking GitLab what a merge would do…**) and shows a summary:

- **Branch**: `#number · head → base`.
- **Checks**, **Comments** (unresolved) and **Todos** (open).
- **Method**: **Squash**, **Merge commit** or **Rebase**, limited to the methods the repository allows, with squash first when allowed. A GitLab project fixes its method, and the dialog offers a **Squash commits** box instead (see [GitLab](gitlab.md#merge)).
- **After merging**: what the close-out will do (below), including the issues that [closing lines](#closing-lines) will close and the ones that stay open, and a warning if Child worktrees haven't merged back.
- What blocks the merge, if anything: a draft, failing checks (by name), running checks, conflicts, or a pull request that isn't open.

Then you choose **Merge**.

![The merge dialog with its summary and the method choice](images/review-merge.png)

![The merge dialog of a GitLab merge request, with the project's method and the Squash commits box](images/review-merge-gitlab.png)

The merge goes through `gh pr merge` (or GitLab's API) against the head commit the summary showed. If new commits arrived since, nothing merges and you look again.

A draft and a conflicting pull request can't merge. Failing or running checks block it too, unless you tick **Merge anyway; GitHub may still refuse** (GitLab offers no such box). The forge's own rules (branch protection, permissions, a merge queue or merge train) can still refuse, and the dialog says which. When a merge queue takes the pull request, the toast says it joined the queue, and the close-out follows once it merges.

![The merge dialog listing two failing checks, with the Merge anyway box](images/review-merge-blocked.png)

### A branch from another repository's request

A Workspace made from a pull request that lives in another repository, such as a fork or a fork's parent, carries that repository's commits. While the base branch lacks them, Ensemblr keeps their ids: **Resolve conflicts** merges the base in instead of rebasing, the agents are told not to rebase, squash or force-push, and the merge dialog starts on **Merge commit** where the repository allows it. The description of the pull request you open from the Workspace says it replaces the original. Close the original yourself.

## Close out

After a merge, the close-out runs once, whoever merged:

1. The Workspace's card moves to **Done** on the Board.
2. The linked issue is completed: a GitHub or GitLab issue is closed, and a Linear or Kaneo issue moves to its completed state. If it was already done, it is left alone. If the issue's Linear organization isn't connected on this Machine, or no single connected Kaneo account matches the issue, it stays open and the message after the merge says so. It isn't closed later.
3. The issues that the description's [closing lines](#closing-lines) name are completed too.
4. The local Base branch is fast-forwarded when the **Update the base branch** setting is on (the default). It is left alone when it has commits of its own, is checked out in another worktree, or has no upstream.
5. The Workspace is archived when **Archive after merge** is on. It is off by default. Archiving deletes the files git ignores, except `.context/` and those that **Files to copy** covers.

### Closing lines

A closing line holds a closing keyword and one or more Linear or Kaneo issues, and nothing else:

```
Closes ENG-12
Fixes ENG-13, ENG-14 and ENG-15
Resolves [ENG-16](https://linear.app/acme/issue/ENG-16)
```

The keywords are `close`, `closes`, `closed`, `fix`, `fixes`, `fixed`, `resolve`, `resolves` and `resolved`, in any case. A reference is an issue key, an issue's page or a link to it. A list item counts as a line. A line with other words, such as `This closes ENG-12`, doesn't count, and neither does anything in a code span, a code block, a quote, an HTML comment, a heading or a table. GitHub and GitLab close their own `#12` references.

Ensemblr completes an issue when the repository's [Issue links](integrations.md#which-issues-belong-to-which-repository) name its team or project, or when it is a sub-issue of the Workspace's linked issue. A repository with no Issue links closes sub-issues only. At most 25 issues count, and the linked issue isn't one of them. A key that two connected accounts know stays open, so write the issue's page instead. A completed or canceled issue is left alone.

The merge dialog, the message after the merge, `ensemblr pr merge` and an agent's merge name the first 100 issues, count the rest and say why one stays open. A merge gives these issues 75 seconds, part of which may go to waiting out a tracker's request limit; what is left then stays open. Ensemblr reads the description as it is when it sees the merge, up to its first 64 KiB. It stops at a line nested more than 32 quotes or lists deep, or once it has met more than 10,000 `*`, `_` and `~`. It doesn't try again later.

A merge that an agent starts through the control layer never archives the Workspace. A pull request merged on GitHub or GitLab itself is closed out the same way the next time Ensemblr sees it merged, though a pull request first seen already merged, such as old work on a fresh install, closes nothing out.

With **Archive after merge** off, the band offers **Continue** and **Archive**. **Continue** keeps working on a new branch cut from the updated base. **Archive** asks first, as it does in the sidebar. See [Workspaces](workspaces.md) for archiving and branches.

![A merged pull request with Continue and Archive in the title bar](images/review-checks-merged.png)

The three Git settings live in the repository's settings, under **Archive and merge** and **Push and issues**, and in the app's Settings. See [Settings](settings.md) and [The Dock, terminals and scripts](terminals.md).

## See also

- [Workspaces](workspaces.md)
- [Sessions](sessions.md)
- [Agent modes](agent-modes.md)
- [Orchestration](orchestration.md)
- [Integrations](integrations.md)
- [GitLab](gitlab.md)
- [Settings](settings.md)
