# Connectors

A Connector gives a Task tools it doesn't have on its own: your mail, a chat service, a file server, a program on your computer. This page covers the three kinds of Connector, the three settings each one can have, where you change them, and the Ensemblr Bridge, which lets a Task work with Ensemblr on the same computer.

## What a Connector is

A Connector is an MCP server that Claude Code would load in a Task. It can come from claude.ai, from a plugin, from your own Claude Code settings, or from a Project's `.mcp.json`. If you use Codex, each app on your Codex account is a Connector too, named `Codex <app>`, and only a Codex Task gets it.

Codex, Pi and Muse Code don't load Claude Code's Connectors. They load the MCP servers in their own settings, which this list doesn't show and which run inside the Task's sandbox when it has one. If one has the same name as a Connector here that is **Ask first** or **Off**, that setting applies to its calls: Concierge asks about each, or refuses it.

Concierge learns your Connectors from Claude Code itself. Settings lists them once a Task has started and its agent has reported them. Until then the list says "Your Connectors show here once a Task has started and its agent has listed them." Without Claude Code installed, Claude Code's own Connectors and the claude.ai ones stay off, and Settings says so.

In Settings, each row shows the Connector's name, a status dot, its status, its kind and how many tools it offers. Where the Connector comes from (a plugin, claude.ai or Codex) appears when you open the row. The lists for a Project, an Automation or a Task show the kind as an icon, the name, where it comes from, and the status only when the Connector isn't connected.

| Status | Meaning |
| --- | --- |
| **Connected** | The Connector started and reported its tools. |
| **Starting** | The Connector is still starting. |
| **Needs sign-in** | The Connector needs you to sign in. Sign in with `/mcp` in Claude Code. A Codex app asks for `codex login`. |
| **Didn't start** | The Connector failed to start. Concierge tries again with the next Task. |
| **Turned off in Claude Code** or **Turned off in Codex** | The agent itself turned it off. |

Open a row to see its tools. A tool that only reads carries a **Read-only** tag, and one that can delete things carries **Can delete**. **Technical details** shows where the Connector runs or lives.

When a Connector fails to start in a Task, the notice in the Task's history links to this section. The Connectors it names are opened and tinted.

![The Connectors list in Settings with the n8n-mcp row opened and tinted, showing Didn't start and Technical details](images/connectors-settings-pointed.png)

## The three kinds

Every Connector is one of three kinds, which its row names or shows as an icon.

- **Online service**: a Connector on another host, reached over the network. Every Connector claude.ai provides is an Online service.
- **App on this computer**: a Connector an app runs on your computer and offers on its loopback address, such as Mailspring's.
- **Program on this computer**: a Connector Claude Code starts as a program.

A Program on this computer needs more care than the other two. When it is **Allowed**, Concierge runs it outside a Claude Code Task's sandbox, with your permissions, so a Task at any Access level can use it to reach your files. Its row carries a warning while it isn't Off: "Runs on this computer with your permissions. Tasks at any Access level can use it to reach your files." Set a Program to Allowed only when you trust it. **Ask first** doesn't host it (see below).

## Allowed, Ask first and Off

Each Connector has one setting.

| Setting | What the Task gets |
| --- | --- |
| **Allowed** | The agent uses the Connector, and the Task's Approval mode applies to its tools like to any other tool. |
| **Ask first** | Every call to the Connector's tools asks you first, even in Auto and Never ask. |
| **Off** | The agent doesn't get the Connector. It doesn't start, and its tools are gone. |

An allowed Connector works at every Access level. Concierge gives the Task's sandbox what the Connector needs: the Online service's host, or the port of the App on this computer. You never type a host, a path or a port. Access levels are described in [access.md](access.md).

Under **Settings** → **Network**, the **Connectors** section lists the hosts each Connector reaches.

![The Network section of Settings with refused hosts, your own hosts, each Connector's hosts and the built-in hosts](images/connectors-network-settings.png)

Ask first on a Program on this computer leaves the program in the Task's own environment: inside the sandbox below Full access, and with no sandbox at Full access unless the Task has paths to keep read only: a Read only Folder, the Workspaces of a Linked Ensemblr Project it reads, or, where Ensemblr is installed, Ensemblr's own folder (see [Access](access.md)). Concierge asks before each call Claude makes to its tools. Anything else running in that environment could still reach the program.

A Connector with no setting anywhere is Allowed.

## Where you set them

Four places set Connectors, and the most specific one wins. A Task uses its own setting first. A Run of an Automation uses its Automation's. Then come the Project's, and last the defaults.

Where a list shows a picker on each row, it offers **Default**, **Allowed**, **Ask first** and **Off**.

![A Connector's setting picker open in a Task, offering Default, Allowed, Ask first and Off](images/connectors-setting-menu.png)

![The Connectors section of Settings with filesystem, mailspring, n8n-mcp, Paperless, rea, Slack and GitHub rows](images/connectors-settings-list.png)

1. **Defaults.** Open **Settings**, then **Connectors**. The list under **Default for every Task** sets what every Task gets, unless its Project, its Automation or the Task itself chooses otherwise. Each row has **Allowed**, **Ask first** and **Off** buttons.
2. **A Project.** Open the Project and choose its **Connectors** tab, or choose **Connectors…** in the Project's menu in the sidebar, which opens the same list in a dialog. This sets what every Task in the Project gets. Each Task picks a change up the next time its agent starts.

   ![A Project's Connectors tab with a setting picker per Connector and the Other Connectors row](images/connectors-project-tab.png)

   ![The Connectors for “Taxes 2026” dialog with the same list](images/connectors-project-dialog.png)

3. **An Automation.** The Automation editor has a **Connectors** tab for what each Run gets. See [automations.md](automations.md).

   ![The Connectors tab of the Weekly receipts Automation with Other Connectors set to Off](images/connectors-automation.png)

4. **A single Task.** Click the Connectors button in the bar under the Composer. It shows a plug icon and how many Connectors the Task gets.

![The Connectors for this Task popover, with a setting picker per Connector and the Other Connectors row](images/connectors-task-popover.png)

In a Project, an Automation or a Task, each row's picker starts at **Default**, shown as **Default · Allowed** or whatever the layer below says. Choose **Default** to follow it again.

The last row, **Other Connectors**, covers every Connector not set above, and any added later. Its choices are **Follow the default** and **Off**. If `concierge connectors set --others` chose **Allowed** or **Ask first**, that choice shows too. Choose **Off** to limit a Project, Automation or Task to the Connectors it names, and keep new ones out.

A change that only opens Connectors up for one Task, such as from Ask first to Allowed, waits for a running turn to end. Any other change to a Task's Connectors stops the agent at once. Your next message starts it again with the new settings. **Defaults…** in the popover opens Settings' Connectors section.

If Concierge's background service is older than the app, the section says "Concierge's background service is older than this app. Restart it to see your Connectors here." and offers **Restart service**.

![The Connectors section of Settings saying the background service is older than the app, with a Restart service button](images/connectors-settings-older-service.png)

The list of Connectors and the defaults belong to the computer you set them on. What a Project, an Automation or a Task says about a Connector is saved with it and travels to your other Machines.

The `concierge connectors` command lists and sets Connectors from a terminal. See [cli.md](cli.md).

## The Ensemblr Connector

Ensemblr is Concierge's sibling app: it runs coding agents in isolated Git worktrees. The Ensemblr Connector lets a Task start and steer those agents. It is Concierge's own Connector, not one of the three kinds above, and it has two differences from the others.

- It is Off unless a setting names it. A setting for "every Connector not named" never turns it on.
- It never appears in a list of Connectors. Its controls are the Ensemblr Bridge's own, described next.

Once on, it works at every Access level. Ensemblr's agents run without a sandbox, so Settings warns: "Starts and steers Ensemblr agents on this computer, which run without a sandbox. A Task at any Access level can use it to change your repositories."

## The Ensemblr Bridge

The Ensemblr Bridge is how Concierge supervises repository work in Ensemblr on the same computer. A Task with the Connector on can drive only its Linked Ensemblr Projects. Concierge creates Workspaces there and starts and steers Ensemblr's agents, and it can also review, run a Project's declared scripts and merge pull requests. The Task's Approval mode applies to those calls in Concierge. Ensemblr has a confirmation of its own: where its Permission mode is **Approval required**, you choose Allow or Deny in Ensemblr, even if the Task is set to **Never ask**. While Ensemblr waits, the Task says so above the message field. Stopping the Task withdraws the question. Concierge never writes to a Workspace itself: changes go through Ensemblr's agents. For how Ensemblr sees the same link, read the Bridge section of Ensemblr's [integrations guide](../ensemblr/integrations.md).

The Bridge reaches the release build of Ensemblr only. It finds Ensemblr through a control file Ensemblr writes when it starts, so Ensemblr must be running. Concierge and Ensemblr ship together, and their versions must match.

A Task reaches Ensemblr only when both conditions hold: the setting is not Off, and the Task has at least one Linked Ensemblr Project.

Where Ensemblr was never run, no part of the Bridge shows: not the Composer button, the Settings section or the Project tab.

### Status

The Bridge shows how Ensemblr is, in Settings and at the top of the Composer menu.

| Status | Meaning |
| --- | --- |
| **Ensemblr is running** | The Bridge works. |
| **Ensemblr isn't running** | Open Ensemblr. A Task reaches its linked Projects once it runs. |
| **Ensemblr X and Concierge Y must match. Update both.** | The two versions differ, so the Bridge attaches nothing. |
| **Ensemblr didn't answer** | Ensemblr is open but didn't reply. |
| **Ensemblr is blocked to keep it safe** | Concierge refuses to use this Ensemblr. Settings says why. |

Concierge connects again by itself once Ensemblr answers. If Ensemblr restarts during a Task's turn and its tools fail, the Task is told that they come back with its next turn.

![The Status card reading Ensemblr is blocked to keep it safe, with the reason that other users can read its control file](images/connectors-bridge-blocked.png)

### Settings, Project and Task controls

**Settings, then Ensemblr Bridge**, holds three things:

- **Status**, as above.
- **Default for every Task**: the **Allowed**, **Ask first** and **Off** setting for every Task. A Task also needs a Linked Ensemblr Project.
- **Messages**: where Ensemblr's agents' messages go (see Bridge Tasks below).

![The Ensemblr Bridge section of Settings with its status, default setting and the Bridge Task picker open](images/connectors-bridge-settings.png)

A Project's **Ensemblr** tab has the setting for the Project's Tasks and the Project's links. A single Task uses the Ensemblr Bridge button in the Composer, covered below.

### Linked Ensemblr Projects

A Linked Ensemblr Project is an Ensemblr Project you link to a Concierge Project or Task so the Task can drive it. A Task reaches the union of its Project's links and its own. A Run of an Automation takes its Project's links. You can link at most 64 Projects to one Task and its Project together.

Concierge tells the Task which of its linked Projects it can't reach. If the request for access fails, Concierge asks again on the next turn. A Task that moves out of its Project, on this Machine or another, loses that Project's links at once.

To link a Project to every Task in a Concierge Project:

1. Open the Project and choose its **Ensemblr** tab.
2. Under **Ensemblr Projects**, click **Link an Ensemblr Project…** and type to search, or pick one of the Projects listed below it.
3. To remove a link, click the x on its chip (**Unlink**).

The refresh button beside the search field reads Ensemblr's Projects again, to find one you added since.

![A Project's Ensemblr tab with the Bridge setting and two linked Ensemblr Projects](images/connectors-project-links.png)

A linked Project the computer doesn't have carries the tag **Not on this computer**. If Ensemblr has no Projects, the field says "Ensemblr has no Projects yet." If reading the list fails, you get **Try again**. While Ensemblr isn't running, blocked or on another version, you can't link a new Project, and the field says why.

![The Ensemblr Projects card with two links and the note that Ensemblr isn't running](images/connectors-project-links-offline.png)

At Folder access and above, a Task reads each linked Project's clone and its Workspaces with its own tools, and never writes them. At Sandboxed it reads none of them. Ensemblr's root folder is read-only for every Concierge Task whenever Ensemblr is installed, whether or not the Connector is on. Ensemblr refuses any operation that names a Project that isn't linked, with the message "`<Project>` isn't linked to this Concierge Task. Ask the user to link it in Concierge."

### The Composer's Ensemblr Bridge button

The Composer has an Ensemblr Bridge button, after Attach, drawn as Ensemblr's e. It shows the Task's first linked Project and how many more, for example **Website +1**. The e is blue while the Task reaches its links. It is muted otherwise, and a button for a Task whose Bridge is Off adds **· Off**.

![The Ensemblr Bridge menu open over a Task, with the setting, the Project's link and a Task's own link](images/connectors-bridge-button.png)

Click the button to open the menu. **Defaults…** in it opens Settings' Ensemblr Bridge section. The menu shows the Bridge's state, **For this Task** with the setting picker, the warning while the setting is not Off, and the Task's links. A chip tagged **From the Project** has no remove button: change it in the Project. A chip tagged **Task and Project** is linked by both. Its x removes the Task's own link, and the Project's link stays. The search field offers the Projects that aren't linked yet, five at most until you type.

### Bridge Tasks

Ensemblr's agents can write back to Concierge. A message from an agent goes to the Task that started its Session tree or last sent it a follow-up, when this computer has that Task. A follow-up from a Task makes it the reply target of the tree, so a Task that steers an orchestrator it did not start hears back from it. Ensemblr remembers that Task across its own restarts.

Ensemblr also writes to that Task by itself when a Session the Task started or steered finishes, fails or is stopped without reporting back, and when it waits for your answer, approval or plan review. It doesn't while the Task is itself waiting for that Session's turn.

When no such Task is known, or that Task is archived or gone, a message goes to the Bridge Task. This is a Task you pick in **Settings, then Ensemblr Bridge**, under **Messages**: open **Messages from Ensemblr go to** and choose a Task, or **None**. **None** turns the fallback off. Messages that name their Task still reach it, and with no Task known, Ensemblr keeps the message as an unread notification.

The Bridge Task's Ensemblr Connector has to be on. While it is Off, the Task stays picked, the picker says why it gets nothing, and these messages become notifications in Ensemblr. A Task that a message names gets it even with its Connector Off.

A message waits until its Task is free, then starts that Task's next turn. Waiting messages survive a restart or update of Concierge. Stopping the Task drops them with a notice. A message that became a notification while Concierge was away still reaches its Task when Concierge comes back, unless you opened it in Ensemblr first.

![A Bridge Task with a message from an Ensemblr agent waiting until the Task is free, and an Ask first request to change Ensemblr's settings](images/connectors-bridge-message.png)

## See also

- [access.md](access.md): Access levels, Grants and Approval modes that apply to Connector tools
- [tasks.md](tasks.md): the Connectors button and the Composer
- [projects.md](projects.md): a Project's Connectors and Ensemblr tabs
- [automations.md](automations.md): the Connectors a Run gets
- [machines.md](machines.md): which settings travel between your Machines
- [cli.md](cli.md): `concierge connectors`
- [Concierge guide index](README.md)
