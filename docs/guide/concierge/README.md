# Concierge

Concierge gives Claude work outside code repositories: sorting invoices, planning a trip, summarizing documents, renaming a photo archive. You describe the job in plain language, Claude does it in the Folders you allow, and the files it makes or changes show up next to the conversation. This guide covers installing Concierge, setting it up, and finding your way around. The other pages cover each feature in detail.

Concierge is a background service plus an app. The service (the daemon) runs the agents, keeps your history and runs Automations, so work continues when no window is open. The app is the window you look at and type in. It also puts an icon in the tray on Linux and in the menu bar on macOS, and it provides the Quick panel for asking a question from anywhere.

Concierge doesn't hold Claude, Codex or Pi credentials. It drives the Claude Code, Codex or Pi program installed on your computer, so you need at least one of them installed and signed in.

## Install and sign in

Pick the page for your system and follow it:

- [Installing Concierge on Linux](../../linux-install.md): the Nix flake, with or without home-manager, or the AppImage for x86_64 distributions with glibc 2.39 or later, such as Ubuntu 24.04, Debian 13 or Fedora 40.
- Drag `Concierge.app` from the DMG into Applications, or run `brew install --cask ensemblr-hq/tap/concierge`. Concierge needs macOS 14 or later on Apple silicon or Intel. [Installing Concierge on macOS](../../macos-install.md)

The AppImage, the home-manager module and the macOS app set the background service to start at login, and Concierge then starts with no window open. Open the app from the launcher, from Applications, or from the tray or menu-bar icon. Closing the window doesn't stop the service.

### The Setup screen

When no Harness is installed and signed in, Concierge shows the **Set up Concierge** screen in place of the sidebar and the open Task. It reads "Concierge needs one of Claude Code, Codex or Pi installed on this computer and signed in." One card each for Claude Code and Codex says where that Harness stands.

![The Setup screen on macOS with Install buttons](images/readme-setup-screen.png)

A card shows one of these states: **Not installed**, **Not signed in**, **Signed in**, **Found** or **Unknown**. It also shows the version once it finds the program. What the card offers depends on the state and on your system.

**Not installed**

- On macOS, **Install** runs the vendor's own installer (Anthropic's for Claude Code, OpenAI's for Codex). When Homebrew is on the computer, **Use Homebrew** installs the vendor's cask instead. Neither runs with `sudo`. While it runs the card says "Installing Claude Code…" and offers **Stop**, with **Show details** for what the installer printed. If it fails, the card says "The install didn't finish." and shows a command to run in a terminal instead.
- On Linux, Concierge installs nothing. The card has **Open the setup guide**, which opens the vendor's instructions. Install the program there, then choose **Check again**.

**Not signed in**

- **Sign in** opens your browser; the card reads "Finish signing in in your browser." **Cancel** stops it. If sign-in doesn't finish, the card says "Sign-in didn't finish. Try again." and shows the command to run in a terminal.
- The Claude Code card also has **Use a Console account** for an Anthropic Console account instead of a subscription.
- On Linux you can also sign in yourself by running `claude /login` in a terminal.

![The Setup screen on Linux with a setup guide link](images/readme-setup-screen-linux.png)

Under the cards, "Pi works too. Set it up from its documentation." links to **Pi's documentation**. Concierge doesn't install or sign in Pi for you.

When Concierge finds a Harness that is ready, it says "Found Claude Code. Concierge is restarting its background service to use it…" and moves on to the Main window by itself. If you installed a Harness in a terminal, choose **Check again** to make it look now.

Later problems with a Harness, such as a version Concierge no longer supports, show in **Settings** under **Diagnostics**. See [Settings](#settings).

### Sign in to a Sync server

Signing in to Claude Code or Codex is separate from signing in to a Concierge Sync server. A Sync server is optional. It keeps your Tasks in step across Machines and is covered in [Accounts and Machines](machines.md).

## Tour of the Main window

The Main window has a title bar, a sidebar on the left and a content panel on the right.

![The Main window before any Task is open](images/readme-main-window-welcome.png)

### The title bar

The title bar holds the button that shows or hides the sidebar, and a path to what is open: **Concierge**, then the Project, then the Task, with a mark for the Task's state. The marks are **Working**, **Needs you** and **Failed**. The same marks appear on the Task's row in the sidebar.

### The sidebar

From top to bottom:

- **New Chat** starts a Chat. The arrow beside it opens **New Cowork Task**, **New Project** and, when your sidebar is grouped by Account, **New Automation**. A Cowork task starts in a Folder you pick.
- **Search every Task** searches your Tasks as you type and lists **Search results** with a snippet of each match, or "Nothing matches".
- **Pinned** lists the Tasks you pinned, above everything else. Right-click a Task row to **Pin** or **Unpin** it, or drag the row.
- **Projects** lists your Projects, each with its Tasks under it. The **+** beside the heading creates a Project. A Project's own **+** starts a Task in it, and its menu offers **Open Project**, **Instructions**, **Connectors…**, **Attach Folder**, **Attach Folder Read Only** and **Move to…**.
- **Tasks** lists the Tasks that are in no Project. "Your Tasks show up here" is what an empty list says.
- **Automations** lists your Automations with their next Run or their state, and **New Automation** adds one.
- The gear at the foot opens **Settings**.

When you have more than one Account, the sidebar can group Projects and Tasks by Account, with the Account's name and the server it syncs through. See [Accounts and Machines](machines.md).

A banner at the foot of the sidebar says when the app is reconnecting to the service ("Reconnecting…"), when the service isn't running or isn't responding (**Try again**, **Restart service**), and when the app and the service are different versions (**Restart when idle**, **Restart now**). Restarting the service while Tasks work stops them; they continue with your next message.

### The content panel

With nothing open, the panel shows "What should Claude work on?" with **New Chat** and **New Cowork task** buttons.

![A Task open in the Main window](images/readme-main-window-task.png)

Opening a Task fills the panel with its conversation, the transcript, and its Composer at the bottom. The Composer holds the message field, the attach button, the model and thinking level, the Access level and the Folders. [Tasks](tasks.md) covers the transcript and the Composer.

The Task's header, top right, holds **Publish** (see [Accounts and Machines](machines.md)) and **Outputs**, the list of files the Task made or changed. A Project has its own Outputs, with the Project's Instructions, Memory and Folders. See [Projects](projects.md).

### Keyboard shortcuts

These work in the Main window. Settings can change each one.

| Action | Linux | macOS |
| --- | --- | --- |
| New Chat | `Ctrl+N` | `⌘N` |
| Open Settings | `Ctrl+,` | `⌘,` |
| Search every Task | `Ctrl+K` | `⌘K` |
| Previous Task, Next Task | `Alt+Up`, `Alt+Down` | `⌥↑`, `⌥↓` |
| Previous Prompt, Next Prompt | `Ctrl+Shift+Up`, `Ctrl+Shift+Down` | `⌃⌘↑`, `⌃⌘↓` |
| Show or hide the sidebar | `Ctrl+B` | `⌘B` |
| Show or hide Outputs | `Ctrl+Alt+B` | `⌥⌘B` |
| Quit (Linux) or Close all windows (macOS) | `Ctrl+Q` | `⌘Q` |

**Previous Prompt** and **Next Prompt** scroll the open Task to the message you wrote before or after. On macOS, `⌘Q` closes the windows and Concierge keeps running in the menu bar.

### Settings

Open **Settings** from the gear, from the shortcut, or from the tray or menu-bar icon. Its sections come in four groups:

| Group | Sections |
| --- | --- |
| App | **General**, **Hotkeys**, **Tasks and storage** |
| Tasks | **Defaults for new Tasks**, **Connectors**, **Ensemblr Bridge** (shown only where Ensemblr has run), **Skills**, **Network** |
| You | **Account** |
| Help | **Diagnostics**, **About** |

- **General** has **Open at login**, which starts Concierge when you log in, with no window open, and a **Language** picker. Its first choice, **Match system**, follows the computer's language. The other choices are language names.
- **Tasks and storage** measures what Concierge and its Tasks keep on this computer, deleted Tasks included, with **Refresh**. A list of Tasks shows what each keeps. You can filter it (**All**, **Live**, **Deleted**), sort it by **Size** or **Date**, and check several Tasks to delete them together. Deleting several Tasks together leaves the files they made in your Folders or home directory; to remove those with a Task, delete it on its own. **Clean up…** moves deleted Tasks' Scratch and session files to the trash, **Orphans** lists Scratch folders and Claude Code files that belong to no Task, and a **Speech model** row removes the dictation model.
- **Hotkeys** has the global shortcuts, the send key and the in-app shortcuts above. See [The Quick panel, sharing and the tray](quick-panel.md).
- **Defaults for new Tasks** sets the Harness, model, thinking level, Access level, Approval mode and Grants new Tasks start with. They apply to Tasks started from the Main window, the Quick panel and `concierge chat`. Automations keep their own settings.
- **Connectors**, **Ensemblr Bridge** and **Skills** are covered in [Connectors](connectors.md) and [Projects](projects.md).
- **Account** is covered in [Accounts and Machines](machines.md).
- **Diagnostics** shows the state of each Harness with the same Install and Sign in fixes as the Setup screen, and the daemon, sandbox, storage and where the logs are. **Restart service** waits for working Tasks to finish. **Copy diagnostics** copies the report for a bug report, with secrets and environment values other than `PATH` left out.
- **About** shows the version, build, install, app id and background service. **Copy version info** copies them. Where no tray icon is shown, it also has **Quit Concierge**.

#### Updates on this Machine

Under **General**, **Updates** shows what Concierge is doing and names the version when it is ready. Choose **Restart to update** there or in the Main window notice. Concierge asks what to do with unsaved Automation edits first. If work would be interrupted, it counts running turns and messages waiting to be delivered. Concierge asks again if that count grows. Waiting messages may not go through. Send is paused while the app waits for the restart request.

If Concierge couldn't send the restart request or couldn't confirm it, it keeps the window open and tells you what happened. If an installation fails and the same version is still ready, **Updates** shows that you can try again.

**Dismiss** hides the notice for that version until you quit. Settings still shows the update. If Concierge can't replace its copy, the notice says how to proceed and links to a download when one is available. On macOS it may ask you to move the app to Applications and reopen it.

Turning **Automatic updates** off stops checks, downloads and installs on this Machine. Copies managed by Nix or Homebrew name their package manager, and developer builds explain that they cannot update themselves.

If you quit with an update ready, Concierge asks its daemon to save it for the daemon's next start. Closing to the tray leaves the update ready. On macOS, Quit from the Dock gives the app up to 200 ms to finish the deferral.

On macOS the menu bar has six menus:

| Menu | Items |
| --- | --- |
| **Concierge** | **About Concierge**, **Settings…** (`⌘,`), **Services**, **Hide Concierge** (`⌘H`), **Hide Others** (`⌥⌘H`), **Show All**, **Close All Windows** (`⌘Q`) |
| **File** | **New Chat** (`⌘N`), **New Cowork task…**, **New Project**, **New Automation**, **Close Window** (`⌘W`) |
| **Edit** | **Undo**, **Redo**, **Cut**, **Copy**, **Paste**, **Select All**, **Search Tasks** (`⌘K`) |
| **View** | **Toggle Sidebar** (`⌘B`), **Toggle Outputs** (`⌥⌘B`), **Previous Task** (`⌥↑`), **Next Task** (`⌥↓`), **Previous Prompt** (`⌃⌘↑`), **Next Prompt** (`⌃⌘↓`) |
| **Window** | **Minimize** (`⌘M`), **Zoom**, **Quick panel** |
| **Help** | **Keyboard Shortcuts**, **Diagnostics**, **Claude Code Setup Guide**, **Concierge on GitHub** |

## The guide

| Page | What it covers |
| --- | --- |
| [Tasks](tasks.md) | Chats and Cowork tasks, the Composer, Attachments, Mentions, choosing the Harness, model and thinking level, Questions, Subagents, pinning, Titles, sharing a Task, command output, the context window and dictation. |
| [Projects](projects.md) | Projects and Folders, Read only Folders, Instructions, Memory, Skills, Scratch, Outputs and work files. |
| [The Quick panel, sharing and the tray](quick-panel.md) | Asking from anywhere with the Quick panel, the global shortcuts, sending files, links and text to Concierge, and the tray or menu-bar icon. |
| [Access](access.md) | Access levels and the sandbox, Grants, Approval modes, Browser control and Computer use. |
| [Connectors](connectors.md) | Online services, Apps and Programs on this computer, Allowed, Ask first and Off, and the Ensemblr Connector. |
| [Automations](automations.md) | Automations, Triggers, Runs and Run machines. |
| [Accounts and Machines](machines.md) | Accounts, the Sync server, Machines, Aliases, the Recovery key, Conflict copies, Published copies and Collaborators. |
| [The `concierge` command-line client](cli.md) | Driving Concierge from a terminal. |

## See also

- [Installing Concierge on Linux](../../linux-install.md)
- [Installing Concierge on macOS](../../macos-install.md)
- [Opening the Quick panel on Linux](../../linux-quick-panel.md)
- [Sending files, links and text to Concierge on Linux](../../linux-share.md)
