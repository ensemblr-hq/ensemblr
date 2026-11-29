# Access levels, Grants and approval

Every Task has an Access level, an Approval mode and, optionally, Grants. The Access level sets how far the agent can reach on your computer. The Approval mode sets whether it stops to ask before it acts. Grants add two capabilities that reach outside every sandbox: Browser control and Computer use. This page explains each, what each level reaches on Linux and on macOS, and where to change them.

## Where you change them

The Task header has one button that shows the Access level and the Approval mode, for example **Full access · Ask**. With a Grant on, it also names the Grant. The same button sits under the Composer. It opens a menu with three rows:

- **Access Level: …**
- **Approval Mode: …**
- **Grants: None**, **Grants: Browser control**, or **Grants: 2 on**

Each row opens its own list. The Access level and Grant lists end with a note: changing either one stops the agent in this Task, and your next message starts it again at the new setting. Settings, in the **Defaults for new Tasks** section, holds the Access level, Approval mode and Grants that new Tasks start with. Automations keep their own settings. See [Tasks](tasks.md) for the Composer and [Automations](automations.md) for the Automation settings.

![The Access level list and the Grants list](images/access-level-and-grant-menus.png)

The **Defaults for new Tasks** section has a **Follow my last choice** switch. With it on, switching a Task's Access level or Approval mode also becomes the default for new Tasks. Choosing Full access, Auto, Never ask or a Grant as the default asks you to confirm first. Before you change anything, new Tasks start at **Full access** with the **Ask** Approval mode and no Grants, and **Follow my last choice** is on.

## Access levels

A Task has exactly one Access level. There are four, from the narrowest to the widest.

| Level | What the list says | What it allows |
| --- | --- | --- |
| **Sandboxed** | No shell, files only in the Task's Scratch. | No shell. Files only in the Task's Scratch. Web search and fetch work. |
| **Folder access** | A contained shell and the attached Folders. | A shell inside a sandbox, with read and write access to the Task's attached Folders. Network goes through an allowlist. |
| **Home access** | Your home directory except secrets, and open network. | Reading and writing anywhere in your home directory except secrets, a shell inside a sandbox, open network. |
| **Full access** | Acts as you, with no containment. | The agent acts as you. Nothing is sandboxed, unless the Task has paths to keep read only (see below). |

Below Full access, Concierge runs the agent, and every program it starts, inside an operating system sandbox. It also passes the agent settings that deny the tools the level doesn't allow. The sandbox sees only what the level reaches, and the agent reaches the network only through a proxy that Concierge runs. A level never reaches more than its sandbox shows.

### What every level below Full access shares

Every level reads the system's programs and configuration, your tools and settings, and writes to caches, the agent's own state, the Task's Scratch and the Project directory. Folder access adds the Task's Folders. Home access adds your home directory.

No level below Full access can see:

- secrets such as keys, tokens, credential stores, and the profiles and sessions of browsers, mail, chat and editors;
- Concierge's own files;
- other Tasks' Scratch, or other sessions' transcripts.

No level below Full access can change what runs outside the sandbox later. These stay read-only: the agent's own settings, hooks and plugins, the configuration of the Project directory and of Folders (Git hooks, editor tasks, `.mcp.json`), shell startup files, autostart entries and your programs. Full access has no such list. A Folder you attached as Read only stays Read only at every level that reaches Folders, Full access included, with one exception at each of those levels: what the Task itself has to write stays writable even when it sits inside a Read only Folder. That is its Scratch, the Project directory, the Project's Memory and any Folder that isn't Read only, and at Full access also the agent's own state. See [Projects](projects.md) for Folders.

### Network by level

| Level | Network |
| --- | --- |
| **Sandboxed** | Only the hosts the agent itself needs, such as its API and sign-in. |
| **Folder access** | Those hosts, plus GitHub and the main package registries (npm, Yarn, PyPI, crates.io, Go, RubyGems, Maven, JSR), plus the hosts you add. |
| **Home access** | Open. |
| **Full access** | Open. |

Add your own hosts under **Network** in Settings. The pane lists your hosts, the hosts each Connector reaches, the built-in hosts and the hosts a Task's proxy refused. It has an **Add** button for a refused host. A change applies the next time a Task's agent starts. Below Home access, a Task reaches ports 80 and 443 only on the hosts in this list: for another port, use Home access. Two exceptions apply. A Connector reaches its own hosts on the port you configured for it, and a port you forward for a local MCP server passes on `127.0.0.1`. Each Connector reaches its own hosts at every level below Home access, Sandboxed included. See [Connectors](connectors.md).

### On Linux and on macOS

The two platforms use different sandboxes and differ in a few details.

| | Linux | macOS |
| --- | --- | --- |
| Sandbox | bubblewrap (`bwrap`), which needs unprivileged user namespaces | Seatbelt, through the system's `sandbox-exec` |
| Network | An empty network that reaches out only through Concierge's proxy | The machine's network, limited to the proxy's port and a few forwarded ports on `127.0.0.1` |
| Unix sockets | Blocked | Blocked |
| Caches | Writable in a layer that disappears when the sandbox stops | Read-only |
| `/tmp` | The sandbox's own empty directory | A temporary directory inside the sandbox's session directory |
| Keychain | Not applicable | The sandbox can reach the keychain services and login keychain file the agent needs to stay signed in |

On both platforms the secrets list also covers each platform's own places: on macOS that includes the keychains and the profiles of apps in `~/Library`.

If the sandbox can't start, for example because `bwrap` isn't installed or user namespaces are off, Tasks below Full access can't run. Diagnostics shows the **Sandbox** row and says what to change.

### Full access with a Read only Folder

Full access normally has no sandbox. When a Task has paths that must stay read only, Concierge still starts one: for its Read only Folders, for the clones and Workspaces of the Linked Ensemblr Projects it reads, and, on a computer where Ensemblr is installed, for Ensemblr's own folder of Projects and Workspaces, whether or not the Ensemblr Bridge is on. That sandbox leaves everything else as it is, adds no proxy and keeps the network open. The agent's own state, the Scratch, the Project directory, the Memory and every Folder that isn't Read only stay writable even when they sit inside a Read only Folder.

### Switching level

You can switch a Task's level at any time. The agent stops, and your next message starts it again at the new level. A level that is lower than a Grant's minimum switches that Grant off, and the list says so ("Switches off Browser control"). While a Task is using your computer, the picker holds back anything that would widen a Task's reach, with the note "Not while a Task is using your computer."

## Approval modes

The Approval mode decides whether a Task stops to ask before it acts inside its Access level.

| Mode | Behavior |
| --- | --- |
| **Ask** | You approve each write, shell command and outbound action. Reads go ahead. |
| **Auto** | Anything inside the Access level goes ahead without asking, except a permanent delete. |
| **Never ask** | Doesn't stop to ask, except for Connectors set to **Ask first**. Anything inside the Access level goes ahead, permanent deletes included. Anything outside it is refused. |

Three rules hold in every mode:

- Outside the Access level, **Ask** and **Auto** stop and ask. **Never ask** refuses instead. A mode never widens the Access level.
- A permanent delete asks in **Ask** and **Auto**. Deleting files that are all in the Task's own Scratch isn't one: those are the agent's own files.
- A Connector set to **Ask first** asks on every call, whatever the mode. See [Connectors](connectors.md).

Picking **Never ask** first shows **Use Never ask?**: with Never ask, the agent deletes files for good without asking, even in an Automation nobody watches. The Access level still limits what it reaches. Choose **Use Never ask** to go ahead.

### Permission prompts

When a Task stops to ask, the prompt says what the agent wants to do ("Claude wants to run a command", "wants to read a file", "wants to write a file", and so on) and why it asks:

- "The Approval mode Ask checks with you before every write, shell command and outbound action."
- "This permanently deletes files."
- "This reaches outside the Task's Access level."
- "This Connector is set to Ask first."

The buttons are **Allow once** and **Deny**. On a permanent-delete prompt in Auto, a third button allows every later use of the same program or tool for the rest of the Task, for example **Allow every "rm" in this Task**. The Task's history keeps a line for each prompt: Allowed, Allowed for the rest of the Task, Denied or Withdrawn.

![A permission prompt for a permanent delete, with the history of earlier prompts above it](images/access-delete-prompt.png)

## Grants

A Grant is a capability, separate from the Access level, that you switch on for one Task because it reaches outside every sandbox. There are two, and both start off. Open the **Grants** row of the reach menu to switch one on or off. Each has a minimum Access level; a Grant below its minimum shows why ("Needs Full access." or "Needs Folder access or higher.") and can't be chosen. Like a change of level, switching a Grant stops the agent until your next message.

To switch a Grant on for every new Task, use **Grants** under **Defaults for new Tasks** in Settings. Concierge asks you to confirm with **Switch on Browser control** or **Switch on Computer use**. If a change of Access level takes a Grant below its minimum, the Grant switches off and Settings tells you which one.

### Browser control

**Browser control** lets the agent use your real, logged-in browser: "Claude uses your real, logged-in browser." It needs Folder access or higher, so it is off at Sandboxed. Concierge starts Claude Code with its Chrome integration turned on for the Task, and at Folder access it adds the host of Claude's Chrome bridge to the network allowlist. Home access and Full access already have an open network.

### Computer use

**Computer use** lets the agent see the screen and drive the mouse and keyboard: "Claude sees the screen and drives the mouse and keyboard, after you allow it each turn." It needs Full access. The agent gets five tools: take a screenshot, move the pointer, click, type text and press a key. Coordinates are in screenshot pixels, and Concierge scales them to the screen.

You consent each time. When a Task wants Computer use, a question appears: **Let Claude use your computer?** It names the Task and says that until the turn ends, the agent sees your screen and moves the pointer, clicks and types in your apps. **Allow for this turn** starts it. **Don't allow** declines it. A bar stays at the top of the screen the whole time. Its **Stop** button ends the session, and so does the kill switch, a hotkey Concierge binds for the length of the session.

![The question that asks you to allow Computer use for one turn](images/access-computer-use-consent.png)

| | Linux | macOS |
| --- | --- | --- |
| Screen and input | The desktop's `ScreenCast` and `RemoteDesktop` portals | `ScreenCaptureKit` for the screen, `CGEvent` for input |
| Permission | The desktop asks you every time a session starts. Nothing is remembered. | macOS asks once, for two permissions (below) |
| Kill switch | `Ctrl+Alt+Shift+Esc`, unless you pick another shortcut when the desktop asks | `⌃⌥⇧⎋` (the app writes it "Control-Option-Shift-Escape") |
| Screen | The monitor you choose in the desktop's dialog | The main display, the one with the menu bar |

On Linux the desktop's own dialogs wait up to two minutes for your answer. If you don't answer, Computer use fails to start. The kill switch needs the `GlobalShortcuts` portal: if the desktop can't bind it, Computer use doesn't start.

On macOS, Concierge's daemon needs two permissions in System Settings, listed as `concierge-daemon`: Accessibility, and Screen & System Audio Recording. If one is missing, macOS asks for it and the session fails with a message saying where to turn it on. The kill switch takes the key press before any other app sees it.

A session you can't start, or can't stop, shows a notice that begins **Couldn't start Computer use** or **Couldn't stop Computer use**, with the reason after it.

## See also

- [Tasks](tasks.md): the Composer, Questions and the Task header
- [Projects](projects.md): Folders, Read only Folders and the Scratch
- [Connectors](connectors.md): Allowed, Ask first and Off
- [Automations](automations.md): the access settings an Automation keeps
- [Concierge guide](README.md)
