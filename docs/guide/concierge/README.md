# Concierge

Concierge gives Claude work outside code repositories: sorting invoices, planning a trip, summarizing documents, renaming a photo archive. You describe the job in plain language, Claude does it in the Folders you allow, and the files it makes or changes show up next to the conversation. This guide covers installing Concierge, setting it up, and finding your way around. The other pages cover each feature in detail.

Concierge is a background service plus an app. The service (the daemon) runs the agents, keeps your history and runs Automations, so work continues when no window is open. The app is the window you look at and type in. It also puts an icon in the tray on Linux and in the menu bar on macOS, and it provides the Quick panel for asking a question from anywhere.

Concierge doesn't hold Claude, Codex, Pi or Muse credentials. It drives the Claude Code, Codex, Pi or Muse Code program installed on your computer, so you need at least one of them installed and signed in.

What Concierge does:

- Runs Tasks as Chats, with no Folder, or as Cowork tasks that read and write the files in the Folders you attach. Projects group Tasks that share Folders, Instructions and Memory, and Skills teach every Task how to do a kind of work.
- Sets how far each agent reaches with its **Access level**. Below Full access the agent runs inside an OS sandbox; at Full access it acts as you. Concierge can also stop and ask before an agent acts.
- Connects agents to online services, apps and programs on your computer through **Connectors**, with Browser control and Computer use for the jobs that need them.
- Runs **Automations** on a schedule, when something in a watched Folder changes, on a local webhook call, at login or wake, or from a terminal command.
- Opens a **Quick panel** from a global shortcut, takes files, links and text shared from other apps, and puts an icon in the tray or menu bar.
- Syncs Tasks and Projects across your Machines through a Sync server you can host yourself, with end-to-end encryption, Published copies and Collaborators.

## Install and sign in

Pick the page for your system and follow it:

- [Installing on Linux](../../linux-install.md): the install script or the AppImage by hand for x86_64 distributions with glibc 2.39 or later, such as Ubuntu 24.04, Debian 13 or Fedora 40, or the Nix flake, with or without home-manager.
- Drag `Concierge.app` from the DMG into Applications, or run `brew install --cask ensemblr-hq/tap/concierge`. Concierge needs macOS 14 or later on Apple silicon or Intel. [Installing Concierge on macOS](../../macos-install.md)

The AppImage, the home-manager module and the macOS app set the background service to start at login, and Concierge then starts with no window open. Open the app from the launcher, from Applications, or from the tray or menu-bar icon. Closing the window doesn't stop the service.

### The Setup screen

When no Harness is ready to run a Task, Concierge shows the **Set up Concierge** screen in place of the sidebar and the open Task. It reads "Concierge needs one agent installed on this computer and signed in. Set one up below." One card each for Claude Code, Codex and Muse Code says where that Harness stands. Muse Code's card also says that Meta may train on what you send on a subscription.

![The Setup screen on macOS, with cards for Claude Code, Codex and Muse Code](images/readme-setup-screen.png)

A card shows one of these states: **Not installed**, **Too old**, **Not signed in**, **Signed in**, **Found** or **Unknown**. It also shows the version once it finds the program. What the card offers depends on the state and on your system.

**Not installed**

- On macOS, **Install** runs the vendor's own installer (Anthropic's for Claude Code, OpenAI's for Codex, Meta's for Muse Code). When Homebrew is on the computer, **Use Homebrew** installs the vendor's cask instead. Neither runs with `sudo`. While it runs the card says "Installing Claude Code…" and offers **Stop**, with **Show details** for what the installer printed. If it fails, the card says "The install didn't finish." and shows a command to run in a terminal instead.
- On Linux, Concierge installs nothing. The card has **Open the setup guide**, which opens the vendor's instructions. Install the program there, then choose **Check again**.

**Too old**

- Codex older than 0.166.0 and Muse Code older than 1.5.5 can't run a Task. On macOS, **Update** runs the vendor's installer (OpenAI's for Codex, Meta's for Muse Code). When Homebrew is on the computer, **Use Homebrew** runs its cask instead. If Homebrew installed the program, **Update** runs the cask, and **Use OpenAI's installer** or **Use Meta's installer** is the second choice. While it runs the card says "Updating Codex…" or "Updating Muse Code…". If your Codex came from npm and is still too old after **Update**, run `npm install -g @openai/codex@latest` in a terminal. On Linux, update it the way you installed it, then choose **Check again**.

**Not signed in**

- For Claude Code and Codex, **Sign in** opens your browser; the card reads "Finish signing in in your browser." For Muse Code, the card shows a code to enter on Meta's page, with **Open page**. **Cancel** stops either. If sign-in doesn't finish, the card says "Sign-in didn't finish. Try again." and shows the command to run in a terminal.
- The Claude Code card also has **Use a Console account** for an Anthropic Console account instead of a subscription.
- On Linux you can also sign in yourself by running `claude /login` in a terminal.

![The Setup cards reading Not signed in, with Sign in on each and Use a Console account on the Claude Code card](images/readme-setup-signed-out.png)

![The Setup screen cards on Linux, each with Open the setup guide, and Check again below](images/readme-setup-screen-linux.png)

Under the cards, "Pi works too. Set it up from its documentation." links to **Pi's documentation**. Concierge doesn't install or sign in Pi for you.

When Concierge finds a Harness that is ready, it says "Found Claude Code. Concierge is restarting its background service to use it…" and moves on to the Main window by itself. If you installed a Harness in a terminal, choose **Check again** to make it look now.

Later problems with a Harness, such as a version Concierge no longer supports, show in **Settings** under **Diagnostics**, which offers the same fix as the card. See [Settings](#settings).

### Sign in to a Sync server

Signing in to Claude Code, Codex or Muse Code is separate from signing in to a Concierge Sync server. A Sync server is optional. It keeps your Tasks in step across Machines and is covered in [Accounts and Machines](machines.md).

## Tour of the Main window

The Main window has a title bar, a sidebar on the left and a content panel on the right.

![The Main window before any Task is open](images/readme-main-window-welcome.png)

### The title bar

The title bar holds the button that shows or hides the sidebar, and a path to what is open: **Concierge**, then the Project, then the Task, with a mark for the Task's state. The marks are **Working**, **Needs you** and **Failed**. The same marks appear on the Task's row in the sidebar.

### The sidebar

From top to bottom:

- **New Chat** starts a Chat. The arrow beside it opens **New Cowork Task**, **New Project** and, when your sidebar is grouped by Account, **New Automation**. A Cowork task starts in a Folder you pick.
- **Search every Task** searches your Tasks as you type and lists **Search results** with a snippet of each match, or "Nothing matches".

  ![The sidebar with a search for march and two matching Tasks, the word highlighted in each snippet](images/readme-search-results.png)

  ![The sidebar with a search that says Nothing matches](images/readme-search-no-match.png)
- **Pinned** lists the Tasks you pinned, above everything else. Right-click a Task row to **Pin** or **Unpin** it, or drag the row.
- **Projects** lists your Projects, each with its Tasks under it. The **+** beside the heading creates a Project. A Project's own **+** starts a Task in it, and its **…** opens the same menu as a right-click on it.
- **Tasks** lists the Tasks that are in no Project. "Your Tasks show up here" is what an empty list says.
- **Automations** lists your Automations with their next Run or their state, and **New Automation** adds one. With two or more Accounts, it is in the menu of the arrow beside **New Chat** instead.
- The gear at the foot opens **Settings**.

![The menu beside New Chat, with New Cowork Task and New Project](images/readme-sidebar-start-menu.png)

Right-click a Task row, or a Project row, for its menu. A Task's menu has **Rename**, **Pin** or **Unpin**, **Open Scratch**, **Open Project Directory** (in a Project), **Move to Project** and **Delete…**. A Project's menu has **Open Project**, **Rename**, **Instructions**, **Connectors…**, **Attach Folder**, **Attach Folder Read Only** and **Delete…**. Once you are signed in to an Account, a Task outside a Project also has **Move to Account…**, and a Project has **Move to…**.

![A Task row menu open in the sidebar, with Move to Project showing the Projects](images/readme-sidebar-task-menu.png)

![A Project row menu open in the sidebar, from Open Project to Delete](images/readme-sidebar-project-menu.png)

**Rename** puts a text box in place of the row.

![A pinned Task being renamed in the sidebar](images/readme-sidebar-rename.png)

**Delete…** asks first. The conversation goes, and the Task's Scratch and session files move to the trash. Files the Task made elsewhere are listed, unchecked, and stay unless you check them.

![The question before a Task is deleted, listing a file the Task made outside its Scratch](images/readme-sidebar-delete.png)

When you have more than one Account, the sidebar can group Projects and Tasks by Account, with the Account's name and the server it syncs through. See [Accounts and Machines](machines.md).

![The sidebar grouped by Account, with a This Machine only group at the bottom](images/readme-sidebar-accounts.png)

A line at the foot of the sidebar names a problem with the background service, such as "Reconnecting…", "Concierge isn't running" or "Concierge isn't responding". A banner across the top of the window says more and offers what to do, such as **Try again** or **Restart service**. When the app and the service are different versions, the banner has **Restart when idle** and **Restart now**. Other banners say that the tray or menu-bar icon or the keyboard shortcut couldn't be set up, or that a Harness is too old or couldn't be checked. Restarting the service while Tasks work stops them; they continue with your next message.

![The Reconnecting banner across the top of the window](images/readme-banner-reconnecting.png)

![The banner saying Concierge was updated, with Restart when idle and Restart now](images/readme-banner-version-mismatch.png)

![The window when the service doesn't respond, with Try again in the panel and Concierge isn't responding at the foot of the sidebar](images/readme-banner-not-responding.png)

![The window when the background service can't be reached, with Try again and a Concierge isn't running line at the foot of the sidebar](images/readme-no-daemon.png)

![Three banners: Claude Code is too old, the menu-bar icon couldn't be added, and the keyboard shortcut couldn't be set up](images/readme-banners-desktop.png)

![Three banners, each with Check again: Claude Code's sign-in and Codex couldn't be read, and Claude Code couldn't be checked](images/readme-banners-checks.png)

![The banner saying the app can't reach Concierge in the background, with Try again](images/readme-banner-cant-reach.png)

### The content panel

With nothing open, the panel shows "What should Claude work on?" with **New Chat** and **New Cowork task** buttons.

![A Task open in the Main window, with its transcript, an approval card and the Composer](images/readme-main-window-task.png)

Opening a Task fills the panel with its conversation, the transcript, and its Composer at the bottom. The Composer holds the message field, the attach button, the model and thinking level, the Access level and the Folders. [Tasks](tasks.md) covers the transcript and the Composer.

The Task's header, top right, holds the buttons that open the Task's places (see [Tasks](tasks.md)), **Publish** (see [Accounts and Machines](machines.md)) and **Outputs**, the list of files the Task made or changed. A Project has its own Outputs, with the Project's Instructions, Memory and Folders. See [Projects](projects.md).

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

Open **Settings** from the gear, from the shortcut, or from the tray or menu-bar icon. Its sections come in four groups. In a narrow window, the section's name at the top of the page opens the list.

| Group | Sections |
| --- | --- |
| App | **General**, **Hotkeys**, **Tasks and storage** |
| Tasks | **Defaults for new Tasks**, **Connectors**, **Ensemblr Bridge** (shown only where Ensemblr has run), **Skills**, **Network** |
| You | **Account** |
| Help | **Diagnostics**, **About** |

![The list of Settings sections opened from the header of a narrow window](images/readme-settings-narrow-menu.png)

#### General

**Open at login** starts Concierge when you log in, with no window open. **Language** picks the language Concierge shows its words in. Its first choice, **Match system**, follows the computer's language. The other choices are language names.

![The General section with Open at login and Language](images/readme-settings-general.png)

![The Language menu open, with Match system and the eleven languages](images/readme-settings-language-menu.png)

#### Dictation

On Linux, **General** also has a **Dictation** section with one row, **Speech model**. The choices are **Cohere Transcribe 2 Nano**, the default, which hears fourteen languages, and **Whisper base**, which hears English. A model is downloaded the first time you dictate with it. A change made during a dictation takes effect at the next one. On macOS, Concierge leaves dictation to the system's own, in every text field. Dictating is covered in [Tasks](tasks.md).

![The Speech model menu with Cohere Transcribe 2 Nano and Whisper base](images/readme-settings-dictation.png)

#### Hotkeys

**Hotkeys** has the global shortcuts, the send key and the in-app shortcuts above. To change a shortcut, click it and press the new keys. See [The Quick panel, sharing and the tray](quick-panel.md).

![The Hotkeys section with global shortcuts, the send key and in-app shortcuts](images/readme-settings-hotkeys.png)

#### Defaults for new Tasks

This section sets the Harness (with more than one installed), Access level, Approval mode, Grants, model and thinking level that new Tasks start with. It applies to Tasks started from the Main window, the Quick panel and `concierge chat`. Automations keep their own settings. The model and thinking level are for Claude Code Tasks; Tasks on other agents start on their own defaults. With Muse Code installed, the section also has **Contributor mode**: **As set in Muse Code** follows Muse's own `/settings`, and **Off** means Meta doesn't train on what your Tasks send, from the next time a Task starts. The **Subagents** switches decide which helpers the agent in a Task can start, and they count for every Task, not only new ones. [Subagents](tasks.md#subagents) explains them. With **Follow my last choice** on, switching a Task's Access level or Approval mode changes what new Tasks start with.

![The Defaults for new Tasks section, with Access level, Approval mode, Grants and the model](images/readme-settings-defaults.png)

![The Model menu in Defaults for new Tasks](images/readme-settings-defaults-model.png)

![The Harness menu in Defaults for new Tasks, with Claude Code, Codex, Pi and Muse Code](images/readme-settings-defaults-harness.png)

![The Thinking level menu in Defaults for new Tasks](images/readme-settings-defaults-thinking.png)

Choosing **Full access** for every new Task asks first.

![The question before every new Task starts at Full access](images/readme-settings-defaults-confirm.png)

#### Tasks and storage

This section measures what Concierge and its Tasks keep on this computer, deleted Tasks included, with **Refresh**. A list of Tasks shows what each keeps. You can filter it (**All**, **Live**, **Deleted**, and by Project), sort it by **Size** or **Date**, and check several Tasks to delete them together. A **Speech models** row removes the downloaded dictation models; dictation downloads the one it needs again the next time.

![The Tasks and storage section with the space on disk and the list of Tasks](images/readme-settings-storage.png)

![The Project filter open in Tasks and storage, above one Task's files](images/readme-settings-storage-filter.png)

Deleting several Tasks together leaves the files they made in your Folders or home directory. To remove those with a Task, delete it on its own.

![The question before two Tasks are deleted together](images/readme-settings-storage-delete.png)

**Clean up…** moves deleted Tasks' Scratch and session files to the trash. A single file or folder in the list can go to the trash too. Both ask first.

![The question before the files of deleted Tasks move to the trash](images/readme-settings-storage-cleanup.png)

![The question before one Scratch folder moves to the trash](images/readme-settings-storage-trash.png)

The page then says what moved and what stayed. **Orphans** lists Scratch folders and Claude Code files that belong to no Task.

![Tasks and storage after a clean-up, with what moved, what stayed and the Orphans heading](images/readme-settings-storage-cleaned.png)

**Remove all…** under **Orphans** asks before it moves them to the trash. **Speech models** lists the downloaded models.

![Orphans with two leftover items and Remove all, above the Speech models row](images/readme-settings-orphans.png)

![The question before all orphans move to the trash](images/readme-settings-remove-orphans.png)

A deleted Task that was in an Account has **Remove from the server**, which deletes its history, files and Published copies from the Sync server.

![The question before a deleted Task is removed from the server](images/readme-settings-remove-from-server.png)

#### Skills

**Skills** lists the Concierge Skills, which new Tasks get beside each agent's own. Each has a switch, an edit button, **Move to Account…** and **Delete…**, and **New Skill** opens an editor for a whole `SKILL.md`. More in [Projects](projects.md).

![The Skills section behind the question before a Skill is deleted](images/readme-settings-skills.png)

![The New Skill editor with its Account menu open](images/readme-settings-skills-new.png)

**Move to Account…** says which server the Skill is removed from. Leaving the section with an unsaved Skill asks whether to save it.

![The dialog that moves a Skill to another Account](images/readme-settings-move-skill.png)

![A banner asking to save the changes to this Skill, with Keep editing, Discard and Save](images/readme-settings-save-skill.png)

Below the Concierge Skills, **Each agent's own skills** lists what the agents keep themselves.

![Each agent's own skills, listed for Claude Code, Codex and Muse Code with the folders they look in](images/readme-settings-own-skills.png)

#### Connectors, Ensemblr Bridge, Network and Account

**Connectors** and **Ensemblr Bridge** are covered in [Connectors](connectors.md), **Network** in [Access](access.md) and **Account** in [Accounts and Machines](machines.md).

#### Diagnostics

**Diagnostics** shows the state of each Harness with the same Install and Sign in fixes as the Setup screen, and the daemon, sandbox, storage and where the logs are. **Open data folder** shows where Concierge keeps its data. **Restart service** waits for working Tasks to finish. **Copy diagnostics** copies the report for a bug report, with secrets and environment values other than `PATH` left out.

![The Diagnostics section with the daemon, the three Harnesses and this machine](images/readme-settings-diagnostics.png)

#### About

**About** shows the version, build, install, app id and licence, and the background service's version while the app is connected to it. **Copy version info** copies them. Where no tray icon is shown, it also has **Quit Concierge**.

![The About section with the version, licence and open source software](images/readme-settings-about.png)

#### Updates on this Machine

Under **General**, **Updates** shows what Concierge is doing and names the version when it is ready. The button beside **Automatic updates** checks now, and so does **Check for Updates** in the tray menu and, on macOS, in the **Concierge** menu. Choose **Restart to update** there or in the Main window notice. Concierge asks what to do with unsaved Automation edits first. It counts each Task with a running turn or a message waiting to be delivered. Concierge asks again if that count grows. Waiting messages may not go through. Send is paused while the app waits for the restart request.

![An update ready to install, with the notice at the top right and Restart to update in General](images/readme-settings-updates.png)

![The question before restarting to update while three items are working](images/readme-update-restart.png)

If Concierge couldn't send the restart request or couldn't confirm it, it keeps the window open and tells you what happened. If an installation fails and the same version is still ready, **Updates** shows that you can try again.

If a new version fails its check after it is installed, Concierge puts the previous version back where it can. It doesn't when the new version changed how data is stored, or when the backup fails its own check. Either way, the failed version no longer blocks a later update.

**Dismiss** hides the notice for that version until you quit. Settings still shows the update. If Concierge can't replace its copy, the notice says how to proceed and links to a download when one is available. On macOS it may ask you to move the app to Applications and reopen it.

Turning **Automatic updates** off stops checks, downloads and installs on this Machine. Copies managed by Nix say so, and developer builds explain that they cannot update themselves.

If you quit with an update ready, Concierge asks its daemon to save it for the daemon's next start. Closing to the tray leaves the update ready. On macOS, Quit from the Dock gives the app up to 200 ms to finish the deferral.

On macOS the menu bar has six menus. macOS draws them, so the pictures below show their contents and not the system's styling.

| Menu | Items |
| --- | --- |
| **Concierge** | **About Concierge**, **Check for Updates**, **Settings…** (`⌘,`), **Services**, **Hide Concierge** (`⌘H`), **Hide Others** (`⌥⌘H`), **Show All**, **Close All Windows** (`⌘Q`) |
| **File** | **New Chat** (`⌘N`), **New Cowork task…**, **New Project**, **New Automation**, **Close Window** (`⌘W`) |
| **Edit** | **Undo**, **Redo**, **Cut**, **Copy**, **Paste**, **Select All**, **Search Tasks** (`⌘K`) |
| **View** | **Toggle Sidebar** (`⌘B`), **Toggle Outputs** (`⌥⌘B`), **Previous Task** (`⌥↑`), **Next Task** (`⌥↓`), **Previous Prompt** (`⌃⌘↑`), **Next Prompt** (`⌃⌘↓`) |
| **Window** | **Minimize** (`⌘M`), **Zoom**, **Quick panel** |
| **Help** | **Keyboard Shortcuts**, **Diagnostics**, **Claude Code Setup Guide**, **Concierge on GitHub** |

![The Concierge menu, from About Concierge to Close All Windows](images/readme-menu-concierge.png)

![The File menu with New Chat, New Cowork task, New Project, New Automation and Close Window](images/readme-menu-file.png)

![The Edit menu with Undo, Redo, Cut, Copy, Paste, Select All and Search Tasks](images/readme-menu-edit.png)

![The View menu with the sidebar, Outputs, Task and Prompt commands](images/readme-menu-view.png)

![The Window menu with Minimize, Zoom and Quick panel](images/readme-menu-window.png)

![The Help menu with Keyboard Shortcuts, Diagnostics, Claude Code Setup Guide and Concierge on GitHub](images/readme-menu-help.png)

## The star invite

Once, Concierge asks whether you want to star the project on GitHub. **Star on GitHub** opens the repository and **No thanks** closes the question. It never shows on the first launch or in a run that started on the Setup screen, and it waits until no dialog or Settings is open.

![The Support Concierge with a star question, with No thanks and Star on GitHub](images/readme-star-invite.png)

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

- [Installing on Linux](../../linux-install.md)
- [Installing Concierge on macOS](../../macos-install.md)
- [Opening the Quick panel on Linux](../../linux-quick-panel.md)
- [Sending files, links and text to Concierge on Linux](../../linux-share.md)
