# Settings, shortcuts and the command palette

This page covers the Settings window, the languages Ensemblr speaks, the keyboard shortcuts, the command palette, the Open in menu, the setup checks with their Install and Sign-in fixes, and the tray.

## Open Settings

Choose **Settings…** from the app menu, or press `⌘,` on macOS and `Ctrl+,` on Linux. Settings takes the place of the Main window's content. On the left, a nav lists the panes in two groups, **You** and **Repository**. **Back** at the top of the nav, or `Esc`, returns you to where you were.

The **You** panes are about you and this computer: **General**, **Models**, **Harnesses**, **Variables**, **Git**, **Appearance**, **Integrations**, **Environments**, **Diagnostics**, **Shortcuts**, **Experimental** and **About**. The palette opens any of them as `Settings: <pane>`, and the **View** menu has a **Settings** submenu with the same list.

Most rows save as soon as you change them. They write to `config.json`, the file that holds your own settings. A row can show a small badge:

| Badge or note | Meaning |
| --- | --- |
| **Locked** | Your organisation manages the value. The control is off. |
| **Personal** | The value is yours alone. |
| **User default** | The value comes from your defaults. |
| **Environment** | An environment variable sets the value. |
| **Set in config.json** (a mark after the label) | The file sets this value. |
| **Not available yet** | Ensemblr doesn't use the setting yet. The control is off and the file's value is kept. |

If `config.json` doesn't parse, a notice names the line and column and says which values Ensemblr uses meanwhile (the last good copy, or the built-in values). Nothing can be saved until you fix the file. The notice offers **Open config.json** and **Check again**. A value the file has but Ensemblr can't use is ignored, and the row says why and which value it uses instead. **Open config.json** is also a menu and palette command.

## General

| Group | Setting | Options | Default |
| --- | --- | --- | --- |
| Composer | **Send with** | `↩`, or `⌘↩` (`Ctrl+Enter` on Linux) | `↩` |
| Composer | **A message sent while an agent works** | **Steer at the next step**, **Queue until the turn ends**, **Disable sending during the turn** | **Steer at the next step** |
| Composer | **Attach long pasted text** | On or off. Text over 5,000 characters becomes an attachment. | On |
| Composer | **Always show context use** | On or off. Shows how full the context window is, in the composer. | On |
| Timeline | **Expand tool calls** | **Collapsed**, **Expanded** | **Collapsed** |
| Agents | **Default permission mode** | **Workspace trusted**, **Approval required**, **Read only** | **Workspace trusted** |
| Language | **Language** | **Match system** and the eleven languages in [Languages](#languages) | **Match system** |
| Notifications | **Notify me when an agent needs me** | On or off | On |
| Notifications | **Play a sound** | On or off | On |
| Compute queue | **Use the Compute queue** | On or off | On |
| Compute queue | **Commands at once** | 1 to 16 | 1 |
| Compute queue | **Niceness** | 0, the computer's usual priority, to 19, the lowest | 10 |
| Compute queue | **Also heavy** | Command patterns, one a line | Empty |
| Compute queue | **Never heavy** | Command patterns, one a line | Empty |
| Power | **Keep the computer awake while agents work** | On or off | Off |
| Updates | **Automatic updates** | On or off for self-updating copies | On |
| Storage | **Root folder** | Choose with **Change** | See below |
| Startup | **Open at login** | On or off | Off |

**Send with** sets which key sends a message from the composer. When an agent is working, **A message sent while an agent works** decides what your next message does: it steers the agent at its next step, waits in a queue until the turn ends, or can't be sent until the turn ends. [Sessions](sessions.md) covers the composer.

**Default permission mode** is the lowest layer of every Workspace's Permission mode. A Project's own mode, set in its **Security** pane, wins over it, and a Workspace's own mode wins over both. [Agent modes](agent-modes.md) explains the three modes.

The **Compute queue** runs the heavy commands agents start, such as builds and test suites, one at a time so the computer stays usable. **Also heavy** and **Never heavy** add to and remove from the built-in list of heavy commands. Agents can read these settings but can't change them. [Orchestration](orchestration.md) covers the queue.

The **Root folder** is where new Projects and Workspaces are kept. **Change** opens a folder picker, then a question, **Use this root**, that says: "New Projects and Workspaces go there. Existing Workspaces stay where they are. Nothing is moved or deleted." Ensemblr refuses a folder that:

- isn't given by its full path,
- is a file,
- Ensemblr can't write to,
- already holds other items (choose an empty folder, or one Ensemblr used before), or
- belongs to Ensemblr 0.2 or Concierge.

If an environment variable sets the root, the row is locked and names the variable. After the root moves, a notice tells you when the new root's `repos` folder holds repositories that aren't Projects yet. Use **Open Project…** to add them.

**Keep the computer awake while agents work** asks the system not to go to sleep from idleness while any Session runs a turn. While AFK is on for a Session, Ensemblr makes the same request for that Session's running turn, even with this setting off. A system that can't grant the request may still sleep. See [Agent modes](agent-modes.md).

**Open at login** starts Ensemblr in the tray when you log in. Where your system or a Nix configuration decides this, the row says so and is off.

### Updates on this Machine

Under **General**, **Updates** shows what Ensemblr is doing and names the version when it is ready. Choose **Restart to update** there or in the Main window notice. The Ensemblr menu and command palette call it **Restart to Update**. If restarting would stop any work, Ensemblr shows how much and asks first, and asks again if that number grows. It counts running turns, setup and run scripts, programs running in the Dock, commands just submitted there, and unfinished compute jobs. Send is paused while the app waits for the restart request.

If Ensemblr couldn't send the restart request or couldn't confirm it, it keeps the window open and tells you what happened. If an installation fails and the same version is still ready, **Updates** shows that you can try again.

**Dismiss** hides the notice for that version until you quit. Settings still shows the update. If Ensemblr can't replace its copy, the notice says how to proceed and links to a download when one is available. On macOS it may ask you to move the app to Applications and reopen it.

Turning **Automatic updates** off stops checks, downloads and installs on this Machine. Copies managed by Nix or Homebrew name their package manager, and developer builds explain that they cannot update themselves.

If you quit with an update ready, Ensemblr asks its daemon to save it for the daemon's next start. That includes **Stop All Agents and Quit** and closing the last window when there is no tray icon. Closing to the tray leaves the update ready. On macOS, Quit from the Dock gives the app up to 200 ms to finish the deferral.

![The General pane of Settings with the Composer, Timeline, Agents and Language groups](images/settings-general.png)

## Models

| Group | Setting | Options | Default |
| --- | --- | --- | --- |
| New Sessions | **Model** | Any model the Harnesses offer | **Harness default** |
| New Sessions | **Thinking** | **Low**, **Medium**, **High**, **Extra high**, **Max**, as far as the model offers them | **Model's default** |
| Review | **Review model** | Any model | **Same as new Sessions** |
| Review | **Thinking** | As above | **Model's default** |
| Text generation | **Text generation model** | Any model, or **Use default** | A small model Ensemblr picks |
| Text generation | **Thinking** | As above | The model's quickest level |
| Text generation | **Title instructions**, under **Advanced** | Free text, up to 500 characters | Empty |
| Visibility | **Models in the pickers** | A checklist with a filter | All shown |
| Delegation | **Agents delegate** | **On their own**, **When asked** | **On their own** |
| Delegation | **Delegate across Harnesses** | On or off | Off |
| Delegation | **Roles** | Which model plays which role | Empty |

With **Harness default**, each Harness starts on the model it prefers. The review model is the one Review Sessions open on.

### The text generation model

Ensemblr names each Chat tab from its first message. The **Text generation model** row picks the model that writes those names, apart from the Session's own model. Pick one from the list, or choose **Use default** to go back to the small model Ensemblr picks. The row shows `Default:` and that model's name. When no small model runs on this computer, the row reads **First line**, and tabs keep the first line of their first message as their name.

Under **Advanced**, **Title instructions** adds your own text to the prompt for every new Chat tab's title, for example "Keep titles to a few words. Lead with the main subject." Only the first 500 characters are used. Past that, the field shows how many you typed.

![The Text generation group of the Models pane with the Text generation model row](images/settings-text-generation-model.png)

### Visibility and delegation

**Models in the pickers** lists every model by provider. Uncheck the ones you never pick, or use **Hide all** and **Show all** for a provider. At least one model stays visible. The model picker's own stars set your favorite models, which have no row here.

**Agents delegate** decides whether agents hand work to sub-agents on their own or only when you ask. AFK ignores **When asked**. **Delegate across Harnesses** lets a sub-agent run on another Harness's model when its brief names one. **Roles** tells agents which model suits which role when they choose a model for a sub-agent. [Orchestration](orchestration.md) covers delegation.

## Harnesses

The pane has one tab each for **Claude Code**, **Codex** and **Pi**. Every tab shows a readiness pill: **Ready**, **Checking**, **Not installed**, **Can't run**, **Version unreadable**, **Not signed in**, **No models**, **Didn't answer** or **Models unreadable**.

| Group | Setting | Options | Default |
| --- | --- | --- | --- |
| Program | **Executable** | The program Ensemblr runs, with **Choose** and **Reset** | Looked for on your `PATH` |
| Sub-agents (Claude Code) | **Claude Code's sub-agents** | **As Ensemblr Chat tabs**, **As Claude Code's own** | **As Ensemblr Chat tabs** |
| Read-only tools | **Claude Code**, **Pi** | Tools you trust to only read | Empty |

**Executable** says `Looked for on your PATH.` until you pick a program with **Choose**. **Reset** goes back to the `PATH` lookup. With **As Ensemblr Chat tabs**, each sub-agent gets a tab you can follow. With **As Claude Code's own**, Claude Code runs them inside its Session. Agents may use the tools in **Read-only tools** without asking. For Claude Code, only MCP tools (written `mcp__server__tool`) and `Skill` count.

When a Harness isn't installed or signed in, its tab offers the fixes described in [Setup checks and their fixes](#setup-checks-and-their-fixes). Once it is signed in, the tab shows the account and **Sign in again**.

## Variables

The **Variables** pane lists the variables every agent, Run script and terminal gets. Type a `NAME` and a `Value`, then choose **Add**. **Remove** takes one out, after a question. Programs started afterward no longer see it. A name has only letters, digits and underscores and doesn't start with a digit. A Project's own variables win over yours.

**Show documented variables** lists the variables Ensemblr knows, such as the proxy variables and provider keys, and marks each **Not set**, **Secret: kept in the keyring** or **Set by Ensemblr**. Ensemblr sets five variables in every Workspace, and you can't set them: the Workspace's name and path, the root folder, the default branch and a port the Workspace may use. A name that looks like a secret doesn't go in `config.json`. Secrets are covered in [Integrations](integrations.md).

## Git

| Group | Setting | Options | Default |
| --- | --- | --- | --- |
| Branches | **Branch prefix** | **Your GitHub username** (`you/fix-login`), **Custom**, **None** (`fix-login`) | **Your GitHub username** |
| Branches | **Custom prefix** | Text, used with **Custom** | Empty |
| Branches | **Let agents name the Workspace and branch** | On or off | On |
| Commits | **Credit Ensemblr as a co-author** | On or off. Adds a `Co-authored-by` line to agents' commits. | On |
| Push | **Set the upstream on the first push** | On or off | On |
| After merge | **Archive the Workspace** | On or off | Off |
| After merge | **Update the base branch** | On or off | On |
| Archive | **Delete the local branch** | On or off | Off |

These are your defaults for every Project. A Project can override most of them in its own **Git** pane, described under [Repository panes](#repository-panes). [Workspaces](workspaces.md) covers branches and archiving, and [Review](review.md) covers merging.

## Appearance

| Group | Setting | Options | Default |
| --- | --- | --- | --- |
| Interface | **Theme** | **System**, **Light**, **Dark** | **System** |
| Colour | **Status colours** | **Default** (blue, red and green), **Protanopia** and **Deuteranopia** (blue and orange, for red-green), **Tritanopia** (blue and red, for blue-yellow) | **Default** |
| Colour | **Increase contrast** | **System**, **On**, **Off** | **System** |
| Motion | **Reduce motion** | **System**, **On**, **Off** | **System** |
| Code | **Code theme** | **Catppuccin**, **GitHub**, **One Dark Pro**, **Solarized** | **Catppuccin** |
| Code | **Code font** | A font family name | `JetBrainsMono Nerd Font Mono` |
| Code | **Ligatures** | On or off. Joins characters such as `->` and `!=` in code. | On |
| Timeline | **Markdown** | **Default** (headings and spacing as written), **Compact** (tighter, for long answers), **Prose** (wider, for reading) | **Default** |
| Timeline | **Load images from the web** | On or off | On |
| Terminal | **Font** | A font family name | `JetBrainsMono Nerd Font Mono` |
| Terminal | **Size** | 8 to 24 | 12 |
| Terminal | **Scrollback** | 1 to 200 MB of output each terminal keeps | 10 |

**System** follows your operating system's setting. The **View** menu's **Appearance** submenu and the palette (`Theme: Light`, `Theme: Dark`, `Theme: Match System`) change the theme too. **Status colours** changes only the status and diff colours. The shapes stay. **Increase contrast** gives stronger borders and text, and opaque chrome without blur. **Reduce motion** stops the working marks and fades.

Each **Code theme** has a dark and a light cut, and the theme mode picks the cut: Catppuccin has Mocha and Latte, GitHub has Dark and Light, One Dark Pro pairs with One Light, and Solarized has Dark and Light. A row under the picker previews three status swatches: **Needs you**, **Failed** and **Finished**.

If a font family isn't installed, the field says so and the bundled JetBrains Mono shows instead.

![The Appearance pane showing the Interface section (theme, status colours, contrast, motion) and the Code section (code theme with light and dark previews, code font)](images/settings-appearance.png)

With **Load images from the web** on, the pictures an answer links to over `https` show in the timeline. Off, each picture waits for you to choose **Load image**.

## Integrations

The pane's first section is **Dictation**. Its other sections hold Linear and secrets, which [Integrations](integrations.md) covers.

**Dictation** is on by default and puts a microphone in the composer. Speech turns into text on this computer, and the audio never leaves it. Dictation needs a speech model, and you choose which one:

- **Cohere Transcribe 2 Nano**, the default: a 503 MB download. It understands Arabic, Chinese, Dutch, English, French, German, Greek, Italian, Japanese, Korean, Polish, Portuguese, Spanish and Vietnamese.
- **Whisper base**: a 78 MB download, English only.

Each model has a row that shows where it stands and offers **Download**, **Resume**, **Cancel**, **Remove** and **Download again**. After the download, dictation works offline.

Dictation records through PipeWire on Linux and Core Audio on macOS. On x86-64 computers it needs a processor with AVX, AVX2, FMA and F16C. Without them the row says **Dictation isn't available on this computer.** When it fails, the row names the cause, for example a missing microphone, an unreachable audio server, a damaged download or a full disk.

## Environments

The **Environments** pane lists your Machines and the Fleet. [Environments](environments.md) covers it.

## Diagnostics

Diagnostics shows whether everything Ensemblr needs is in place. Its **Setup** section lists the checks, and it says either `Ensemblr is ready: at least one Harness runs.` or `No Harness runs yet. Each check below says how to fix it.` Later sections cover the rest:

- **Daemon** shows the daemon's **Version**, the **Settings file**'s place and the **Root folder**. With **Developer mode** on, it also shows the **Protocol**, raw checks and the log.
- **Copy diagnostics bundle** copies a bundle for a bug report and saves it, with a **Show in folder** button. The bundle leaves out the account's email. Its menu name is **Copy Diagnostics Bundle**.
- **Compact store** asks **Compact the store?** and then **Compact now**. Ensemblr pauses its history for a moment while it compacts, then says how many MB it reclaimed.
- **Setup wizard** shows when the wizard finished, or **Not finished yet**, and **Re-run wizard** starts it again. It changes nothing you set. The menu and palette name is **Setup Wizard…**. The [Ensemblr guide](README.md) describes the wizard.

**Check Setup Again** in the menus runs every check again.

## Shortcuts

The **Shortcuts** pane is the keyboard reference. [Keyboard shortcuts](#keyboard-shortcuts) lists every key. The pane's line says `Shortcuts can't be changed yet.`

## Experimental

| Setting | Options | Default |
| --- | --- | --- |
| **Start Run scripts after setup** | On or off. A Workspace's Run scripts start once its setup finishes. | Off |
| **Developer mode** | On or off. Diagnostics also shows the protocol, raw checks and the log. | Off |

[Terminals](terminals.md) covers Run scripts.

## About

About shows the version, the **Build** (**Debug** or **Release**), how Ensemblr was **Installed** (**Mac app** or **Built from source**), the **Creator**, the **App id**, the **Background service**'s version, the **License**, the **Rust crates**' licenses and the **Open source software** credits. **Copy version info** copies a report for bug reports. The report is always in English.

## Repository panes

Below the **You** group, the **Repository** group holds eight panes about one Project: **Variables**, **Secrets**, **Issues**, **Git**, **Scripts**, **Settings file**, **Actions** and **Security**. Pick a Project in the list at the top of the group first. Until you do, the panes are off and the page says `Choose a Project in the list on the left to see its settings.` The picker's choice stays as you move between panes. From a Workspace, the **Workspace** menu's **Repository** submenu and the **Repository Settings…** command open these panes directly.

Except for **Issues**, each pane reads three layers: the Project's `.ensemblr/settings.toml`, your own settings for this Project, and your `config.json`. A row shows `In effect:` with the value and where it comes from: `settings.toml`, `your own value`, `a config.json rule`, `config.json` or `the default`. **Set in … places** lists every layer that sets the key. Where you can override a value, a field labeled **Your override** holds yours, and the first choice of a switch, **Default (on)** or **Default (off)**, defers to the lower layers. If the file doesn't parse, its values are ignored and nothing writes to it until you fix it. [Terminals](terminals.md) has the full `.ensemblr/settings.toml` reference.

Ensemblr never writes a Project's own checkout. Changes to `settings.toml` go onto a Workspace's branch and reach the Project when that branch merges.

| Pane | What you edit |
| --- | --- |
| **Variables** | **In effect** lists the variables this Project's agents, Run scripts and terminals get, and where each comes from. **Yours** holds your own, one `NAME=value` a line, for this Project on this computer. `settings.toml` wins over them name by name, and they win over `config.json`. |
| **Secrets** | The secrets this Project's agents get. [Integrations](integrations.md) covers it. |
| **Issues** | Which Linear teams and projects and which Kaneo projects belong to this repository. **Add** opens a search, and **Remove** takes one out. **Share** appears when only this clone uses the list. [Integrations](integrations.md#which-issues-belong-to-which-repository) covers it. |
| **Git** | **Branch from**, **Branch prefix**, **Remote**, **Delete the branch on archive**, **Archive after merge**, **Update the base after merge**, **Set the upstream on push**, **Upstream issues** and **Files to copy** (ignored files a new Workspace gets from the checkout, separated by commas). **Branch from** can follow the Project's default branch. |
| **Scripts** | **Writes to** picks the Workspace whose `settings.toml` takes your changes. **Lifecycle** has the **Setup** and **Archive** commands. **Run scripts in** picks **Several Workspaces at once** or **One Workspace at a time**. **Run after setup** starts the default Run script when setup finishes. **Run scripts** lists the commands the Dock's Run tab starts, each with an icon, and **Default script** picks the first one. **Add a Run script** takes a name and a command. If there's no Workspace to write to, **Create a Workspace for scripts** makes one. |
| **Settings file** | Handles edits made directly in the Project's checkout. When the checkout's `.ensemblr/settings.toml` has edits that are on no branch, pick a Workspace in **Publish to**, choose **Preview merge** to see the lines that change, then **Publish to** that Workspace. A merge with conflicts changes neither file, so you edit the Workspace's file by hand. **Restore** puts the checkout's file back to its last commit after the edits are safe on a branch, and keeps a copy of the edited file. |
| **Actions** | **Action prompts** steer **Code review**, **Create pull request**, **Fix errors**, **Resolve conflicts**, **Branch names** and **Every new chat**. **Your text** steers an action for you only and replaces the shared text. **Shared in settings.toml** shows the team's text. |
| **Security** | The Project's **Permission mode**: **Follow config.json**, **Workspace trusted**, **Approval required** or **Read only**. A Workspace's own mode wins over it. |

## Languages

Ensemblr's UI ships in eleven languages. In **General**, **Language**, choose **Match system** or one of these, each shown under its own name:

| Language | Name in the picker | Value in `config.json` |
| --- | --- | --- |
| English | English | `en` |
| German | Deutsch | `de` |
| Spanish | Español | `es` |
| French | Français | `fr` |
| Italian | Italiano | `it` |
| Russian | Русский | `ru` |
| Greek | Ελληνικά | `el` |
| Japanese | 日本語 | `ja` |
| Korean | 한국어 | `ko` |
| Chinese, simplified | 简体中文 | `zh-Hans` |
| Chinese, traditional | 繁體中文 | `zh-Hant` |

**Match system**, the default, uses your system's first preferred language when Ensemblr ships in it, and English otherwise. A change applies at once in every window, the menu bar and the tray. The language affects only what Ensemblr draws. Agents answer in the language you write in, and prompts Ensemblr writes for agents, the CLI, git, GitHub, Linear and logs stay in English.

## Keyboard shortcuts

Open the reference with **Keyboard Shortcuts** in the **Help** menu, `⌘/` on macOS or `Ctrl+/` on Linux, or from the **Shortcuts** pane. It has a filter that matches what a shortcut does, its keys or its scope. Shortcuts can't be changed yet.

![The Keyboard shortcuts dialog listing the Global shortcuts with their keys](images/settings-shortcuts.png)

On macOS, `⌘` is Command, `⌥` is Option, `⌃` is Control and `⇧` is Shift. On Linux, `Ctrl` takes `⌘`'s place and `Alt` takes `⌥`'s. Where a chord differs between the platforms, the table gives both. Where a platform has no such shortcut, the column says `none`.

### Global

These work anywhere in the Main window.

| Action | macOS | Linux |
| --- | --- | --- |
| Settings… | `⌘,` | `Ctrl+,` |
| Command Palette… | `⌘K` | `Ctrl+K` |
| Keyboard Shortcuts | `⌘/` | `Ctrl+/` |
| New Workspace | `⌘N` | `Ctrl+N` |
| Create Workspace from… | `⇧⌘N` | `Ctrl+Shift+N` |
| Open in Editor | `⌘O` | `Ctrl+O` |
| Go to File… | `⌘P` | `Ctrl+P` |
| Toggle Sidebar | `⌘B` | `Ctrl+B` |
| Toggle Right Panel | `⌥⌘B` | `Ctrl+Alt+B` |
| Toggle Dock | `⌥⌘J` | `Ctrl+Alt+J` |
| Next Workspace | `⌥⌘↓` | `Ctrl+Alt+Down` |
| Previous Workspace | `⌥⌘↑` | `Ctrl+Alt+Up` |
| Jump to Needs You | `⌘J` | `Ctrl+J` |
| Next Region | `F6` | `F6` |
| Previous Region | `⇧F6` | `Shift+F6` |
| Go to Linear | `⇧⌘L` | `Ctrl+Shift+L` |
| All Files | `⇧⌘E` | `Ctrl+Shift+E` |
| Changes | `⇧⌘G` | `Ctrl+Shift+G` |
| Uncommitted Changes | `⌥⌘U` | `Ctrl+Alt+U` |
| Keep Preview Tab Open | `⇧⌘O` | `Ctrl+Shift+O` |
| New Chat Tab | `⌘T` | `Ctrl+T` |
| Close Tab | `⌘W` | `Ctrl+W` |
| Reopen Closed Tab | `⇧⌘T` | `Ctrl+Shift+T` |
| Next Tab | `⌘}` | `Ctrl+}` |
| Previous Tab | `⌘{` | `Ctrl+{` |
| Go to Tab 1 to 8 | `⌘1` to `⌘8` | `Ctrl+1` to `Ctrl+8` |
| Go to Last Tab | `⌘9` | `Ctrl+9` |
| Stop | `⌘.` | `Ctrl+.` |
| Focus Composer | `⌘L` | `Ctrl+L` |
| Collapse or Expand Tool Calls | `⌃O` | `Alt+O` |
| Previous Prompt | `⌃⌘↑` | `Ctrl+Shift+Up` |
| Next Prompt | `⌃⌘↓` | `Ctrl+Shift+Down` |
| New Terminal | `⌃⇧\`` | `Ctrl+Shift+\`` |
| Run or Stop Default Script | `⌘R` | `Ctrl+Shift+R` |
| Close Window | `⇧⌘W` | `Ctrl+Shift+W` |
| Quit Ensemblr | `⌘Q` | `Ctrl+Q` |
| Hide Ensemblr | `⌘H` | none |
| Hide Others | `⌥⌘H` | none |
| Minimize | `⌘M` | none |
| Close (the nearest layer: a drag, a menu, a dialog or a field) | `Esc` | `Esc` |

### Composer

These work while the composer has focus.

| Action | macOS | Linux |
| --- | --- | --- |
| Send (see **Send with** in General) | `↩` or `⌘↩` | `Enter` or `Ctrl+Enter` |
| Send Now | `⇧⌘↩` | `Ctrl+Shift+Enter` |
| Queue Follow-up | `⌥↩` | `Alt+Enter` |
| Choose Model | `⌥P` | `Alt+P` |
| Next Thinking Level | `⌥T` | `Alt+T` |
| Plan Mode | `⌥⇧P` | `Alt+Shift+P` |
| AFK | `⌥⇧A` | `Alt+Shift+A` |
| Post Comment (a review comment's composer) | `⌘↩` | `Ctrl+Enter` |

In the model picker, `⌘1` to `⌘9` on macOS and `Ctrl+1` to `Ctrl+9` on Linux pick the numbered row.

### Workspace

| Action | macOS | Linux |
| --- | --- | --- |
| Move Workspace Up or Down (sidebar list) | `⌥↑` or `⌥↓` | `Alt+Up` or `Alt+Down` |
| Jump to Latest (timeline) | `End` | `End` |
| Next Terminal (Dock) | `⌃PgDn` | `Ctrl+PgDn` |
| Previous Terminal (Dock) | `⌃PgUp` | `Ctrl+PgUp` |
| Copy (focused terminal) | `⌘C` | `Ctrl+Shift+C` |
| Paste (focused terminal) | `⌘V` | `Ctrl+Shift+V` |
| Next Change (code view) | `F7` | `F7` |
| Previous Change | `⇧F7` | `Shift+F7` |
| Next Changed File | `⌥F7` | `Alt+F7` |
| Previous Changed File | `⌥⇧F7` | `Alt+Shift+F7` |
| Add Comment (code view) | `↩` | `Enter` |
| Find Issues (Issues view) | `⌘F` | `Ctrl+F` |
| Close Settings | `Esc` | `Esc` |

### Board

These work on the [Board](workspaces.md#the-board).

| Action | macOS | Linux |
| --- | --- | --- |
| Open | `↩` | `Enter` |
| Select Left, Right, Up or Down | arrow keys | arrow keys |
| Move Card Left, Right, Up or Down | `⌥` with an arrow key | `Alt` with an arrow key |
| Card Menu | `⇧F10` | `Shift+F10` |

### Menus, dialogs, suggestions and pickers

| Where | Keys |
| --- | --- |
| Menus | `↑` and `↓` move through the items, `→` opens a submenu, `↩` picks, `Esc` closes. |
| Dialogs | `↩` confirms, `Esc` cancels, `Tab` goes to the next field. |
| The composer's `@`, `/` and `#` suggestions | `↑` and `↓` move through them, `Tab` takes the suggestion, `Esc` closes. |
| Pickers (the palette, the model picker, the Open in menu) | `↑` and `↓` move through the list, `↩` opens what is selected, `Esc` closes. In the Open in menu, `1` to `9` pick a target by its number. |

`Tab` and `Shift+Tab` also move the keyboard between controls.

## The command palette

Open the palette with **Command Palette…**, `⌘K` on macOS or `Ctrl+K` on Linux. Type to search. It matches names loosely, so a few letters from the start of each word is enough. The field says `Search commands, Workspaces, chats and files`, and the footer hints are `move`, `open` and `close`.

![The command palette with a typed query and matches grouped as Commands, Workspaces and Chats](images/settings-command-palette.png)

With an empty field, the palette shows **Recent**, your last picks, and **Recently opened**, the Workspaces you opened last. Once you type, it groups matches under these headings, each showing its best five:

| Group | What it holds |
| --- | --- |
| **Commands** | Every command in the menus, plus `Settings: <pane>`, `Theme: <theme>` and `Move to <column>` for the selected Workspace. |
| **Workspaces** | Workspaces, by name or branch. |
| **Projects** | Projects. A pick shows the Project in the sidebar. |
| **Chats** | Sessions, by their tab's name. A pick opens the tab in its Workspace. The row names the Workspace. |
| **Files** | The selected Workspace's files, up to eight. A pick opens the file in a tab. |

The groups sort by their best match. If the Workspace's files are still being listed, the palette says `Still listing this Workspace's files.` If nothing matches, it says `Nothing matches.` A command that can't run right now is shown, and choosing it explains why in a message. The macOS-only commands (**Hide Ensemblr**, **Hide Others**) don't appear on Linux.

## Open in

**Open in** opens the selected Workspace's folder in an app on this computer: an editor, a terminal or a file manager. It sits in the title band while a Workspace shows, as a button split in two. The main part shows the primary app's icon and opens the Workspace in it. `⌘O` or `Ctrl+O` does the same. The chevron opens a menu of every app Ensemblr found.

The menu groups the apps by kind (editors first, then terminals, then file managers), with a line between kinds. The first nine have a number key. The first time, the primary is a preferred editor if one is installed. After that, the primary is the app you used last. The menu ends with **Copy Path**, which copies the Workspace's folder, and **Look for Apps Again**, which scans again. If Ensemblr finds no app, the menu says `No editor, terminal or file manager found`. **Open in…** in the Workspace menu and the palette open the same menu.

![The Open in menu listing editors, terminals and file managers with number keys, ending with Copy Path](images/settings-open-in.png)

- On macOS, Ensemblr looks for a fixed list of apps: Visual Studio Code, Visual Studio Code Insiders, Cursor, Zed, Sublime Text, BBEdit, Nova, TextMate and Xcode; the terminals Terminal, iTerm2, Warp, Ghostty, Alacritty, WezTerm and kitty; and Finder. That list is complete: Ensemblr shows only these apps, and only those that are installed.
- On Linux, Ensemblr lists the apps your desktop knows from its `.desktop` files, sorted into editors, terminals and file managers. A terminal app opens through your primary terminal.

If an app doesn't start, a message says so, and says its exit status when it has one. If the app has gone, refresh the list and pick another.

## Setup checks and their fixes

Setup checks look at what Ensemblr needs. They show in **Diagnostics**, in the setup wizard and in a setup popover in the footer. Each check is in one of four states: **Not checked**, **Checking**, **Ready** or **Needs fixing**. A check that is ready but has something to look at shows a short word, such as **Low on space** or `Works · untested version`. `Works · untested version` means the Harness is older than the versions tested with Ensemblr. A Harness newer than those versions is **Ready**. In **Diagnostics**, the setup wizard and **Settings > Harnesses**, it has a small **!** beside it. It should work normally, but Ensemblr may not fully support some new features. Point at the **!** to read this in the app.

| Check | What it looks at |
| --- | --- |
| **config.json** | Whether the file parses. |
| **Ensemblr's store** | Whether the store opens, and whether the disk is **Low on space**. |
| **Root folder** | Whether Ensemblr can keep its clones and Workspaces there, and whether another copy of Ensemblr may use it (**Folder in use**). |
| **Login shell** | Whether your login shell's `PATH` reaches every agent. Otherwise agents get Ensemblr's own (**Default PATH**). |
| **Keyring** | Whether secrets are kept in the system keyring (**Not answering** or **Kept in a file** are the other results). |
| **Git** | Whether git is installed and new enough for worktrees. |
| **GitHub CLI** and **GitHub sign-in** | Whether `gh` is installed and signed in to github.com. Pull requests don't work without both. |
| **Linear** | Whether a Linear account is connected, or needs signing in again. |
| One check per Harness | Claude Code, Codex and Pi: installed, version readable, signed in, offering a model. |

A check that fails says why and offers one or more fixes as buttons. Choose **Check again** under a check, or **Check all again** for all of them, when you've fixed something outside the app.

Ensemblr is ready once one Harness runs. Gaps elsewhere only limit what you can do: without GitHub, pull requests don't work, and without Linear, Workspaces can't link to issues.

![Diagnostics with Claude Code ready, Codex needing sign-in, an install in progress for git, and Install and Sign in buttons for the GitHub CLI](images/settings-setup-checks-fixes.png)

### The kinds of fix

| Button | What it does |
| --- | --- |
| **Install** | Ensemblr runs the program's own installer. macOS only (below). |
| **Sign in** | Ensemblr starts the program's own sign-in and waits for it to end. macOS and Linux. |
| **Run in a terminal** | Starts `glab`'s GitLab sign-in in a Dock terminal of the selected Workspace, which must be on this computer. |
| **Copy** | Copies the command, which you run in your own terminal before checking again. |
| **Open instructions** | Opens the vendor's install page. |
| **Open** `<pane>`, **Open config.json** | Opens the Settings pane or the file that holds the problem. |
| **Choose program** | Picks the Harness program by hand, for a program installed somewhere unusual. |
| **Choose another folder** | Picks another root folder. |

**Install** works on macOS for git, `gh`, Claude Code and Codex. The line under the button says what runs and where it comes from:

- git: opens Apple's installer for the Command Line Tools. Finish it in the window that opens.
- `gh`: runs Homebrew's `gh` formula when Homebrew is found, and otherwise downloads `gh` from GitHub's releases, checks its signature and unpacks it to `~/.local/bin/gh`.
- Claude Code: runs Anthropic's installer from claude.ai, or Homebrew's `claude-code` cask.
- Codex: runs OpenAI's installer from chatgpt.com, or Homebrew's `codex` cask.

Install never asks for an administrator password. When Homebrew is found, Ensemblr offers two ways side by side. For `gh`, **Install** runs Homebrew's formula and **Use GitHub's release** downloads it from GitHub. For Claude Code and Codex, **Install** runs the vendor's installer and **Use Homebrew** runs the cask. While an install runs, you can open its output, and **Stop** ends it. If it fails, you see the last lines it printed, **Try again** and the command to run yourself. Pi has no Install button: its row offers the command to copy and its page.

On Linux there is no Install button. Each missing program offers its command to copy or its page, and **Choose program** for a Harness. git's fix on Linux is its download page.

**Sign in** works for Claude Code, Codex and `gh`:

- Claude Code and Codex open their own sign-in in your browser. Claude Code also offers **Use a Console account**, which uses an Anthropic Console account instead of a subscription.
- `gh` signs in to github.com in your browser. Ensemblr shows the one-time code to enter on the page, with **Open page** and a **Copy** button, until `gh` is signed in. It then sets up git's credentials, and sets git's `user.name` and `user.email` when both are unset.
- Pi has no Sign-in button. Its providers are set up inside Pi, and the row opens Pi's documentation.

A sign-in gives up after 15 minutes. Once a Harness is signed in, its **Harnesses** tab shows the account, and **Sign in again** starts the sign-in once more. The program keeps the credentials. Ensemblr never sees them, and the account's email stays out of the diagnostics bundle.

## The tray

Ensemblr keeps an icon in the system tray on Linux and in the menu bar on macOS. The icon turns blue while at least one Workspace needs you, and its tooltip says `A Workspace needs you` or `<n> Workspaces need you`. On Linux, the tray uses the StatusNotifierItem protocol, so the desktop must show such tray icons.

The tray menu has:

- **Open Ensemblr**, which shows the Main window, followed by every live Workspace where an agent runs or waits, up to twelve, with the waiting ones first. A pick opens that Workspace.
- **Quit Ensemblr** and **Stop All Agents and Quit…**.

When you close the last window, Ensemblr keeps running. A notice, `Ensemblr is still running`, says it stays in the tray, and how many agents keep working. Open it again from the tray. **Quit Ensemblr** quits the app while the daemon keeps agents working, and a notice says how many. **Stop All Agents and Quit…** asks `Stop <n> Sessions and quit?` and warns that every agent on this Machine stops mid-turn, and so does its daemon. Agents on other Machines keep running. Choose **Stop and quit** to confirm.

Desktop notifications tell you when a Session finishes, needs you or fails, when a plan is ready for review, and when a script waits for a password. They show only while the Main window isn't the one you're in or the Session's tab isn't on screen. **Notify me when an agent needs me** and **Play a sound** in General control them.

| | macOS | Linux |
| --- | --- | --- |
| Where the icon is | The menu bar | The system tray |
| Notifications | The system notification center. Activating one reopens the app. On the lock screen, an agent's notice says only `An agent has an update.` and names no Workspace or Session. | `org.freedesktop.Notifications`. A click opens the Workspace and tab. |
| Open at login | The app's login item | An autostart entry that starts the app hidden |
| App menu | **Hide Ensemblr** and **Hide Others** exist | They don't exist |

## See also

- [Terminals](terminals.md): the full `.ensemblr/settings.toml` reference, setup and Run scripts.
- [Integrations](integrations.md): GitHub, Linear, secrets and the Ensemblr Bridge.
- [Agent modes](agent-modes.md): Permission modes, Plan Mode and AFK.
- [Sessions](sessions.md): the composer, models and thinking levels.
- [Workspaces](workspaces.md): branches, archiving and the Board.
- [Environments](environments.md): Machines and the Fleet.
- [The `ensemblr` CLI](cli.md)
