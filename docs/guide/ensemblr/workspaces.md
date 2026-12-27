# Projects and Workspaces

A Project is a codebase Ensemblr tracks. A Workspace is one stream of work on a Project, with its own git worktree and branch. This page covers how to add a Project, how to create a Workspace from a branch, a pull request or an issue, how to manage and archive Workspaces, how the Board and Moves work, and how to link a directory or open a Workspace in another app.

## Projects

A Project is a git repository that Workspaces are cut from. You add one in any of three ways, from the **New Project** button at the top of the sidebar or from the File menu:

- **Open Project…** picks a folder on disk. The folder must be the root of a git checkout. Ensemblr opens it in place and does not copy it.
- **Open GitHub Project…** opens the **Clone GitHub repo** dialog. Search your repositories, or paste `owner/name` or a URL, choose a **Location**, and select **Clone repo**. The first Workspace opens when the clone finishes.
- **Quick Start…** opens **Create Project**. Enter a **Project name**, a **Parent folder** and, if you are signed in to GitHub, a **GitHub owner**. Ensemblr creates a local folder and initializes a git repository in it.

![The Clone GitHub repo dialog](images/workspaces-github-clone.png)

Clones go in the `repos/` folder under Ensemblr's root folder. Worktrees go in `workspaces/<project>/`. On the Release channel the root folder is `~/Ensemblr` by default.

If one Project is cloned on several Environments, the app shows the clones with the same git remote as one Project. See [Environments, the Fleet and the move from Ensemblr 0.2](environments.md).

Each Project has a header in the sidebar. Right-click it to open its menu:

| Item | What it does |
| --- | --- |
| **New Workspace** | Creates a Workspace from the Project's default branch. |
| **Create Workspace from…** | Opens the dialog described below. |
| **Workspace Archive** | Opens History narrowed to this Project. |
| **Repository Settings** | Opens the Project's settings. See [Settings, shortcuts and the command palette](settings.md). |
| **Delete Repository…** | Makes Ensemblr forget the Project. |

Deleting a Project never touches files. The folder and everything in it stay on disk. Ensemblr refuses the deletion while the Project has a live Workspace or a locked archived one: archive or unlock those first. Archived Workspaces of the Project are removed along with it.

One deletion removes every clone with the same `origin` on the computers the app is connected to, and their archived Workspaces with them. The dialog won't delete while any of them still has live or locked Workspaces of the repository. A computer that can't be reached keeps it, and it shows in the list again once that computer is back. If removing it fails on one computer, a message names that computer and says why. `ensemblr project remove` removes only the Project you name, on the computer you run it on.

## Workspaces

A Workspace has a root worktree, a folder with its own checkout, and everything that belongs to it: [Sessions](sessions.md), terminals and a review path. It lives on one Environment.

### Branches

Two branches matter for a Workspace, and they are different things.

| Branch | Meaning |
| --- | --- |
| Owned branch | The branch checked out in the root worktree. The Workspace either cut it fresh or adopted one that already existed. |
| Base branch | The branch the Workspace merges into. The diff compares against it, and a new pull request opens into it. |

A Workspace never deletes or renames a branch it did not cut. When you rename a Workspace, only a branch it cut follows the new name.

The title band shows the Base branch as a chip such as `into main`. Select the chip, or choose **Change Base Branch…** from the Workspace menu, to search the Project's branches and pick another. Changing the Base branch leaves the worktree as it is. A Workspace can also have no Base branch, in which case the chip reads **No base branch**.

A branch can be checked out in only one worktree at a time. If you try to adopt a branch that another worktree holds, Ensemblr refuses before git runs and says where the branch is checked out.

### Names

A new Workspace that Ensemblr cuts gets a placeholder name taken from a list of composers, such as Bach or Saint-Saëns. The placeholder's plain spelling, such as `saint-saens`, also names the worktree folder, and the folder never changes. Your first message and the Session's generated title can give the Workspace a better name. Once you rename it yourself, the name is yours and automatic naming stops. The setting **Let agents name the Workspace and branch** controls whether agents may rename the Workspace and its branch once they know what the work is.

A cut branch is named after the Workspace, behind a prefix. By default the prefix is your GitHub username and a slash. The Git settings let you change the prefix per Project, with **Branch prefix**.

A Workspace name can hold letters and digits from any alphabet, accents included, spaces, apostrophes, dots, dashes and underscores. Other symbols are refused. A blank name, or one made only of spaces, is refused too. It cannot start with a dot, and can be 64 characters at most. The branch leaves accents and apostrophes out: a Workspace named Dvořák gets the branch `dvorak` behind its prefix.

## Create a Workspace

### From the default branch

Choose **New Workspace** from the File menu, press `⌘N` on macOS or `Ctrl+N` on Linux, or use the **+** on a Project's header. The Board toolbar has a **New Workspace** button too. The shortcut and the toolbar button use the selected Workspace's Project, or the first Project when none is selected. Ensemblr fetches the default branch, cuts a new branch from it and selects the new Workspace.

A Project makes one Workspace at a time. If you ask for another while one is being made, Ensemblr asks you to try again in a moment.

### From a branch, pull request or issue

To pick a starting point, open **Create Workspace from…** from a Project's header, from the File menu, or with `⇧⌘N` on macOS or `Ctrl+Shift+N` on Linux. The dialog has three tabs, each with a search field.

![The Create Workspace from dialog on its Pull requests tab](images/workspaces-create-from.png)

| Tab | Searches | Notes |
| --- | --- | --- |
| **Pull requests** | The Project's open pull requests, by title, number or author | Needs a GitHub remote. A pull request from a fork has no button, because a Workspace cannot adopt it. |
| **Branches** | The Project's branches, by name | Read from the checkout, so the list is instant and works offline. Branches only the remote has carry a **Remote** tag. |
| **Issues** | The issues the Project takes, by number, title or description | GitHub issues need a GitHub remote. Linear issues come from your connected Linear account. See [Integrations](integrations.md). |

The selected row shows buttons that say what Enter does:

- **Create** cuts a new branch. It is the only choice for the default branch and for an issue.
- **Continue** takes an existing branch over, with its pull request. Use it to keep working on a branch that already exists. The Workspace adopts the branch and merges into the pull request's base.
- **New branch** cuts a new branch from this branch's latest commit. The Workspace merges back into that branch, so its diff and its pull request hold only the new work.
- **Open** appears instead of **Continue** when a live Workspace already has the branch. It opens that Workspace.

If the branch is checked out somewhere else, **Continue** is refused and the message says where: in another Workspace, in the Project's own folder, or in a path outside Ensemblr. Switch that folder to another branch, remove the worktree, or use **New branch**.

An issue gives the new Workspace its **Linked issue**. Ensemblr opens the Workspace with a first message drafted from the issue, which you can edit before sending. The Workspace menu has **Open Linked Issue** for Workspaces created this way.

### What happens when a Workspace is created

1. Ensemblr adds the worktree and branch.
2. It copies in the files the Project's **Files to copy** setting names, which are ignored files from the checkout.
3. It records the Workspace and names it.
4. It starts the Project's setup script in the Dock.

If creation fails after git ran, Ensemblr removes the worktree and, if it cut the branch, the branch. See [The Dock, terminals and scripts](terminals.md) for setup scripts and `.ensemblr/settings.toml`.

## Manage Workspaces

### The sidebar

The sidebar lists Workspaces under their Projects. Above the Projects are **Board**, **History**, **Linear** (while a Linear account is connected) and **Needs you**, which counts Workspaces waiting for you. Each Workspace row has two lines: a status mark, the name and the change stats, then the branch. Rows for Workspaces that are being created, archived, restored, deleted, moved or continued say so (**Creating…**, **Archiving…** and so on), and commands on them wait until the work ends.

![The menu of a Workspace row in the sidebar](images/workspaces-row-menu.png)

The search button, **Search Projects and Workspaces**, opens a filter field. It matches a Workspace's name, its branch or its Project's name, in any case.

Right-click a row, or select **More** on it, to open the Workspace menu. The Board's cards open the same menu. Press `Shift+F10` on a selected card for the keyboard route.

| Item | What it does |
| --- | --- |
| **Open** | Opens the Workspace. |
| **Open in** | Opens it in an editor, terminal or file manager. See below. |
| **Pin** or **Unpin** | Moves the Workspace to the **Pinned** group at the top of the sidebar, or back. |
| **Rename…** | Opens **Rename Workspace**. A branch this Workspace made follows the new name. |
| **Change Base Branch…** | Picks the branch the Workspace merges into. |
| **Change Status** | Moves the Workspace to a Board column. |
| **Move to…** | Moves the Workspace to another Environment. |
| **Copy** | A submenu with **Branch Name** and **Path**. |
| **Repository** | A submenu with **Settings…** and **Secrets…**, the Project's settings and secrets. |
| **Archive…** | Archives the Workspace. |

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

## The Board

Select **Board** in the sidebar to see every Workspace in five columns: **Backlog**, **In progress**, **In review**, **Done** and **Canceled**. A column is a Workspace's status. The Board lists Workspaces from every connected Environment. New Workspaces start in **In progress**.

![The Board with Workspaces in five columns](images/workspaces-board.png)

A card shows the status mark and name, the agent's last line (or the mark's name), the Project and branch, and the change stats. A card that needs you has a tinted edge.

To change a card's column, drag it to another column, or use **Change Status** in its menu. Dropping a card between two others puts it there. With the keyboard:

| Key | Action |
| --- | --- |
| Arrow keys | Select a card. |
| `⌥` with an arrow key on macOS, `Alt` with an arrow key on Linux | Move the selected card one column or one place. |
| `Enter` | Open the selected Workspace. |
| `Shift+F10` | Open the card menu. |

The toolbar has a **Filter cards** field, which matches name, branch and Project, and a Project facet that starts at **All Projects**. A narrow window folds the facets into a **Filters** menu and shows a **Columns** navigator for jumping between columns. When the window is narrow, the Board keeps at least three columns expanded and collapses **Canceled** first, then **Done**. A collapsed column still takes drops.

Moving a card never changes git or the tracker. The Board writes nothing back to GitHub or Linear. The exception is automatic: when a Workspace's pull request merges, close-out moves its card to **Done**. See [Review and pull requests](review.md).

### Issues in the Backlog

The Backlog also lists tracker issues that have no Workspace yet. The toolbar's issue view, team and sort controls apply only to them. See [Integrations](integrations.md) for connecting trackers. Drag an issue to **In progress**, **In review** or **Done** to create a Workspace for it. If more than one Project takes the issue, Ensemblr asks which. Dragging an issue to **Canceled** dismisses it on this Machine, with an Undo.

## Archive, restore and delete

### Archive

**Archive…** in the Workspace menu asks **Archive** and the Workspace's name, for example **Archive bach?**, and explains that the worktree is removed and History keeps the work. Archiving:

1. Runs the Project's archive script, if it has one. A failed script shows a notice and does not stop the archive.
2. Stops the Workspace's Sessions, setup script, queued jobs and terminals.
3. Saves the `.context/` folder and the copied files under `archived-contexts/` in the root folder.
4. Saves uncommitted and untracked work as a snapshot commit on a private ref, `refs/ensemblr/archived/<id>`.
5. Removes the worktree.

Only after all of that is kept does the worktree go. The branch stays, unless the Project's **Delete the branch on archive** setting is on and the Workspace cut the branch. The remote branch is never deleted. A branch the Workspace adopted is always kept, and a notice says so.

The setting **Archive after merge** archives a Workspace when its pull request merges. It is off by default.

### History

Archived Workspaces appear in **History**, newest first, with their Project, branch and what they changed. Each row has a box to tick. **Select all** and the bar above the list act on ticked rows. A Project's **Workspace Archive** menu item narrows History to that Project, and **Show every Project** widens it again.

![History listing archived Workspaces](images/workspaces-history.png)

### Restore

Select **Restore** on an archived row. Ensemblr puts the worktree back, checks the branch out where it was, restores the uncommitted work as unstaged changes, copies `.context/` and the kept files back, and runs the setup script again. If the archive deleted the branch, it is recreated from the snapshot.

If the branch moved since the archive, Ensemblr cannot put the changes back on top of it. It keeps them under a separate ref until the Workspace is deleted and shows a notice.

### Delete

**Delete…** on an archived row asks **Delete** and the name, for example **Delete bach?** Its archived work, its worktree and the branch it made go for good. A branch the Workspace adopted stays. With several rows ticked, the button reads **Delete** and the count, for example **Delete 3**, and deletes them after one confirmation.

## Move a Workspace to another Environment

**Move to…** sends a Workspace to another Environment, with its files, unpushed commits and Sessions. The dialog, titled **Move** and the Workspace's name, lists the Environments and greys out the ones that cannot be reached. Environments and the Fleet are covered in [Environments, the Fleet and the move from Ensemblr 0.2](environments.md).

![The Move dialog choosing a target Environment](images/workspaces-move-dialog.png)

Before you confirm, Ensemblr checks what can move and shows how much will:

- The Project needs a remote, so the target can clone it.
- The Workspace can be at most 4 GiB. Larger ones are refused, and the dialog names the biggest parts.
- Running work blocks a Move. The dialog lists what to wait for: a running turn, queued messages, a running script, or a job in the compute queue.
- Live Child worktrees block a Move, because a child's folder and branch don't travel. Merge or discard them first. See [Orchestration](orchestration.md#child-worktrees-and-merge-back).
- The target must have room. A Move is refused when the target's branch has commits this Workspace lacks, or when the branch is checked out there.
- A Harness the Workspace's Sessions use must be installed and signed in on the target, or those Sessions cannot continue there. This warns and does not block.

Terminals, running processes and gitignored files stay behind. The row and card show progress as **Moving to** and the target's name (for example **Moving to Studio…**) with its step: checking, cloning the Project, packing, sending, unpacking, archiving here, going live. A Cancel icon stops the Move and leaves the Workspace as it was, but only until the last two steps, archiving here and going live, begin. From then on the Cancel icon is disabled and the Move can only finish. When the Move finishes, the copy left behind is archived, and History shows it as **Moved to** and the target's name. If the target is not ready yet, the row shows **Waiting for** the target **to finish the Move**, with **Retry**. The full walkthrough is under [Move a Workspace](environments.md#move-a-workspace).

## Linked directories

A linked directory is a folder outside the Workspace that one Session can read. Links belong to the Session, not the Workspace, and each machine keeps its own paths.

In the composer, the **Add Folder** button opens a menu with **Attach Folder…** and **Link Directory…**, plus a **Recent** list of directories you linked lately. Linked folders then show in a **Linked** row, with an **Unlink** button on each.

- A Session can link 16 directories at most.
- The path must be absolute, must exist, must be a folder, and cannot be the whole disk or a folder inside the Workspace, which the agent reads already.
- Linked directories are read only for the agent's file tools. A shell command can still write there unless your Permission mode asks first.
- A change applies on the next send, and the row says **Applies on the next send** while a turn runs.

Claude Code receives them as extra directories. Codex and Pi learn about them through the instructions Ensemblr sends with each turn. See [Sessions](sessions.md) for the composer.

## Open in

The **Open in** button sits in the title band while a Workspace shows. Its icon is the app you used last. Select it to open the Workspace folder in that app, or press `⌘O` on macOS or `Ctrl+O` on Linux. The chevron, **Open in another app**, opens a menu of every app found. Keys 1 to 9 pick a target from the menu. The menu also has **Copy Path** and **Look for Apps Again**. If nothing is found, it says **No editor, terminal or file manager found**.

![The Open in menu listing editors and terminals](images/workspaces-open-in.png)

On macOS, Ensemblr looks for a fixed set of editors, terminals and Finder; the list is under **Open in** in [Settings, shortcuts and the command palette](settings.md#open-in). On Linux it reads the desktop entries installed on the system and sorts them into editors, terminals and file managers.

A Workspace on another Environment opens over SSH in Visual Studio Code, Visual Studio Code Insiders, Cursor or Zed, using your own SSH setup. A folder on another computer cannot be shown in this computer's file manager.

## Child worktrees

A Workspace can also hold Child worktrees: extra worktrees cut from the root worktree's HEAD for one stream of agent work, which merge back into the root worktree's branch. They are mostly used by orchestrating agents. A child's `.context/` is a link to the Workspace's `.context/`, so its scratch files are the root's, at the root's path. See [Orchestration](orchestration.md).

## See also

- [Sessions](sessions.md): Sessions and the composer.
- [Review and pull requests](review.md): the Changes panel, pull requests and close-out.
- [The Dock, terminals and scripts](terminals.md): the Dock, setup scripts and `.ensemblr/settings.toml`.
- [Integrations](integrations.md): GitHub and Linear.
- [Orchestration](orchestration.md): Child worktrees and Merge back.
- [Environments, the Fleet and the move from Ensemblr 0.2](environments.md): Environments and the Fleet.
- [Settings, shortcuts and the command palette](settings.md): Git settings, shortcuts and Open in.
