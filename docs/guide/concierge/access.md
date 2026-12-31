# Access levels, Grants and approval

Every Task has an Access level, an Approval mode and, optionally, Grants. The Access level sets how far the agent can reach on your computer. The Approval mode sets whether it stops to ask before it acts. The two Grants, Browser control and Computer use, let it work outside every sandbox. This page explains each, what each level reaches on Linux and on macOS, and where to change them.

## Where you change them

A button under the Composer shows the Access level and the Approval mode, for example **Full access · Ask**. With a Grant on, it also names the Grant. It opens a menu with three rows:

- **Access Level: …**
- **Approval Mode: …**
- **Grants: None**, **Grants: Browser control**, or **Grants: 2 on**

![The menu with the Access Level, Approval Mode and Grants rows](images/access-reach-menu.png)

Each row opens its own list. [Switching level](#switching-level) says when a change takes effect. Settings, in the **Defaults for new Tasks** section, holds the Access level, Approval mode and Grants that new Tasks start with. Automations keep their own settings. See [Tasks](tasks.md) for the Composer and [Automations](automations.md) for the Automation settings.

![The Access level list and the Grants list](images/access-level-and-grant-menus.png)

The **Defaults for new Tasks** section has a **Follow my last choice** switch. With it on, switching a Task's Access level or Approval mode also becomes the default for new Tasks. Choosing Full access, Auto, Never ask or a Grant as the default asks you to confirm first. Before you change anything, new Tasks start at **Full access** with the **Ask** Approval mode and no Grants, and **Follow my last choice** is on.

## Access levels

A Task has exactly one Access level. There are four, from the narrowest to the widest.

| Level | What the list says | What it allows |
| --- | --- | --- |
| **Sandboxed** | Files only in the Task's Scratch and its Project's own directory and Memory. | Files only in the Task's Scratch, its Project directory and its Project's Memory. Claude Code gets no shell. Codex, Pi and Muse Code can ask to run a shell command, which runs in the same sandbox if you allow it. Web search works where the model's provider runs it, as with Claude and Codex. Opening a web page fails unless its host is one the level reaches. |
| **Folder access** | A contained shell and the attached Folders. | A shell inside a sandbox, with read and write access to the Task's attached Folders, or only read access to a Read only one. Network goes through an allowlist. |
| **Home access** | Your home directory except secrets, and open network. | Reading and writing in your home directory, except secrets and what [runs later](#what-runs-later), a shell inside a sandbox, open network. |
| **Full access** | Acts as you, with no containment. | The agent acts as you. Nothing is sandboxed, unless the Task has paths to keep read only (see below). |

Below Full access, Concierge runs the agent, and the programs it starts, inside an operating system sandbox. The sandbox shows only what the level reaches, and lets the agent reach the network only through a proxy that Concierge runs and the local ports that your Connectors and exceptions need. For Claude Code, Concierge also passes settings that deny its file tools everything outside the level and, at Sandboxed, the shell. For Codex, Pi and Muse Code, the sandbox and the prompts do that work.

Three things reach past the sandbox:

- A **Program on this computer** set to **Allowed** runs outside it in a Claude Code Task, with your permissions, at every level. See [Connectors](connectors.md).
- The Ensemblr Connector, when you switch it on, starts Ensemblr's agents, which run without a sandbox.
- An MCP server's exception in `sandbox.json` adds its paths, hosts and ports to every Task below Full access, Sandboxed included. **Network** in Settings lists the exceptions.

### What every level below Full access shares

Every level reads the system's programs and configuration, your tools, and your settings in `~/.config`. It writes to the agent's own session files, the Task's Scratch, the Project directory and the Project's Memory. Folder access adds the Task's Folders. Home access adds your home directory.

Concierge keeps each Folder at its real path. If a Folder, or a folder above it, has since been replaced with a link, the Task doesn't start below Full access and says so. Detach the Folder and attach it again.

An agent installed with npm needs more than the folder on your `PATH`: its `package.json` and its dependencies are above it. So below Full access, a Task also reads the outermost `node_modules` folder around the program of the agent it runs, and nothing else of the folder npm installed into. For a global install that is every package installed there. For an agent installed globally with pnpm 11 it reads pnpm's `global/v11` and `store/v11/links` folders, unless one of them is a link. The Task can't change what it reads this way, unless you attach that `node_modules` folder, or a folder inside it, as a Folder. Other programs on your `PATH`, and other agents you have installed, add nothing.

Homebrew is the exception, whichever agent the Task runs. Below Full access, a Task reads the parts of the Homebrew folder its programs need, wherever you installed it, and can't change them. On Linux, and for a Homebrew folder of your own, it doesn't see the data and settings of the services there, unless its level reaches them anyway.

Concierge keeps these out of every level below Full access:

- a fixed list of secrets: keys, tokens and credential stores such as `~/.ssh` and `~/.aws`, and the profiles and sessions of common browsers, mail and chat apps and editors;
- Concierge's own files;
- other Tasks' Scratch.

A secret kept anywhere else isn't on the list, and a Folder you attach inside one of these places is shown. An `.env` file in an attached Folder is in reach, and so is a key or token your login shell exports, because the agent gets that environment.

### What the agent's own files give away

The agent needs its own sign-in and session files, so its sandbox shows them at every level. A command the agent runs can read them too. How much that is depends on the Harness:

| | Claude Code | Codex | Pi | Muse Code |
| --- | --- | --- | --- | --- |
| Its own sign-in | Reads and changes it | Reads and changes it | Reads it, your API keys included | On Linux, reads and changes it. On macOS it is in the login keychain, which only Muse Code itself can open. |
| Its own settings, with any tokens in them | Reads them | Reads them | Reads them | Reads them |
| Other conversations | Reads and changes the transcripts of every session that ran in the same directory | Reads and changes every Codex session on this computer, the ones from your terminal included | None | None |

For Claude Code, the same directory means the other Tasks of the Task's Project. A Task outside a Project works in its own Scratch at Sandboxed and Folder access, and shares that with no other Task. At Home access it works in your home directory, and shares transcripts with every other Task there and with the `claude` sessions you started there yourself.

A Muse Code Task keeps its sessions in a folder of its own, one for each Task, so it sees no other Task's and none you started in a terminal. It reads your skills in `~/.local/share/muse` and nothing else there. In `~/.config/muse` it can't change the settings, hooks, trusted projects, `AGENTS.md`, agents, skills or workflows. The rest of that folder stays writable. In a terminal Muse also follows your Claude Code and Codex rules. Below Full access it doesn't, because those folders are hidden.

On Linux, Muse Code can't save a refreshed sign-in from a Task below Full access. If a Task says you're signed out, run `muse login` in a terminal.

On macOS, a Muse Code Task can list the folders above the one it works in, because Muse Code doesn't start without that. It sees the names in them, including your home folder's when it works inside it and the ids of other Tasks. It can't open the files and folders those names belong to unless its Access level reaches them.

The directories of the other Harnesses are hidden: `~/.claude`, `~/.codex`, `~/.config/muse`, `~/.local/share/muse` and Pi's wherever you keep it. A home you moved with `CODEX_HOME`, `CLAUDE_CONFIG_DIR` or `XDG_CONFIG_HOME` is hidden too. A Claude Code Task gets the same rules for a home you moved with `CLAUDE_CONFIG_DIR` as for `~/.claude`. It can use its sign-in and save its own transcript there, but it can't change the settings, hooks, plugins and skills, or read other sessions' history. On macOS, Claude Code's sign-in is in the login keychain. The sandbox of a Codex or Pi Task doesn't reach that keychain, and in a Muse Code Task only Muse Code itself does.

### What runs later

Below Full access, a Task can't change most of what runs outside the sandbox later. These stay read-only: the agent's own settings, hooks and plugins, shell startup files, autostart entries, the programs on your `PATH`, and the agents' settings in the Project directory. At the top of a Folder, the configuration that is there when the agent starts is read-only too: Git's hooks and configuration, `.mcp.json`, `.envrc`, editor settings and tasks in `.vscode` and `.idea`, and the agents' project settings.

That leaves gaps:

- A Task can create one of those files in a Folder that doesn't have it, for example a `.mcp.json` or a `.vscode/tasks.json`. Look at new files before you open the Folder in an editor or start another agent in it.
- One that is a link, or that belongs to a repository deeper in the Folder, isn't protected.
- At Home access, a Task can change the Git hooks of repositories elsewhere in your home directory, and the settings of other programs that run commands.
- Files in Claude Code's, Codex's or Muse's own directory that Concierge doesn't know stay writable, and later sessions may read them.

Full access has none of these limits.

### Read only Folders

A Folder you attached as Read only stays Read only at every level that reaches Folders, Full access included, with one exception at each of those levels: what the Task itself has to write stays writable even when it sits inside a Read only Folder. That is its Scratch, the Project directory, the Project's Memory, any Folder that isn't Read only, and the agent's own session files; at Full access, all of the agent's own state. See [Projects](projects.md) for Folders.

### Network by level

| Level | Network |
| --- | --- |
| **Sandboxed** | Only the hosts the agent itself needs, such as its API and sign-in. For Muse Code, that is `api.meta.ai` and `auth.meta.com`. For Pi, that is the API of every provider Pi has built in, except Anthropic's and the general cloud services. |
| **Folder access** | Those hosts, plus GitHub and the main package registries (npm, Yarn, PyPI, crates.io, Go, RubyGems, Maven, JSR), plus the hosts you add. |
| **Home access** | Any host and port, servers on this computer included, for programs that use the proxy. Others, such as Git over SSH, can't connect. |
| **Full access** | Open. |

Add your own hosts under **Network** in Settings. The pane lists your hosts, the hosts each Connector reaches, the built-in hosts and the hosts a Task's proxy refused. It has an **Add** button for a refused host. A change applies the next time a Task's agent starts. Below Home access, a Task reaches ports 80 and 443 only on the hosts in this list: for another port, use Home access. Two exceptions apply. A Connector reaches its own hosts on the port you configured for it, and a port you forward for a local MCP server passes on `127.0.0.1`. Each Connector reaches its own hosts at every level below Home access, Sandboxed included. See [Connectors](connectors.md).

**Network** also has a **Pictures** section with one switch, **Load images from the web**, which starts on. It is about pictures an answer links to. Concierge fetches those itself, outside the Task's sandbox and without cookies, and keeps them with the Task. They load by themselves only in a Task at Full access, and only over `https`. In any other Task, or with the switch off, each picture waits until you choose **Load image**.

![The Pictures section of the Network settings, with Load images from the web switched on](images/access-pictures.png)

### On Linux and on macOS

The two platforms use different sandboxes and differ in a few details.

| | Linux | macOS |
| --- | --- | --- |
| Sandbox | bubblewrap (`bwrap`), which needs unprivileged user namespaces | Seatbelt, through the system's `sandbox-exec` |
| Network | An empty network that reaches out only through Concierge's proxy | The machine's network, limited to the proxy's port and a few forwarded ports on `127.0.0.1` |
| Unix sockets | Blocked, so Docker and SSH agents are out of reach | Blocked, with the same effect |
| Caches | Readable. Writes go to a layer that disappears when the sandbox stops. Where `bwrap` can't make that layer, caches start empty. | Read-only |
| `/tmp` | The sandbox's own empty directory | A temporary directory inside the sandbox's session directory |
| New files | A new file made in your home directory itself or beside a protected entry, such as in `~/.config`, at Home access, is gone when the agent stops. In a Folder or the Project directory, a new file stays or fails with an error. It fails where the directory directly holds a link on your `PATH` or something hidden from the agent. | Kept |
| Keychain | Not applicable | Claude Code and Muse Code keep their sign-in in the login keychain. A Claude Code Task can read and change that keychain. An item whose own rules let the `security` command read it is in the agent's reach without a question, and macOS asks you about the others. In a Muse Code Task only Muse Code itself can open the keychain; the commands the agent runs can't. If your `muse` is a script that starts the real program, such as a Nix wrapper, the keychain stays closed to it: Setup says **Signed in**, but a Task below Full access says Muse Code is signed out. A Codex or Pi sign-in kept there works at Full access only. The other keychains stay out of reach. |

On macOS the secrets list also covers the other keychains and the profiles of apps in `~/Library`.

If the sandbox can't start, for example because `bwrap` isn't installed or user namespaces are off, Tasks below Full access can't run. Diagnostics shows the **Sandbox** row and says what to change.

### Full access with a Read only Folder

Full access normally has no sandbox. When a Task has paths that must stay read only, Concierge still starts one: for its Read only Folders, for the clones and Workspaces of the Linked Ensemblr Projects it reads, and, on a computer where Ensemblr is installed, for Ensemblr's own folder of Projects and Workspaces, whether or not the Ensemblr Bridge is on. That sandbox adds no proxy and keeps the network open. The agent's own state, the Scratch, the Project directory, the Memory and every Folder that isn't Read only stay writable even when they sit inside a Read only Folder, but nothing inside Ensemblr's folder or a linked Project's clone does. If the sandbox can't start, neither does the Task.

It stops the agent's own tools and shell from writing there. It doesn't hold back an agent set on getting around it, because Full access still reaches your other programs and services, which run outside it. It has two side effects: on Linux `sudo` doesn't work in the Task, and on macOS the agent can't control other apps with Apple Events.

### Switching level

You can switch a Task's level at any time. A higher level waits for a running turn to end. A lower one stops the agent at once. Your next message starts it again at the new level. A new Approval mode counts at once and stops nothing. A level that is lower than a Grant's minimum switches that Grant off, and the list says so ("Switches off Browser control"). While a Task is using your computer, the picker holds back anything that would widen a Task's reach, with the note "Not while a Task is using your computer."

![The Access level and Grant lists while a Task is using your computer](images/access-held-back.png)

## Approval modes

The Approval mode decides whether a Task stops to ask before it acts inside its Access level.

| Mode | Behavior |
| --- | --- |
| **Ask** | You approve each write, shell command and outbound action. Reads go ahead, and so do web searches and fetches. |
| **Auto** | Anything inside the Access level goes ahead without asking, except a permanent delete Concierge recognizes. |
| **Never ask** | Doesn't stop to ask, except for Connectors set to **Ask first** and a change to Ensemblr's settings. Anything inside the Access level goes ahead, permanent deletes included. Anything outside it is refused. |

Concierge decides before the agent runs a call, so the mode holds even for a tool or command your own Claude Code settings or your rules in `~/.codex/rules` allow. A Muse Code Task asks about every call through two hooks, and a call runs only when both allow it. Reading a file with the agent's own tool is a read and goes ahead. Running `ls` in a shell is a shell command, so **Ask** asks about it. A tool or command your own rules deny stays denied.

Some calls never reach Concierge, so no mode stops them:

- a command a Claude Code skill runs while it loads;
- Claude Code's tools other than its shell, file writing and MCP, which follow Claude Code's own rules;
- in Codex, what the agent types into a shell it already started, such as a later command in a running `bash`, a delete included;
- a call to a Codex plugin or app tool that Codex sends no approval request for;
- a call that another `PreToolUse` hook of yours rewrites after Concierge judged it.

The Access level still limits what any of these reach.

A shell command, file write or MCP call of a Claude Code Task, a shell command of a Codex Task, and any call of a Muse Code Task, is refused if you haven't answered within 23 hours. Other calls, such as a Codex patch or any call of a Pi Task, wait until you answer. Stopping the agent refuses a waiting call of either kind.

A Codex Task needs Codex 0.166 or later. Each time Codex starts, Concierge first checks that it can ask about a command from inside the Task's sandbox. If it can't, the Task fails and says why, since Codex would otherwise run commands without asking.

A Muse Code Task needs Muse Code 1.5.5 or later. Each time Muse starts, Concierge first proves on a test command that both hooks are asked. If they aren't, the Task fails and says why. If Concierge's daemon dies, or takes more than 10 seconds to answer, while a call waits that you haven't approved, Muse can run it. Muse's own hooks and plugins don't run in a Task, and a repository's `.muse/hooks.json` is switched off.

For the calls Concierge decides about:

- Only a shell command at Sandboxed counts as outside the Access level. In a Codex, Pi or Muse Code Task, **Ask** and **Auto** stop and ask about it, and a command you allow runs inside the Sandboxed sandbox. **Never ask** refuses it. Claude Code's shell is off there in every mode. A file or host the level doesn't reach brings up no prompt: the agent can't open it. A mode never widens the Access level.
- A permanent delete asks in **Ask** and **Auto**. Concierge finds one by reading the shell command or the Connector tool's name, so it misses some, such as a delete inside a Python script, and in **Auto** those go ahead. Deleting files that are all in the Task's own Scratch doesn't count: those are the agent's own files.
- A Connector set to **Ask first** asks on every call, whatever the mode. See [Connectors](connectors.md).

Picking **Never ask** first shows **Use Never ask?**: with Never ask, the agent deletes files for good without asking, even in an Automation nobody watches. The Access level still limits what it reaches. Choose **Use Never ask** to go ahead. While a Task is in Never ask, its button turns the warning color.

![The Approval Mode list with Ask checked](images/access-approval-menu.png)

![The question before switching a Task to Never ask](images/access-never-ask.png)

![The button under the Composer reading Full access · Never ask in the warning color](images/access-never-ask-header.png)

### Permission prompts

When a Task stops to ask, the prompt says what the agent wants to do ("Claude wants to run a command", "wants to read a file", "wants to write a file", and so on) and why it asks:

- "The Approval mode Ask checks with you before every write, shell command and outbound action."
- "This permanently deletes files."
- "This reaches outside the Task's Access level."
- "This Connector is set to Ask first."

The buttons are **Allow** and **Deny**. On a permanent-delete prompt in Auto, **Allow** reads **Allow once**, and a third button allows every later use of the same program or tool for the rest of the Task, for example **Allow every "rm" in this Task**. A script Concierge can't read has only **Allow** and **Deny**. The Task's history keeps a line for each prompt: Allowed, Allowed for the rest of this Task, Denied or Withdrawn.

![A permission prompt for a permanent delete, with the history of earlier prompts above it](images/access-delete-prompt.png)

## Grants

A Grant is something you switch on for one Task, apart from its Access level, because it reaches outside every sandbox. There are two, and both start off. Open the **Grants** row of the reach menu to switch one on or off. Each has a minimum Access level; a Grant below its minimum shows why ("Needs Full access." or "Needs Folder access or higher.") and can't be chosen. Switching a Grant on waits for a running turn to end. Switching one off stops the agent at once.

To switch a Grant on for every new Task, use **Grants** under **Defaults for new Tasks** in Settings. Concierge asks you to confirm with **Switch on Browser control** or **Switch on Computer use**. If a change of Access level takes a Grant below its minimum, the Grant switches off and Settings tells you which one.

### Browser control

**Browser control** lets Claude use your real, logged-in browser. It works in Claude Code Tasks only. In a Codex, Pi or Muse Code Task its row is greyed out and says "Needs Claude Code.", and `concierge` refuses to switch it on. A new Codex, Pi or Muse Code Task starts without it even when it is a default Grant, and the default stays set. A Task that moves to Codex, Pi or Muse Code before its first message loses it, and moving back doesn't switch it on again. A Codex, Pi or Muse Code Task from an older version that still has it switched on can switch it off. It needs Folder access or higher, so it is off at Sandboxed. Concierge starts Claude Code with its Chrome integration turned on for the Task, and at Folder access it adds the host of Claude's Chrome bridge to the network allowlist. Home access and Full access already have an open network.

### Computer use

**Computer use** lets the agent see the screen and drive the mouse and keyboard: "Claude sees the screen and drives the mouse and keyboard, after you allow it each turn." It needs Full access. The agent gets five tools: take a screenshot, move the pointer, click, type text and press a key. Coordinates are in screenshot pixels, and Concierge scales them to the screen.

You consent each time. When a Task wants Computer use, a question appears: **Let Claude use your computer?** It names the Task and says that until the turn ends, the agent sees your screen and moves the pointer, clicks and types in your apps. **Allow for this turn** starts it. **Don't allow** declines it. A bar stays at the top of the screen the whole time. Its **Stop** button ends the session, and so does the kill switch, a hotkey Concierge binds for the length of the session.

![The question that asks you to allow Computer use for one turn](images/access-computer-use-consent.png)

![The bar shown while the agent uses your computer, with its Stop button](images/access-computer-use-bar.png)

| | Linux | macOS |
| --- | --- | --- |
| Screen and input | The desktop's `ScreenCast` and `RemoteDesktop` portals | `ScreenCaptureKit` for the screen, `CGEvent` for input |
| Permission | The desktop asks you every time a session starts. Nothing is remembered. | macOS asks once, for two permissions (below) |
| Kill switch | `Ctrl+Alt+Shift+Esc`, unless you pick another shortcut when the desktop asks | `⌃⌥⇧⎋` (the app writes it "Control-Option-Shift-Escape") |
| Screen | The monitor you choose in the desktop's dialog | The main display, the one with the menu bar |

On Linux the desktop's own dialogs wait up to two minutes for your answer. If you don't answer, Computer use fails to start. The kill switch needs the `GlobalShortcuts` portal: if the desktop can't bind it, Computer use doesn't start.

On macOS, Concierge's daemon needs two permissions in System Settings, listed as `concierge-daemon`: Accessibility, and Screen & System Audio Recording. If one is missing, macOS asks for it and the session fails with a message saying where to turn it on. The kill switch takes the key press before any other app sees it.

A session you can't start, or can't stop, shows a notice that begins **Couldn't start Computer use** or **Couldn't stop Computer use**, with the reason after it.

![The Computer use question with a notice saying it couldn't start because the app lost its connection to the daemon](images/access-computer-use-failed.png)

## See also

- [Tasks](tasks.md): the Composer, Questions and the Task header
- [Projects](projects.md): Folders, Read only Folders and the Scratch
- [Connectors](connectors.md): Allowed, Ask first and Off
- [Automations](automations.md): the access settings an Automation keeps
- [Concierge guide](README.md)
