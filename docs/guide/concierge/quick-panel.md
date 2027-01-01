# The Quick panel, sharing and the tray

The Quick panel is a small box near the top of the screen where you ask a question without opening the Main window. This page covers the panel, the global shortcuts that open it, the Share picker that takes in files, links and text from other apps, and the tray icon (Linux) or menu-bar icon (macOS) that keeps Concierge in reach when no window is open.

Setting up a shortcut or a share entry differs by desktop. [Opening the Quick panel on Linux](../../linux-quick-panel.md) and [Sending files, links and text to Concierge on Linux](../../linux-share.md) cover those steps per desktop. This page covers what the features do and what differs on macOS.

## Open the Quick panel

These open the panel. The global shortcut and the command also close it again when it is already open and focused. The tray icon and the **Window** menu only open it, or bring it forward when it is open already:

| From | How |
| --- | --- |
| The global shortcut | Linux: the key your desktop assigns, suggested as `Ctrl+Alt+Space`. macOS: `⌃⌥Space` (Control-Option-Space). |
| The tray icon (Linux) or menu-bar icon (macOS) | Choose **Quick panel**. |
| The macOS menu bar | Choose **Quick panel** in the **Window** menu. |
| A command | `concierge-app --quick-panel`. Run while Concierge is already running, it works like the shortcut. On macOS the program is `/Applications/Concierge.app/Contents/MacOS/concierge-app`. |

Esc closes the panel from inside it.

On Linux, Concierge asks the desktop for the shortcut through the XDG GlobalShortcuts portal. Desktops without that portal need the command bound to a key by hand; the Linux page lists KDE Plasma, GNOME, Hyprland, Sway and COSMIC. On macOS the app registers `⌃⌥Space` with the system itself and needs no Accessibility permission. If another app already holds that key, the shortcut stays off and the panel still opens from the menu-bar icon.

### Change or check the shortcut

Open **Settings** and choose **Hotkeys**. **Global shortcuts** lists **Open or close the Concierge Quick panel** and the shortcut that sends text to the Share picker (see [Send text from anywhere](#send-text-from-anywhere)) with the keys each one is on.

- On Linux, **Change…** opens your desktop's own shortcut settings, because the desktop owns these keys. When the desktop has no portal, Settings shows the command to bind, with a button that copies it.

  ![Global shortcuts on Linux with a Change… button beside each pair of keys](images/quick-panel-hotkeys-change.png)

  ![Global shortcuts on Linux without a portal: both Not set, each with the command to bind](images/quick-panel-hotkeys-no-portal.png)
- On macOS, Settings shows the keys and has no **Change…** button. Concierge can't change them yet. If another app already holds them, each row says so.

  ![Global shortcuts on macOS with the Quick panel on Control-Option-Space and copied text on Control-Option-S](images/quick-panel-hotkeys-mac.png)

  ![Global shortcuts on macOS while another app holds the keys: both rows are Not set and say so](images/quick-panel-hotkeys-taken.png)

**Send messages with** in the same section chooses the send key for the Main window and the Quick panel. See [Tasks](tasks.md).

## Ask a question

![The Quick panel with nothing asked yet](images/quick-panel-idle.png)

Type in the box and press the send key. By default Enter sends and Shift+Enter (`⇧Enter` on macOS) adds a new line. If you chose Ctrl+Enter (`⌘Enter` on macOS) in Settings, that sends and Enter adds a new line. The line under an answer says which key asks. The box grows as you type.

![The Quick panel holding a question of several lines](images/quick-panel-long-draft.png)

The first question starts a new Chat. It uses the Harness and settings you chose under **Defaults for new Tasks**, so a Chat started here behaves like one started in the Main window. It appears in the sidebar, and every further question you type goes into the same Chat until you close the panel. The next time you open it, your first question starts another Chat.

Before you ask the first question, the box can show two buttons:

- A button naming the Harness. Each click moves to the next installed Harness, such as Claude Code, Codex or Muse Code. It disappears once the Chat exists, because a Task's Harness can change only until its first message.
- An Account button, when your Accounts offer a choice. Its tooltip names the Account the next click moves to. It also disappears once the Chat exists.

![The Quick panel with a Claude Code button and an Account button beside the box](images/quick-panel-buttons.png)

The box keeps what you typed. If you close the panel before asking the first question, what you typed is there the next time you open it. A draft you typed after that waits in the Chat's Composer in the Main window.

While an update waits to restart Concierge, a line under the box says "Sending is paused while the app asks to restart."

![The Quick panel saying Sending is paused while the app asks to restart](images/quick-panel-sending-paused.png)

### Attach files

Drop files on the panel, or paste files or a picture into the box. Each one shows as a chip under the field and goes out with the next question. If Concierge can't take a file, a red line under the box says why.

![A red line in the Quick panel saying a Folder can't go with a message](images/quick-panel-refused-attachment.png)

![The Quick panel with a pasted picture and a PDF waiting as chips](images/quick-panel-attachments.png)

### Read the answer

The panel grows to show the answer as it streams in. It shows your question, a line saying what the agent is doing ("Claude is thinking…", or how many tool calls it made), the answer with its copy control, and a notice if the turn was stopped. A failed turn says what went wrong and what to do, as in the Main window, with the error under **Details**. **Sign in** and **Open diagnostics** go on in the Main window. A longer answer scrolls inside the panel. The output of a Subagent isn't shown; the panel shows the agent's own answer.

![The Quick panel showing a question and Claude is thinking…](images/quick-panel-thinking.png)

![The Quick panel after a failed turn: Claude Code isn't signed in, or its sign-in has expired, with Details and a Sign in button](images/quick-panel-failed.png)

![The Quick panel with a notice that Claude stopped because the Task moved out of its Project](images/quick-panel-stopped.png)

![The Quick panel with an answer and a permission card](images/quick-panel-answering.png)

When the agent asks you Questions, they appear in the panel as the same cards the Main window shows, and the panel grows to hold them. The keyboard goes to the cards unless you are typing a new question in the box.

![The Quick panel with a question card offering two layouts and a text preview](images/quick-panel-question.png)

The panel can't grant a permission. When the agent needs one, the panel shows "Claude needs permission to go on" with the line "Answer it in the Main window." and a **Review permission** button that opens the permission there. See [Access](access.md).

### Pop out and close

Once the Chat exists, a **Pop out** button appears beside the box. It opens the Chat in the Main window.

Esc closes the panel and the Chat goes on in the sidebar. The agent keeps working, and Questions or permissions keep waiting there. The tray or menu-bar icon turns yellow and its tooltip says how many Tasks need you.

### Before Concierge is set up

If no Harness is installed and signed in, the panel shows "Concierge isn't set up yet." and an **Open Concierge** button that opens the Setup screen. See [the Concierge overview](README.md#install-and-sign-in).

![The Quick panel saying Concierge isn't set up yet, with an Open Concierge button](images/quick-panel-setup.png)

### What the panel looks like on each desktop

On KDE Plasma the desktop blurs what is behind the panel. Elsewhere the panel's background is nearly opaque so the text stays readable. On Hyprland the panel's layer namespace is `concierge-quick-panel`, for a `layerrule`. GNOME has no layer shell, so the panel is a borderless window there and GNOME decides where it goes. The Linux page has the details.

## Share files, links and text to Concierge

Other apps can send files, links and text into a Task's Composer. By default the Share picker opens first, and you choose the Task. A command that names its destination with `--task` or `--new` skips the picker (see [On Linux](#on-linux), [On macOS](#on-macos) and [the CLI](cli.md)). Nothing reaches an agent until you press Send.

![The Share picker with two files waiting](images/quick-panel-share-picker.png)

The picker is headed **Send to Concierge**. At the top it shows what is being shared. Below that are a **Find a Task** search field, a **New Task** row and your recent Tasks with their Project and how long ago they were active. Typing narrows the list to Tasks whose Title or Project holds every word.

| Key | What it does |
| --- | --- |
| `↑` `↓` | Move between the rows. |
| `Tab` | Choose the Project a new Task goes in. |
| `Enter` | Put what you are sharing in the chosen Task's Composer and open it. |
| `Esc` | Close the picker and share nothing. |

`Tab` steps through no Project and then each Project, and `Shift+Tab` steps back.

![The Share picker with a screenshot, its New Task row set to the Taxes 2026 Project](images/quick-panel-share-project.png)

Text and links show with their title above the search field:

![The Share picker holding a link and some text, narrowed to one Task by the letters typed](images/quick-panel-share-link.png)

Files become Attachments. Text and links go into the message field. What comes in is treated as untrusted and cut down: Concierge keeps at most 20 files, 20 links of at most 8 KiB each and the first 100,000 bytes of text, and the picker tells you what it left out.

![The Share picker with 20 files and a long text, saying 5 files were left out and the text was cut](images/quick-panel-share-left-out.png)

### On Linux

Linux has the most ways in. [Sending files, links and text to Concierge on Linux](../../linux-share.md) explains each one:

- Open with, through the "Send to Concierge" desktop entry.
- The Dolphin, Nautilus, Nemo and Thunar menus, and KDE's Share menu. These come with the Nix package, not the AppImage.
- The browser extension for Firefox, Chromium, Chrome and Brave, which adds a context menu item for a page, link, image or selected text. It comes with the Nix package.
- `concierge://share` links and bookmarklets.
- The `concierge share` command, for example `concierge share notes.md report.pdf`, or piped text. `--task TASK` or `--new` puts the Share straight into that Task's Composer or a new Chat's, with no picker.

### On macOS

Share to Concierge from any app with a Share menu: files in Finder, a page or selected text in Safari, a picture in Photos. macOS leaves a new entry in that menu off, so turn it on once:

1. Open Concierge from Applications, so that macOS knows it.
2. Open **System Settings** › **General** › **Login Items & Extensions**. On macOS 14, open **System Settings** › **Privacy & Security** › **Extensions**.
3. Open **Sharing** and turn on **Concierge**.

After that, choose **Share**, then **Concierge**, and the Share picker opens over the app you are in. If Concierge isn't running, this starts it without the Main window. The Share menu offers Concierge for at most 100 pictures or films at once.

There are three more ways in:

- **Open With** in Finder, for pictures, PDFs, text, audio and video. Concierge never becomes the app that opens a file by default.
- `concierge://share` links and bookmarklets. A link carries text, a link and a title, for example `concierge://share?text=Hello&url=https%3A%2F%2Fexample.com&title=Example`. It can't attach a file or choose a Task.
- The global shortcut `⌃⌥S`, **Send copied text to Concierge**, opens the picker with the text on the clipboard.

The app's command line takes the same things directly: `concierge-app --share [--task ID | --new] [--text TEXT] [--url URL] [--title TITLE] [FILE | URL ...]`. With `--task` or `--new` it skips the picker. Run it from `/Applications/Concierge.app/Contents/MacOS/concierge-app`.

A Services entry and the browser extension aren't built for macOS. `concierge share` doesn't work on macOS: it refuses to run.

### Send text from anywhere

On Linux the shortcut is named **Send selection to Concierge** and is suggested as `Ctrl+Alt+S`. It sends the text you selected on screen, or the clipboard's text when nothing is selected. Where the desktop has no portal, bind `concierge-app --share-selection` to a key. On macOS the same shortcut is named **Send copied text to Concierge** and reads the clipboard.

![The Share picker saying Reading the selected text…](images/quick-panel-share-reading-selection.png)

If nothing is selected and the clipboard holds no text, Concierge says "No text is selected, and the clipboard holds none."

![The Share picker with a red line saying no text is selected and the clipboard holds none](images/quick-panel-share-no-selection.png)

## The tray icon and the menu-bar icon

Concierge puts an icon in the tray on Linux and in the menu bar on macOS so it stays in reach when no window is open. On Linux, a click opens the Main window, and the icon also has a menu. On macOS, a click opens the menu:

| Item | What it does |
| --- | --- |
| **Open Concierge** | Opens the Main window. |
| **Quick panel** | Opens the Quick panel, or brings it forward when it is open. |
| **New Chat** | Starts a new Chat in the Main window. |
| **Check for Updates** | Opens the Main window and checks for a new version. If Concierge can't check, it opens **Settings** at **General**. |
| **Settings…** | Opens Settings. |
| **Quit** | Ends Concierge. |

The desktop or macOS draws this menu, so it looks different on each. The picture is a stand-in that shows its items.

![A drawing of the tray menu: Open Concierge, Quick panel, New Chat, Check for Updates, Settings… and Quit](images/quick-panel-tray-menu.png)

While a Task waits for you, either to allow something or to answer Questions, the icon turns yellow and its tooltip reads "A Task needs you" or "3 Tasks need you". The system draws both; the picture is a stand-in.

![A drawing of the yellow tray icon with the tooltip A Task needs you](images/quick-panel-tray-attention.png)

Closing the Main window leaves Concierge running when the icon is there, so Automations still run and the Quick panel still answers. The app starts hidden at login when **Open at login** is on in **Settings** under **General**.

On macOS, `⌘Q` closes all windows and Concierge stays in the menu bar; quit it from the icon's **Quit**. On Linux, `Ctrl+Q` quits from any Concierge window.

GNOME shows no tray icons without the AppIndicator extension. Without it, closing the Main window leaves Concierge running with no icon; open the window again by starting Concierge from the app launcher. If Concierge can't add its icon, the Main window says so, and it says whether closing the window leaves Concierge running or quits it.

## See also

- [The Concierge overview](README.md) for install, setup and the Main window.
- [Tasks](tasks.md) for the Composer, Attachments and Questions the panel shares.
- [Opening the Quick panel on Linux](../../linux-quick-panel.md)
- [Sending files, links and text to Concierge on Linux](../../linux-share.md)
- [The `concierge` command-line client](cli.md)
