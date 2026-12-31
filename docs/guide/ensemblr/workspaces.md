# Projects and Workspaces

A Project is a codebase Ensemblr tracks. A Workspace is one stream of work on a Project, with its own git worktree and branch. This page covers how to add a Project, how to create a Workspace from a branch, a pull request, a merge request or an issue, how to manage and archive Workspaces, how the Board and Moves work, and how to link a directory or open a Workspace in another app.

## Projects

A Project is a git repository that Workspaces are cut from. You add one in any of three ways, from the **New Project** button at the top of the sidebar or from the File menu:

![The New Project menu with Open Project, Open Repository and Quick Start](images/workspaces-new-project-menu.png)

- **Open Project…** picks a folder on disk. The folder must be the root of a git checkout. Ensemblr opens it in place and does not copy it.
- **Open Repository…** opens the **Open repository** dialog. Search your repositories on GitHub and GitLab (the ones `gh` and `glab` are signed in to), or paste an address such as `owner/name` or a URL, choose a **Location**, and select **Clone repo**. The first Workspace opens when the clone finishes. If you close the dialog meanwhile, the clone carries on.
- **Quick Start…** opens **Create Project**. Enter a **Project name** and a **Parent folder**, and pick an **Owner** if you are signed in with `gh` or `glab`. Ensemblr creates a local folder and initializes a git repository in it. With an Owner it also creates a private repository there and pushes to it. With no sign-in the Project stays on this computer.

![The Open repository dialog listing GitHub and GitLab repositories](images/workspaces-github-clone.png)

![The Create Project dialog with its Owner list open](images/workspaces-quick-start.png)

To pick a folder on another Environment, Ensemblr shows its own **Choose a folder** dialog, because the system's picker can only see this computer.

![The Choose a folder dialog browsing another computer](images/workspaces-folder-browser.png)

Clones go in the `repos/` folder under Ensemblr's root folder unless you choose another **Location**. Worktrees go in `workspaces/<project>/`. On the Release channel the root folder is `~/Ensemblr` by default.

If one Project is cloned on several Environments, the app shows the clones with the same git remote as one Project. See [Environments and the Fleet](environments.md).

Each Project has a header in the sidebar. Its **+** makes a new Workspace, and pointing at the header also shows buttons for the Project's settings and **Create Workspace from…**. Right-click the header to open its menu:

![A Project header's menu in the sidebar](images/workspaces-project-menu.png)


| Item | What it does |
| --- | --- |
| **New Workspace** | Creates a Workspace from the Project's default branch. |
| **Create Workspace from…** | Opens the dialog described below. |
| **Workspace Archive** | Opens History narrowed to this Project. |
| **Repository Settings** | Opens the Project's settings. See [Settings, shortcuts and the command palette](settings.md). |
| **Delete Repository…** | Makes Ensemblr forget the Project. |

Deleting a Project never touches files. The folder and everything in it stay on disk. Ensemblr refuses the deletion while the Project has a live Workspace or a locked archived one: archive or unlock those first. Archived Workspaces of the Project are removed along with it.

![The dialog that refuses to delete a Project with live Workspaces](images/workspaces-delete-blocked.png)

One deletion removes every clone with the same `origin` on the computers the app is connected to, and their archived Workspaces with them. The dialog won't delete while any of them still has live or locked Workspaces of the repository. A computer that can't be reached keeps it, and it shows in the list again once that computer is back. If removing it fails on one computer, a message names that computer and says why. `ensemblr project remove` removes only the Project you name, on the computer you run it on.

![The confirmation to delete a repository from two computers, with a third that can't be reached](images/workspaces-delete-repository.png)

## Workspaces

A Workspace has a root worktree, a folder with its own checkout, and everything that belongs to it: [Sessions](sessions.md), terminals and a review path. It lives on one Environment.

### Branches

Two branches matter for a Workspace, and they are different things.

| Branch | Meaning |
| --- | --- |
| Owned branch | The branch checked out in the root worktree. The Workspace either cut it fresh or adopted one that already existed. |
| Base branch | The branch the Workspace merges into. The diff compares against it, and a new pull request opens into it. |

A Workspace never deletes or renames a branch it did not cut. When you rename a Workspace, only a branch it cut follows the new name.

The title band shows the Base branch as a chip such as `into main`. Select the chip, or choose **Change Base Branch…** from the Workspace menu, to search the Project's branches and pick another. The search also lists branches only the remote has. Changing the Base branch leaves the worktree as it is. A Workspace can also have no Base branch, in which case the chip reads **No base branch**.

![The Base branch search open under the title band, main ticked and one branch tagged Remote](images/workspaces-base-picker.png)

A branch can be checked out in only one worktree at a time. If you try to adopt a branch that another worktree holds, Ensemblr refuses before git runs and says where the branch is checked out.

### Names

A new Workspace that Ensemblr cuts gets a placeholder name taken from a list of composers, such as Bach or Saint-Saëns. The placeholder's plain spelling, such as `saint-saens`, also names the worktree folder, and the folder never changes. Your first message and the Session's generated title can give the Workspace a better name. Once you rename it yourself, the name is yours and automatic naming stops. The setting **Let agents name the Workspace and branch** controls whether agents may rename the Workspace and its branch once they know what the work is.

A cut branch is named after the Workspace, behind a prefix. By default the prefix is your username on the Project's forge (GitHub or GitLab) and a slash. The Git settings let you change the prefix per Project, with **Branch prefix**.

A Workspace name can hold letters and digits from any alphabet, accents included, spaces, apostrophes, dots, dashes and underscores. Other symbols are refused. A blank name, or one made only of spaces, is refused too. It cannot start with a dot, and can be 64 characters at most. The branch leaves accents and apostrophes out: a Workspace named Dvořák gets the branch `dvorak` behind its prefix.

## Create a Workspace

### From the default branch

Choose **New Workspace** from the File menu, press `⌘N` on macOS or `Ctrl+N` on Linux, or use the **+** on a Project's header. The Board toolbar has a **New Workspace** button too. The shortcut and the toolbar button use the selected Workspace's Project, or the first Project when none is selected. Ensemblr fetches the default branch, cuts a new branch from it and selects the new Workspace.

A Project makes one Workspace at a time. If you ask for another while one is being made, Ensemblr asks you to try again in a moment.

While a Workspace is being made or archived, a card covers it until the work ends.

![A Workspace covered by the Creating card](images/workspaces-cover-creating.png)

![A Workspace covered by the Archiving card](images/workspaces-cover-archiving.png)

A Project's automations can also create Workspaces on their own, for example by picking up issues. See [Automations](automations.md).

### From a branch, pull request or issue

To pick a starting point, open **Create Workspace from…** from a Project's header, from the File menu, or with `⇧⌘N` on macOS or `Ctrl+Shift+N` on Linux. The dialog has three tabs, each with a search field, and a repository picker in the corner. With a Fleet, a second picker chooses the Environment that makes the Workspace.

![The Create Workspace from dialog on its Pull requests tab](images/workspaces-create-from.png)

![The repository picker open in the Create Workspace from dialog](images/workspaces-pick-create-from-project.png)

![The Branches tab with a New branch and an Open button](images/workspaces-create-from-branches.png)

| Tab | Searches | Notes |
| --- | --- | --- |
| **Pull requests** (**Merge requests** on GitLab) | The Project's open requests, by title, number or author | Needs a GitHub or GitLab remote. |
| **Branches** | The Project's branches, by name | Read from the checkout, so the list is instant and works offline. Branches only the remote has carry a **Remote** tag. |
| **Issues** | The issues the Project takes, by issue ID or title | GitHub and GitLab issues need that remote. Linear and Kaneo issues come from your connected accounts, and you can filter them by organization and project. See [Integrations](integrations.md). |

![The Issues tab with the Linear and Kaneo project filter open](images/workspaces-create-from-issues.png)

The selected row shows buttons that say what Enter does:

- **Create** cuts a new branch. It is the only choice for the default branch, an issue and a request from a fork.
- **Continue** takes an existing branch over, with its pull request. Use it to keep working on a branch that already exists. The Workspace adopts the branch and merges into the pull request's base.
- **New branch** cuts a new branch from this branch's latest commit. The Workspace merges back into that branch, so its diff and its pull request hold only the new work.
- **Open** appears instead of **Continue** when a live Workspace already has the branch. It opens that Workspace.

If the branch is checked out somewhere else, **Continue** is refused and the message says where: in another Workspace, in the Project's own folder, or in a path outside Ensemblr. Switch that folder to another branch, remove the worktree, or use **New branch**.

A request from a fork holds code that isn't yours, so **Create** asks first (**Run code from** the fork's repository?). The setup script, agents and terminals of the new Workspace run that code without a sandbox. After **Run it**, Ensemblr starts your own branch from the request's commits, and that branch gets a request of its own.

![The question Ensemblr asks before running code from a fork](images/workspaces-create-from-fork.png)

An issue gives the new Workspace its **Linked issue**. Ensemblr opens the Workspace with a first message drafted from the issue, which you can edit before sending. The title band shows the issue's ID, which opens it, and **Open Linked Issue** in the command palette does the same.

![The title band of a Workspace with its linked issue's ID](images/workspaces-linked-issue.png)

### What happens when a Workspace is created

1. Ensemblr adds the worktree and branch.
2. It copies in the files the Project's **Files to copy** setting names, which are ignored files from the checkout.
3. It records the Workspace and names it.
4. It starts the Project's setup script in the Dock.

If creation fails after git ran, Ensemblr removes the worktree and, if it cut the branch, the branch. See [The Dock, terminals and scripts](terminals.md) for setup scripts and `.ensemblr/settings.toml`.

## Manage Workspaces

### The sidebar

The sidebar lists Workspaces under their Projects. Above the Projects are **Board**, **History**, **Issues** (while a Linear or Kaneo account is connected, or a Project has a GitHub or GitLab repository) and **Needs you**, which appears while Workspaces wait for you and counts them. Pinned Workspaces have their own group. Each Workspace row has two lines: a status mark, the name and the change stats, then the branch. The second line also marks Child worktrees, a running script or terminal, and a Workspace that an [issue pickup](automations.md#issue-pickup) made. That mark's tooltip says **Started by pickup** and the pickup's name. Rows for Workspaces that are being created, archived, restored, deleted, moved or continued say so (**Creating…**, **Archiving…** and so on), and commands on them wait until the work ends.

![The sidebar with pinned Workspaces and Projects](images/workspaces-sidebar.png)

The search button, **Search Projects and Workspaces**, opens a filter field. It matches a Workspace's name, its branch or its Project's name, in any case.

![The sidebar's filter field holding "web", with the list narrowed to matching Workspaces](images/workspaces-sidebar-search.png)

Right-click a row, or select **More** on it, to open the Workspace menu. The Board's cards open the same menu. Press `Shift+F10` on a selected card for the keyboard route.

![The menu of a Workspace row in the sidebar](images/workspaces-row-menu.png)

| Item | What it does |
| --- | --- |
| **Open** | Opens the Workspace. |
| **Open in Editor** | Opens it in your primary app. See [Open in](#open-in). |
| **Open in…** | Opens it in an editor, terminal or file manager you choose. |
| **Pin** or **Unpin** | Moves the Workspace to the **Pinned** group at the top of the sidebar, or back. |
| **Rename…** | Opens **Rename Workspace**. A branch this Workspace made follows the new name. |
| **Change Base Branch…** | Picks the branch the Workspace merges into. |
| **Change Status** | A submenu that moves the Workspace to a Board column. |
| **Move to…** | Moves the Workspace to another Environment. |
| **Copy** | A submenu with **Branch Name** and **Path**. |
| **Repository** | A submenu with **Settings…**, **Automations…** and **Secrets…**, the Project's settings, automations and secrets. |
| **Archive…** | Archives the Workspace. |

![The Change Status submenu listing the five Board columns](images/workspaces-menu-status.png)

![The Copy submenu with Branch Name and Path](images/workspaces-menu-copy.png)

![The Repository submenu with Settings, Automations and Secrets](images/workspaces-menu-repository.png)

![The Rename Workspace dialog](images/workspaces-rename.png)

### Order

Drag a row to reorder it inside its group, either the **Pinned** group or its Project. Drag a Project header to reorder Projects. With the keyboard, select a row in the sidebar and press `⌥↑` or `⌥↓` on macOS, or `Alt+Up` or `Alt+Down` on Linux. The sidebar's order is a layout setting of the app, not something stored in the Workspace.

### Shortcuts

| Action | macOS | Linux |
| --- | --- | --- |
| New Workspace | `⌘N` | `Ctrl+N` |
| Create Workspace from… | `⇧⌘N` | `Ctrl+Shift+N` |
| Next Workspace | `⌥⌘↓` | `Ctrl+Alt+Down` |
| Previous Workspace | `⌥⌘↑` | `Ctrl+Alt+Up` |
| Jump to Needs You | `⌘J` | `Ctrl+J` |
| Toggle Sidebar | `⌘B` | `Ctrl+B` |
| Open in (primary target) | `⌘O` | `Ctrl+O` |

The full list is in [Settings, shortcuts and the command palette](settings.md).

### A missing worktree

If a worktree's folder disappears, the row and card read **Worktree missing**. The Workspace's banner offers **Restore**, which puts the worktree back on its branch, and an archive button.

![A Workspace whose worktree is missing, with Restore in the banner](images/workspaces-missing-worktree.png)

## The Board

Select **Board** in the sidebar to see every Workspace in five columns: **Backlog**, **In progress**, **In review**, **Done** and **Canceled**. A column is a Workspace's status. The Board lists Workspaces from every connected Environment. New Workspaces start in **In progress**.

![The Board with Workspaces in five columns](images/workspaces-board.png)

A card shows the status mark and name, the agent's last line (or the mark's name), the Project and branch, and the change stats. A card that needs you has a tinted edge. A Workspace that a pickup made has a mark before its Project, with the pickup's name when the card is wide enough.

To change a card's column, drag it to another column, or use **Change Status** in its menu. Dropping a card between two others puts it there. With the keyboard:

| Key | Action |
| --- | --- |
| Arrow keys | Select a card. |
| `⌥` with an arrow key on macOS, `Alt` with an arrow key on Linux | Move the selected card one column or one place. |
| `Enter` | Open the selected Workspace. |
| `Shift+F10` | Open the card menu. |

The toolbar has a **Filter cards** field, which matches name, branch and Project, and a Project facet that starts at **All Projects**. When the columns don't all fit, a **Columns** button lists them with their card counts, and picking one scrolls it into view. A narrower window folds the issue view, the team menu and that list into one **Filters** menu. When the window is narrow, the Board keeps at least three columns expanded and collapses **Canceled** first, then **Done**. A collapsed column still takes drops.

Once a pickup has made a Workspace, **Filters** has a **Workspaces** group. **Started by pickups** keeps only those Workspaces and hides tracker issues, and the button then reads **Filters: pickups**. **All** shows everything again.

![The Board filtered to Workspaces started by pickups, each marked with the pickup icon](images/workspaces-board-pickups.png)

![The Board's Project menu, open on All Projects](images/workspaces-board-facet.png)

![A narrow Board with the Filters menu open on the issue view, team and column choices](images/workspaces-board-filters.png)

![A narrow Board with no tracker issues, where the Filters menu holds only the column list](images/workspaces-board-columns.png)

Moving a card never changes git or the tracker. The Board writes nothing back to GitHub, GitLab, Linear or Kaneo. The exception is automatic: when a Workspace's pull request merges, close-out moves its card to **Done**. See [Review and pull requests](review.md).

### Issues in the Backlog

The Backlog also lists tracker issues that have no Workspace yet. The toolbar's issue view, team and sort controls apply only to them. The view menu picks the **Source**, the **Assignee** and **Sort by**, and a team menu narrows Linear issues. A refresh button next to **New Workspace** reads the issues again.

![The Backlog's issue view menu with Source, Assignee and Sort by](images/workspaces-board-issue-view.png)

![The Backlog's team menu](images/workspaces-board-team.png)

Right-click an issue card to open it in its tracker, or to choose **Create Workspace from Issue…** or **Dismiss from Backlog**. Pressing `Enter` on a selected issue, or double-clicking it, also creates a Workspace.

![An issue card's menu in the Backlog](images/workspaces-board-issue-menu.png)

Drag an issue to **In progress** to create a Workspace for it. If more than one Project takes the issue, Ensemblr asks which. Dragging an issue to **Canceled** dismisses it on this Machine, with an Undo.

![The question which repository an issue is for](images/workspaces-choose-repository.png)

An issue that a batch pickup gave to an agent stays in the Backlog until the agent moves it. Its card then names the Workspace that has it, as in **In Workspace warm-otter**, in place of the priority and assignee. Selecting the card opens that Workspace, on whichever Machine it is. You can't drag it into a second Workspace or create one from it, though you can still dismiss it from its menu.

![Backlog issue cards naming the Workspaces that have them, warm-otter and quiet-heron](images/workspaces-board-issue-held.png)

Which Linear and Kaneo issues a Project takes is set in **Settings**, under **Issues** in the Project's section. Each list there has **Add**, and your own choice is used instead of the repository's `settings.toml`. With nothing chosen or written there, a Project takes all issues from your connected accounts. See [Integrations](integrations.md) for connecting trackers.

![The Issues settings of a Project with its Linear and Kaneo links](images/workspaces-issue-links.png)

![Searching Linear teams and projects to add to a Project](images/workspaces-issue-links-add.png)

## Archive, restore and delete

### Archive

**Archive…** in the Workspace menu asks **Archive** and the Workspace's name, for example **Archive bach?**, and explains that the worktree is removed and History keeps the work.

![The Archive confirmation](images/workspaces-archive.png)

Archiving:


1. Stops the Workspace's Sessions, setup script, queued jobs and terminals, and discards its [Child worktrees](orchestration.md#child-worktrees-and-merge-back). Each child's work is kept under a snapshot ref, but its ignored files are lost.
2. Runs the Project's archive script, if it has one. A failed script shows a notice and does not stop the archive.
3. Saves the `.context/` folder and the copied files under `archived-contexts/` in the root folder.
4. Saves uncommitted and untracked work as a snapshot commit on a private ref, `refs/ensemblr/archived/<id>`.
5. Removes the worktree, once steps 3 and 4 have succeeded.

Other git-ignored files, such as an `.env` that **Files to copy** doesn't name, are deleted with the worktree and can't be restored.

The branch stays, unless the Project's **Delete the branch on archive** setting is on and the Workspace cut the branch. The remote branch is never deleted. A branch the Workspace adopted is always kept, and a notice says so.

The setting **Archive after merge** archives a Workspace when its pull request merges. It is off by default. It deletes ignored files the same way, with nothing to confirm. A merge that an agent starts never archives the Workspace.

### History

Archived Workspaces appear in **History**, newest first, with their Project, branch and what they changed. Pointing at a row shows **Restore**, **Delete** and a lock. Each row has a box to tick. **Select all** and the bar above the list act on ticked rows. **Lock against bulk delete** keeps a row from being ticked until you unlock it. A Project's **Workspace Archive** menu item narrows History to that Project, and **Show every Project** widens it again.

![History with two rows ticked, two locked and one showing its actions](images/workspaces-history.png)

Before you archive anything, History says **Nothing archived yet**.

![History with nothing archived](images/workspaces-history-empty.png)

![History narrowed to one Project, with Show every Project](images/workspaces-history-narrowed.png)

### Restore

Select **Restore** on an archived row. A row whose Workspace moved to another Environment asks first.

![The question whether to restore a copy of a Workspace that now lives on Studio server](images/workspaces-restore-copy.png)

Ensemblr puts the worktree back, checks the branch out where it was, restores the uncommitted work as unstaged changes, copies `.context/` and the kept files back, and runs the setup script again. If the archive deleted the branch, it is recreated from the snapshot.

If the branch moved since the archive, Ensemblr cannot put the changes back on top of it. It keeps them under a separate ref until the Workspace is deleted and shows a notice.

### Delete

**Delete** on an archived row asks **Delete** and the name, for example **Delete bach?** Its archived work, its worktree and the branch it made go for good. A branch the Workspace adopted stays. With several rows ticked, the button reads **Delete** and the count, for example **Delete 3**, and deletes them after one confirmation.

![The confirmation to delete one archived Workspace](images/workspaces-delete-one.png)

![Three rows ticked in History and the confirmation to delete 3 Workspaces](images/workspaces-delete-many.png)

## Move a Workspace to another Environment

**Move to…** sends a Workspace to another Environment, with its files, unpushed commits and Sessions. The dialog, titled **Move** and the Workspace's name, lists the Environments and greys out the ones that cannot be reached. Environments and the Fleet are covered in [Environments and the Fleet](environments.md).

![The Move dialog choosing a target Environment](images/workspaces-move-dialog.png)

Before you confirm, Ensemblr checks what can move and shows how much will:

- The Project needs a remote, so the target can clone it.
- The Workspace can be at most 4 GiB. The dialog gives the size of a larger one. If a Move reaches the limit only once it is running, the message also names the largest parts.
- Running work blocks a Move. The dialog lists what to wait for: a running turn, queued messages, a running script, or a Compute queue job.
- Live Child worktrees block a Move, because a child's folder and branch don't travel. Merge or discard them first. See [Orchestration](orchestration.md#child-worktrees-and-merge-back).
- The target must have room. A Move is refused when the target's branch has commits this Workspace lacks, or when the branch is checked out there.
- A Harness the Workspace's Sessions use must be installed and signed in on the target, or those Sessions cannot continue there. This warns and does not block.

Open terminals close. Files that git ignores don't move and are deleted on this computer, except `.context/`, which moves, and those that **Files to copy** covers, which the [archive](#archive) here keeps. Copy anything else you need first. The row and card show progress as **Moving to** and the target's name (for example **Moving to Studio…**) with its step: checking, cloning the Project, packing, sending, unpacking, archiving here, going live. The **Cancel the Move** icon on the Board card stops it, and the Workspace stays where it was, until the Move reaches **Archiving here**. From that step on there is no icon, and the Move can only finish. When the Move finishes, the copy left behind is archived, and History shows it as **Moved to** and the target's name. A Move that waits for the target shows in **History** as **Move waiting** with **Retry**. The full walkthrough is under [Move a Workspace](environments.md#move-a-workspace).

![The Board and sidebar while a Workspace is moving](images/workspaces-move-progress.png)

## Linked directories

A linked directory is a folder outside the Workspace that one Session can read. Links belong to the Session, not the Workspace, and each machine keeps its own paths.

In the composer, the **Add Folder** button opens a menu with **Attach Folder…** and **Link Directory…**, plus a **Recent** list of directories you linked lately. Linked folders then show in a **Linked** row, with an **Unlink** button on each.

- A Session can link 16 directories at most.
- The path must be absolute, must exist, must be a folder, and cannot be the whole disk or a folder inside the Workspace, which the agent reads already.
- Linked directories are read only for the agent's file tools. A shell command can still write there unless your Permission mode asks first.
- A change applies on the next send, and the row says **Applies on the next send** while a turn runs.

Claude Code receives them as extra directories. Codex, Pi and Muse Code learn about them through the instructions Ensemblr sends with each turn. See [Sessions](sessions.md) for the composer.

## Open in

The **Open in** button sits in the title band while a Workspace shows. Its icon is the app you used last. Select it to open the Workspace folder in that app, or press `⌘O` on macOS or `Ctrl+O` on Linux. The chevron, **Open in another app**, opens a menu of every app found. Keys 1 to 9 pick a target from the menu. The menu also has **Copy Path** and **Look for Apps Again**. If nothing is found, it says **No editor, terminal or file manager found**.

![The Open in menu listing editors and terminals](images/workspaces-open-in.png)

On macOS, Ensemblr looks for a fixed set of editors, terminals and Finder; the list is under **Open in** in [Settings, shortcuts and the command palette](settings.md#open-in). On Linux it reads the desktop entries installed on the system and sorts them into editors, terminals and file managers.

A Workspace on another Environment opens over SSH in Visual Studio Code, Visual Studio Code Insiders, Cursor or Zed, using your own SSH setup. A folder on another computer cannot be shown in this computer's file manager.

## Child worktrees

A Workspace can also hold Child worktrees: extra worktrees cut from the root worktree's HEAD for one stream of agent work, which merge back into the root worktree's branch. They are mostly used by orchestrating agents. A child's `.context/` is a link to the Workspace's `.context/`, so its scratch files are the root's, at the root's path. See [Orchestration](orchestration.md).

## See also

- [Sessions](sessions.md): Sessions and the composer.
- [Automations](automations.md): work a Project starts by itself, such as issue pickup.
- [Review and pull requests](review.md): the Changes panel, pull requests and close-out.
- [The Dock, terminals and scripts](terminals.md): the Dock, setup scripts and `.ensemblr/settings.toml`.
- [Integrations](integrations.md): GitHub, GitLab, Linear and Kaneo.
- [Orchestration](orchestration.md): Child worktrees and Merge back.
- [Environments](environments.md): Environments and the Fleet.
- [Settings, shortcuts and the command palette](settings.md): Git settings, shortcuts and Open in.
