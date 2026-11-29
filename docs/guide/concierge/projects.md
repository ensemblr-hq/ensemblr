# Projects, Folders and files

This page covers what Concierge keeps around your Tasks: Projects, the Folders you give a Task access to, a Project's Instructions and Memory, Skills, and the files a Task makes (Scratch, Outputs and Work files).

## Projects

A Project is a named group of Tasks that share Folders, Instructions and Memory. A Task in a Project gets all three and can still attach Folders of its own. Projects are optional: a Task can stand alone.

### Create a Project

1. In the sidebar, click the plus beside **Projects**, or open the menu beside **New Chat** and choose **New Project**.
2. Type a name in the box that appears (**Name the Project**) and press Enter.

If you are signed in to more than one Account, a line under the box says which Account the Project goes in (for example **In ada.lovelace@lovelace-labs**). Click that line to move the Project to the next Account. See [Machines and Accounts](machines.md).

![The sidebar with a new Project being named](images/projects-new-project.png)

### Work in a Project

- Click a Project in the sidebar to open its screen. The chevron folds or unfolds the Tasks under it.
- Click the plus on a Project's row, or **New Task** on its screen, to start a Task with the Project's Folders and Instructions.
- Drag a Task onto a Project, or use **Move to Project** in the Task's menu, to move it in. **No Project** (or **Remove from Project** on a Task) takes it out. A Task that is working moves when its turn ends.
- A Project's menu (the **Project actions** button on its row) has **Open Project**, **Connectors…**, **Instructions**, **Attach Folder**, **Attach Folder Read Only** and **Move to…**.

### The Project screen

The screen shows the Project's name, which you edit in place, **New Task**, and a line counting its Folders, Tasks and Automations. Its tabs are below. `⌘1` to `⌘8` on macOS and `Ctrl+1` to `Ctrl+8` on Linux open them in this order. The eighth, **Ensemblr**, appears only where Ensemblr has run, and `⌘8` or `Ctrl+8` does nothing without it.

| Tab | What it holds |
| --- | --- |
| **Tasks** | The Project's Tasks, most recently active first. **Show archived** adds the archived ones. |
| **Outputs** | The files its Tasks made or changed. |
| **Folders** | The Folders every Task in the Project gets. |
| **Automations** | The Automations that run in the Project. See [Automations](automations.md). |
| **Instructions** | The Project's standing guidance. |
| **Memory** | What its Tasks remember. |
| **Connectors** | The Project's Connectors. See [Connectors](connectors.md). |
| **Ensemblr** | A setting for the Project's Tasks, which also needs a linked Ensemblr Project. See [Connectors](connectors.md). |

The menu beside **New Task** has **Rename** and **Delete…**. Deleting a Project deletes its Instructions and its Memory. Its Tasks stay, outside any Project. Concierge refuses to delete a Project while any Automation is assigned to it, enabled or not: move the Automation to another Project, or delete it, first.

## Folders

A Folder is a directory on your computer that you have given a Task access to. Each Folder is **Read and write** or **Read only**. A Task with a Folder attached is a Cowork task; see [Tasks](tasks.md).

A Folder is a path on the Machine that attached it. Another Machine of your Account maps the Folder to a path of its own, or runs the Task without it.

### Attach a Folder

- To a Task: click **Add Folder** in the Task's context line, then choose a directory.
- To every Task in a Project: open the Project's **Folders** tab and click **Attach Folder**, or use **Attach Folder** in the Project's menu in the sidebar. A Task gets the Project's Folders on top of any it attached itself.

A Folder can't go along with one message. Attach it to the Task instead.

![The Folders tab of a Project, with one Read and write Folder](images/projects-folders.png)

### Read only Folders

A **Read only** Folder is one Claude can read and never change, through its tools or a shell. Claude reaches attached Folders, Read only or not, from Folder access up. A Sandboxed Task doesn't reach its attached Folders; they stay attached and come back in reach when you raise the level (see [Access levels](access.md)). One exception applies at every level that reaches Folders: what the Task itself must write, namely its Scratch, the Project directory, the Project's Memory and any Folder that isn't Read only, stays writable even when it sits inside a Read only Folder. At Full access the agent's own state is writable there too. A Folder is **Read and write** unless its Project or its Task made it Read only.

- To attach a Folder as Read only, use the arrow beside the attach button or **Attach Folder Read Only** in the Project's menu.
- To change a Folder's mode, click its button (the folder icon, or a lock when it is Read only; tooltip **Read and write or read only**) or, on a Project's **Folders** tab, its mode menu. Choose **Read and write** ("The agent can read and change the files in it.") or **Read only** ("The agent can read the files in it but not change them.").
- A Task can make one of its Project's Folders Read only for itself. It can't make a Folder that the Project keeps Read only writable; the menu says **The Project keeps this Folder read only.**

Each change shows as a line in the Task's history.

### Folders on another Machine

A Folder that this Machine hasn't mapped shows **Not on this Machine**, with **Attached on** and the Machine's name if it came from another one. The Composer warns that a Folder isn't on this Machine and offers **Map…** (choose where the Folder is here) or **Send without it**.

On a Folder's chip, **Forget mapping** forgets its path on this Machine. On a Project's **Folders** tab, **Map…** does the same job as the Composer button.

### Detach a Folder

**Detach** on a Project's **Folders** tab takes the Folder away from the Project's Tasks. The dialog says how many Tasks lose access. A Task that is working keeps the Folder until its next message. Nothing is deleted: the directory and its files stay where they are. On a Task, the detach button on a Folder's chip removes it from that Task only.

## Instructions

Instructions are standing guidance that every Task of a Project follows, on every agent: Claude Code, Codex and Pi. They are the Project's `CLAUDE.md`.

Open the Project's **Instructions** tab (or **Instructions** in its sidebar menu) to read them. Click **Edit in editor** to change them in your own editor. A long file shows only its start; **Edit in editor** opens all of it.

![The Instructions tab showing a Project's guidance](images/projects-instructions.png)

## Memory

Memory is what the Tasks of a Project have learned and keep for the next ones. Tasks save what they learn as they work, whichever agent ran them, and every agent reads it. A Task outside a Project has no Memory.

Memory is one Markdown file per thing remembered, plus an index. The **Memory** tab lists the **Index** first, then the files by name, each with its description. To remove one, click its trash icon and confirm. Tasks in the Project stop remembering it, and its line in the index goes with it. This can't be undone. You can't delete the index from this tab.

Renaming a Project keeps its Memory.

![The Memory tab with an index and two files](images/projects-memory.png)

## Skills

A Skill is a set of instructions for a kind of work, written as a `SKILL.md`, which an agent loads when the work comes up. A Concierge Skill is one of Concierge's own: every new Task gets it, on every agent, next to that agent's own skills. Concierge Skills belong to an Account and reach its other Machines. Skills are not part of a Project.

Manage them in **Settings**, under **Skills**:

- **New Skill** opens an editor for the whole `SKILL.md`. The `name:` in the front matter names the Skill, and `description:` says when an agent should use it.
- Each Skill has an on and off switch (new Tasks get the ones that are on), **Edit**, **Delete…** and **Move to Account…**. Deleting stops new Tasks from getting it on every Machine of your Account and can't be undone.
- **Each agent's own skills** lists what Claude Code, Codex and Pi keep themselves, with the folders they look in. Concierge only lists them; add or remove them in the agent.

A file in a Task can become a Skill: right-click a `SKILL.md` and choose **Add to Skills…**. Below Full access, a Task leaves new Skills in its Scratch for you to add this way.

## Scratch

Every Task gets a private directory, its Scratch, for the files it makes. It isn't a Folder, because you never granted it. Attachments you add to a message are copied into it, so Claude can read them at every Access level.

Click the Open button at the top right of the Task's header (**Open Scratch**) to see it in your file manager. The arrow beside it (**Open a Folder of this Task**) opens the Task's other places. In a Project's Task, **Open Project Directory** in the Task's menu opens the directory Concierge keeps for the Project.

In the Composer, typing `@` searches files and labels each match with where it was found: **Folder**, **Project**, **Scratch**, **Output** or **Home**.

## Outputs

An Output is a file that a Task created or changed. Outputs show up in two places.

**In a Task.** Under an answer, files the Task made or changed appear as cards labeled **Created** or **Changed**, or **Missing** if the file is gone. The **Outputs** panel in the Task's header lists them all. Click **Show Outputs** or **Hide Outputs**, or use the shortcut **Show or hide Outputs** (`⌥⌘B` on macOS, `Ctrl+Alt+B` on Linux; change it in **Settings** under **Hotkeys**).

![Three files created by a Task, shown under its answer](images/projects-task-outputs.png)

**In a Project.** The **Outputs** tab lists every Output of the Project's Tasks, the most recently changed first, with the Task that made it and when. Click the Task's title to open the Task.

![The Outputs tab of a Project](images/projects-outputs.png)

An Output on another Machine shows **On** and that Machine's name. Read failures on any of these lists show **Try again**.

### The file menu

Right-click a file in either list for its menu:

| Item | What it does |
| --- | --- |
| **Open** | Opens the file in its default app. |
| **Show in Folder** | Opens its folder with the file selected. |
| **Open With…** | Asks which app to open it in. |
| **Copy Path** | Copies the file's path. |
| **Copy Image** | Copies a picture itself. |
| **Add to Skills…** | Shown for a `SKILL.md`. |

Items are greyed out and the menu says **This file is no longer on disk** when the file is gone.

![The file menu](images/projects-file-menu.png)

## Work files

A Work file is a file a Task created or changed in a hidden folder (one whose name starts with a dot), or in a `node_modules` or `__pycache__` folder, of its Scratch or one of its Folders. Most are in the Scratch's `.work` folder, where Claude keeps snapshots, logs and one-off scripts only it needs.

A Work file isn't an Output. The history leaves it out, and the Outputs panel lists it apart, folded, under **Work files** with a count. Its tooltip says what it holds: files the agent kept for itself, such as snapshots and logs. A Folder you keep in a hidden directory still has Outputs: only hidden folders below the Folder or Scratch count.

## See also

- [Tasks](tasks.md): Chats, Cowork tasks and the Composer.
- [Access levels and the sandbox](access.md): what a Task can reach, and Read only at each level.
- [Connectors](connectors.md): a Project's Connectors and its Ensemblr setting.
- [Automations](automations.md): Automations that run in a Project.
- [Machines and Accounts](machines.md): mapping Folders and syncing Projects.
