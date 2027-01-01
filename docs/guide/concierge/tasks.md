# Tasks

A Task is one piece of work you give to Claude: a conversation and whatever it produces. This page covers how you start a Task, how you write to it, and what you see while it works.

A Task is a **Chat** when it has no Folder attached, and a **Cowork task** when it has one, so Claude can work with the files in it. Both are the same kind of Task; attaching or detaching a Folder is the only difference.

## Start a Task

1. Click **New Chat** at the top of the sidebar, or press `⌘N` on macOS or `Ctrl+N` on Linux.
2. To start with a Folder, open the menu beside **New Chat** and choose **New Cowork Task**. The welcome screen has the same two choices, **New Chat** and **New Cowork task**.
3. Write your first message in the Composer and send it.

A new Task starts empty and says "Say what you need." Claude starts with your first message. Until then you can still change the Harness, the model and, outside a Project, the Account the Task syncs in. Inside a Project, the **+** next to the Project's name starts a Task with that Project's Folders and Instructions. See [Projects](projects.md).

The sidebar lists your Tasks. **Search every Task** (`⌘K` on macOS, `Ctrl+K` on Linux) puts the cursor in its search box and searches all of them.

### Folders under the Composer

The row under the Composer shows the Task's Access level and Approval mode, then one chip for each attached Folder. Click the first button, for example **Full access · Ask**, to change the **Access Level**, **Approval Mode** or **Grants**.

![The menu over the Composer with Access Level, Approval Mode and Grants](images/tasks-reach-menu.png)

Use the **+** at the end of the row to attach another Folder as **Read and write** or **Read only**, and the **x** on a chip to detach one. If a detach takes a Folder away from a working Task, the agent stops at once, and the history offers **Continue**.

![The + button's menu with Read and write and Read only](images/tasks-attach-folder-menu.png)

A Folder can be Read and write or Read only; Claude can read a Read only Folder and never change it, apart from the Task's own working files that sit inside it (see [Access](access.md)). A dropped directory isn't attached to a message. The Composer tells you to attach it to the Task with the **+** under the composer. The Quick panel tells you to open a Task in the Main window and attach it there.

When you open a Task on a Machine that hasn't mapped one of its Folders, a strip above the Composer names it, for example **Receipts isn't on this Machine.** Choose **Map…** to point it at a directory on this Machine, or **Send without it** to send the message anyway. See [Access and the sandbox](access.md) for what each Access level reaches.

![A strip above the Composer saying Receipts isn't on this Machine, with Map and Send without it](images/tasks-unmapped-folder.png)

## The Composer

The Composer is the box at the bottom of a Task. It holds the Attachments, the text field, and one row of buttons: attach, the model picker, the Context window meter, the microphone, and Send, which turns into **Stop** while a turn runs. When the Ensemblr Bridge is set up on the Machine, a button for it sits in the same row; see [Connectors](connectors.md).

On a new Task outside a Project, a Machine signed in to two or more Accounts also shows the Account the Task will sync in. Click it to choose another before the first message.

![The Composer's button row with the Account button before the model button](images/tasks-composer-account.png)

![The Account menu with two Accounts and This Machine only](images/tasks-account-menu.png)

When a message would take files from another Account, or from a Task kept on This Machine only, to the Task's Sync server, a strip above the Composer says how many, from where and to which server.

![A strip above the Composer: this message takes 2 files from one Account to another Account's server](images/tasks-account-reach.png)

The empty field reads "Ask Claude anything. Type / for commands or @ for files." The name follows the Task's Harness.

### Send a message

| Send key setting | Sends | New line |
| --- | --- | --- |
| Enter (default) | `Enter`; `Ctrl+Enter` (`⌘Enter` on macOS) also sends | `Shift+Enter` (`⇧Enter` on macOS) |
| Ctrl+Enter | `Ctrl+Enter` (`⌘Enter` on macOS) | `Enter` |

Choose the send key in Settings, in the **Hotkeys** section. The Composer's hint shows the key that sends.

While a turn runs, **Stop** ends it. Your next message starts the Harness again.

### Attachments

An Attachment is a file you add to one message. Claude gets a copy in the Task's Scratch, so it can read the file at every Access level. An Attachment isn't an Output.

There are three ways to attach:

- Click **Attach files** and choose files.
- Drop files on the Composer.
- Paste with `Ctrl+V` (`⌘V` on macOS). Files copied in a file manager and pictures on the clipboard become Attachments. Text pastes as text.

Each Attachment shows as a chip above the text field. **Remove this Attachment** (the **x**) takes it off before you send. A message takes at most 20 Attachments; adding more shows "A message takes at most 20 Attachments." Once a message is sent, its Attachments appear in the history, and a right click on one opens a file menu: **Open**, **Show in Folder**, **Open With…**, **Copy Path**, and **Copy Image** for pictures.

![The Composer with two Attachments and the @ popup listing matching files, each tagged Folder, Output or Home](images/tasks-composer-attachments.png)

### Mentions

Type `@` to name a file from what the Task can reach. The popup lists matching files, and each row carries a tag for where it was found: **Folder**, **Project**, **Scratch**, **Output** or **Home**. Home appears at Home access and Full access only. Choose a row with the arrow keys and `Enter`, or click it. While the first search runs the popup says "Looking for files…", and with no match it says "No files".

### Slash commands

Type `/` to see the slash commands the Harness offers, filtered as you type. A command tagged **Terminal only** works only in Claude Code's own terminal, and the popup lists those after the others.

![The slash command popup open on /co, listing /compact, /context, /cost and /doctor](images/tasks-slash-commands.png)

### Command output

Some slash commands Claude Code runs by itself, such as `/context` or `/mcp`. No model writes their result. The history shows it apart from Claude's messages, under the command's name, such as `/mcp`.

![The output of /mcp in the history, listing two servers and their state](images/tasks-history-command.png)

### Dictation

Concierge dictates on Linux only. On macOS, use the system's own dictation.

Press the microphone button, **Dictate**, to speak a message instead of typing it. The first time, the Composer asks to download the speech model, naming its size. Choose **Download**, or **Not now**. Concierge turns your speech into text on your own Machine, and the audio never leaves it. The one network request is that first model download.

![The Composer on Linux asking to download the 503 MB speech model, with Not now and Download](images/tasks-dictation-question.png)

![The Composer on Linux showing the speech model download progress, with Cancel](images/tasks-dictation-downloading.png)

While you record, the status line says **Listening**. `Enter` finishes and transcribes, and `Esc` cancels. You pick the speech model in **Settings → General**, under **Dictation**. Cohere Transcribe 2 Nano, the default, is a 503 MB download and understands Arabic, Chinese, Dutch, English, French, German, Greek, Italian, Japanese, Korean, Polish, Portuguese, Spanish and Vietnamese. Whisper base is 78 MB and understands English only. A change takes effect at your next dictation. If a transcription fails, the status line offers **Try again**, or **Download again** when the model file is the problem. Only one Composer records at a time; the button's tooltip says when another is in use. **Settings → Tasks and storage** can remove the downloaded models, and dictation asks to download yours again the next time you use it.

![The Composer on Linux while recording, with Listening, the time and the keys](images/tasks-dictation-listening.png)

![The Composer on Linux saying it couldn't transcribe the recording, with Try again](images/tasks-dictation-failed.png)

## Harness, model and thinking level

The Harness is the agent program a Task runs on: Claude Code, Codex, Pi or Muse Code. Pi brings every other model provider, such as Mistral, Gemini or a local model. A new Task starts on the Harness set in Settings, under **Defaults for new Tasks**. You can switch it until the first message. After that it never changes, because one program can't resume another's session. Picking another Harness's model on a Task that has sent shows "Start a new Task to use" that Harness.

Each turn runs on the sending Machine's own install of the Harness. A Machine without it can read the Task but can't send in it. The Task then says the Harness isn't installed on this computer.

The model button, for example **Opus 5.5 · High**, opens the model picker:

- The rail on the left holds **Favorites** and one tab for each usable Harness.
- Type to search the models of every Harness (**Search models**).
- The star next to a model adds it to your favorites.
- On macOS the first nine models are on `⌘1` to `⌘9`, on Linux `Ctrl+1` to `Ctrl+9`.
- Beside the list, the **Thinking** column shows the highlighted model's thinking levels: **Low**, **Medium**, **High**, **Extra high** and **Max**. The model's own default is tagged **Default**. A model without levels says "This model has no thinking levels."
- The footer holds the Task's **Access level** and **Approval mode**.

Keyboard: the arrow keys move in a column, right and left arrow move between the rail, the list and the levels, `Enter` picks, and `Esc` closes a footer list, then clears the search, then closes the picker.

A change applies from the Task's next message, and the history notes it, for example "Model changed to…" or "Thinking level changed to…". A Pi Task never offers Anthropic's models. Until the Harness has started once, the picker says the models show up once it has.

A provider you add in Pi, with `/login` or in its `models.json`, shows up in the picker a few seconds later. New models of the other Harnesses show up within about four hours, or when you restart Concierge.

![The model picker with Opus 5.5 highlighted, its thinking levels on the right and Access level and Approval mode in the footer](images/tasks-model-picker.png)

![The picker on another Harness's tab of a Task that has sent, saying to start a new Task to use Codex](images/tasks-model-picker-held.png)

## The history

The history shows your messages, Claude's answers, and one line for each thing Claude does, such as "Read invoice.pdf", "Searched the web for…" or "Creating march-summary.md". A running call says what it is doing. A failed one says which tool failed and why.

![The history with one line for each call: a read, a created file, a changed file, a search, a command, a web search, a Connector call and a helper, and one call opened to show its details and output](images/tasks-history-calls.png)

Click a line to see what went in and what came back. A failed call is marked in red, and opening it shows the error. Once Claude has finished a turn, its lines can fold into one, **Worked for** a time with the number of tool calls; click it to open them.

![Calls marked as failed, one opened to show the error from a command](images/tasks-history-failed.png)

When Claude reads a picture, open the line to see it.

![A read line opened to show the picture Claude read, with its file name and size](images/tasks-history-picture.png)

Under an answer, the copy button copies it, and the arrow beside it offers **Copy as Plain Text**. A `chart` block in an answer is drawn as a chart, with **View data** above it.

![The menu beside an answer's copy button, with Copy as Plain Text](images/tasks-copy-menu.png)

![An answer with a line chart of visits a week, a View data button and copy buttons](images/tasks-answer-chart.png)

- Files Claude created or changed appear under the answer as cards marked **Created** or **Changed**, with a summary such as "1 file created". These are Outputs; **Show Outputs** (`⌥⌘B` on macOS, `Ctrl+Alt+B` on Linux) opens the panel. Files Claude kept for itself, such as snapshots and logs, are Work files, and the panel lists them apart, folded.

  ![Three picture Outputs as cards marked Created under an answer](images/tasks-history-files.png)
- Notes appear when a setting changes mid-Task: the Approval mode, model, thinking level, Access level, or a Folder attached, detached or made Read only. A note can offer a button: **Open network settings** when Claude's tools couldn't reach a host, **Open Connectors**, or **Continue** after a change stopped Claude partway.

  ![Two notes, one with Open Connectors and one with Continue](images/tasks-notices.png)

  ![A note saying Claude couldn't reach 2 hosts, with an Open network settings button](images/tasks-history-notice.png)
- A message that couldn't be sent shows **Not sent** with its reason, and **Retry**, **Send without it** or **Edit**. **Edit** puts the message back in the Composer.

  ![A message marked Not sent with its reason and the Retry and Edit buttons](images/tasks-history-unsent.png)
- A right click on a message opens **Copy** and **Select All**.

  ![The message menu with Copy and Select All](images/tasks-message-menu.png)
- A message that waits for another turn says so: "Waits until this Task is free," or "Waits for" the Machine that is still working.

  ![A Task another Machine is working on, with a message marked as waiting for it to finish](images/tasks-elsewhere.png)

### When a turn fails

A failed turn ends with a red mark, one sentence and a line on what to do, such as "Claude Code isn't signed in, or its sign-in has expired." and "Sign in, then send your message again." What the Harness or its provider said is under **Details**, which starts closed. When something can be done from there, the row has a button for it:

| What happened | Button |
| --- | --- |
| The Harness isn't signed in, or its sign-in ran out | **Sign in**, which starts the same sign-in as Settings. For Pi, the row gives the command to run instead. |
| A rate limit, a billing problem, another limit, or a turn the Harness cancelled | **Continue** |
| The provider is unavailable | **Open status page**, when the provider has one |
| The model isn't available to your account | **Switch model** |
| The conversation is too long for the model | **New Chat** |
| The Harness's process stopped | **Open diagnostics** |

If the turn ran on another Machine, sign in there: the row says so and has no button.

When the Harness stops between turns, a line above the Composer says "Claude stopped: …. Your next message starts it again."

### Permission requests

When Claude needs your permission, a card appears with **Deny** and **Allow**. The Approval mode decides what asks, at every Access level: **Ask** asks before writes, shell commands and outbound actions, and **Auto** before permanent deletes. In a Sandboxed Codex, Pi or Muse Code Task, **Auto** also asks about every shell command. A Connector set to Ask first asks in every mode. Every prompt says why it asks. A delete in Auto offers **Allow once** and **Allow every "rm" in this Task**, naming the program, so later ones run without asking. For a script Concierge can't read, the card has only **Allow** and **Deny**. On Linux, a request or a Question in a Task that no window has open also shows a desktop notification, and a click on it opens the Task. Answered ones stay in the history as **Allowed**, **Denied** or **Withdrawn**. See [Access and the sandbox](access.md).

![A permission card for a delete with Deny, Allow once and Allow every rm in this Task, above it earlier prompts marked Allowed, Denied and Withdrawn](images/tasks-permission.png)

### Moving through a long Task

A rail at the left edge of the history marks each message you wrote. Two shortcuts jump between them, **Previous Prompt** and **Next Prompt**: `Ctrl+Shift+Up` and `Ctrl+Shift+Down` on Linux, `⌃⌘↑` and `⌃⌘↓` on macOS.

![The rail beside a Task's history, with a card previewing one message and its answer](images/tasks-prompt-rail.png)

## Questions

Sometimes Claude asks you something partway through a Task. A Question shows as a card above the Composer, with options to pick from and room for an answer of your own. The Task waits until you answer or decline, whatever its Approval mode. While it waits, the Task shows **Needs your answer** in the title bar, and its mark in the sidebar says **Needs you**.

A card can hold several questions as tabs, with a final **Review** tab. A tab bar and the count "1 of 3" show where you are.

![A Question card with three options and Something else, a preview of the highlighted one, and a Review tab](images/tasks-question.png)

- Each option has a number. Press the number to pick it.
- A tag marks the option Claude recommends, **Recommended**. A multiple-choice question says "Pick as many as you like".
- Some options show a **Preview** beside the list.
- **Something else…** takes an answer of your own, and **Add a note** adds a note to the answer.
- **Next** goes to the next question, **Review** to the review tab, and **Send answers** sends them. **Decline** tells Claude you'd rather not answer.

![The Review tab listing each question with its answer, one marked No answer, and Send answers](images/tasks-question-review.png)

| Key | Does |
| --- | --- |
| `1` to `9` | Picks that option; in a single choice with more to come, also goes on |
| `Up`, `Down` | Moves between the choices |
| `Space` | Toggles the highlighted choice |
| `Enter` | Goes on, and sends from the review |
| `Ctrl+Enter` (`⌘Enter` on macOS) | Sends the card as it stands |
| `Left`, `Right`, `Tab`, `Shift+Tab` | Moves between the questions and the review |
| `N` | Opens a note |
| `Esc` | Asks to decline: press `Esc` again to decline |

Press `Shift+Tab` or `Tab` at the ends of the card to leave it. A declined question is noted in the history, "You declined to answer Claude's question". Answered ones show "You answered 3 questions". In the Quick panel `Esc` closes the panel instead, and the Question keeps waiting for you in the Main window. If sending fails, the card says "Couldn't send your answers. Try again."

![The history entry You answered 2 of 3 questions with each question and answer](images/tasks-question-answered.png)

## Subagents

A Subagent is a helper the agent starts in a Task. It works on part of the Task in a conversation of its own. It can keep going after the turn ends, and the Task stays at work until it finishes.

Claude Code, Codex and Muse Code have Subagents of their own. Concierge also lets the agent in any Task start one on any Harness you have set up, with a model it picks: Claude can hand a second reading to Codex, or Codex a quick job to a model in Pi. Ask for it in your message, for example "have Codex check the totals". Up to four of these work at once in a Task, each with the Task's Access level, Approval mode, Folders and Connectors, and without Computer use. When one finishes after the turn has ended, the agent starts a new turn with its answer.

In the history, each Subagent is a row with its description, its kind, a step count and how long it ran. For one that Concierge started, the kind is the Harness and the model, with the Harness's logo in front. A check mark means it finished and a red mark means it failed. Click the row to open its messages, its tool calls and its result. A failed one says what went wrong in a sentence, with the error under **Details** and, where it helps, **Sign in**, **Open status page** or **Open diagnostics**. While Subagents run, a line at the end of the history reads "1 Subagent running" with the time, and the same line shows at the top of the Task. A Subagent that ended without a report says "Stopped before it reported anything.", and one with no answer yet says "No result yet.", or "Starting…" while its Harness starts.

To stop one Subagent, click the square on its row. The square shows while the Subagent runs and its Harness can stop it by itself. **Stop** in the Composer stops the turn and every Subagent.

When a Subagent asks for permission or has a Question, the card says which one it is, such as "Subagent on Codex: Check the totals". Your answer goes to that Subagent only.

Two kinds of switches in Settings, under **Defaults for new Tasks**, decide what agents can start. Turn **Cross-Harness orchestration** off and the agent can start Subagents only on the Task's own Harness. Each Harness with Subagents of its own has a switch too, such as **Codex's own Subagents**. Turn that off and the Harness starts them only through Concierge. All of them are on at first, and a change reaches every Task from its next turn.

![Three Subagent rows, one finished, one expanded and one failed, with the count of running Subagents below and at the top](images/tasks-subagents.png)

![Three Subagents, the one on Codex failed and opened: Codex isn't signed in or its sign-in has expired, with Details and a Sign in button](images/tasks-subagent-failed.png)

![Five Subagents that Concierge started on Codex, Muse Code, Claude Code and Pi, each with its Harness's logo: two at work with a Stop square, one finished, one failed and one stopped](images/tasks-subagents-harnesses.png)

## The Context window

The Context window is how much of the Task's conversation its model can read at once. The meter in the Composer's button row shows how full it is. Click it to open **Context window**, with the tokens used, the size and "19% used". Near the limit the meter turns orange, and the popover says Claude Code compacts the conversation when the window fills up. Compacting replaces the conversation with a summary and carries on.

![The Context window popover at 19 percent and at 87 percent, the second saying Claude Code compacts the conversation](images/tasks-context-window.png)

## Titles

A Task's Title is the name it goes by. Claude Code makes it from the first message; if it doesn't, Concierge uses the first line of your message, cut to 60 characters. To change it, right click the Task in the sidebar, choose **Rename** and edit the name in place. `Enter` keeps it and `Esc` cancels. A Title is one line of at most 200 characters. Until a Task has one, the sidebar shows **New Task**.

## Pinned Tasks

A Pinned Task stays above the others, in an order you choose, wherever it belongs. Right click a Task in the sidebar and choose **Pin**, or **Unpin** to put it back. Pinned Tasks sit under the **Pinned** heading. Drag a pinned Task onto another to put it in that place.

The same right-click menu has **Open Scratch**, **Open Project Directory** (for a Task in a Project), **Move to Project**, **Remove from Project** inside that submenu, **Move to Account…** (for a Task outside a Project, once you are signed in to an Account) and **Delete…**.

![A Task being renamed in the sidebar](images/tasks-rename.png)

![A Task's right-click menu with Rename, Pin, Open Scratch, Move to Project and Delete, the Project submenu open](images/tasks-row-menu.png)

**Delete…** asks first. Its question lists what goes to the trash with the Task: its Scratch and its Claude Code, Codex, Pi or Muse Code session files, with their sizes. Below that it lists files the Task created outside its Scratch, such as in a Folder. Each one is unchecked, and a file stays unless you check it. A file the Task only changed is never removed.

![The delete question for a Task, naming its Scratch and session sizes, with an unchecked file made outside them](images/tasks-delete.png)

If the Task you have open is deleted, its view says "This Task was deleted" and offers **Back**.

![A view saying This Task was deleted, with a Back button](images/tasks-deleted.png)

**Settings** under **Tasks and storage** can delete several Tasks at once, but it doesn't offer these file choices: files the Tasks made in your Folders or home directory stay. To remove one, delete the Task here, or remove the file by hand.

## The Task header

Some changes give a Task more: a higher Access level, a Grant, a Connector that asks less, a move into a Project, or a Folder made Read and write again. Made while a turn is running, such a change waits for the turn to end, and a line under the header says so, for example "Switches to Full access when this turn ends." The opposite change stops the agent at once, and the history offers **Continue**. A Folder you attach counts from your next message, and a turn already running goes on without it. Detaching a Folder from a working Task stops the agent at once, unless the Task still has it another way or is at Sandboxed.

![A line under the header saying the Task switches to Full access when this turn ends](images/tasks-waiting-line.png)

The top of a Task's view holds, from left to right, how many Subagents are running and a mark for a Conflict copy in its Project, then these buttons:

- The open button shows the Task's Scratch in your file manager. Its arrow, when the Task has more places, also lists **Scratch**, **Project Directory** and each Folder on this Machine.
- **Collaborators** and **Publish**, described under [Publishing and collaborators](#publishing-and-collaborators).
- **Outputs**, once the Task has any.

![The places menu with Scratch, Project Directory and two Folders](images/tasks-places-menu.png)

## Archived Tasks

The app has no Archive button. You archive a Task from the command line with `concierge archive TASK` and bring it back with `concierge unarchive TASK`. An archived Task stays in its history: `concierge tasks --all` lists it, and a Project's **Tasks** tab shows it, tagged **Archived**, when you switch on **Show archived**. See [The `concierge` command line](cli.md).

## Task marks in the sidebar

A mark beside a Task tells you its state without opening it:

| Mark | Meaning |
| --- | --- |
| A turning circle | **Working** |
| A bell | **Needs you**: a permission or a Question waits |
| A red cross | **Failed** |

A Task that another Machine of your Account is working on says "At work on" that Machine.

## Share

A Share is files, links or text another app sends to Concierge, through the desktop's share menu, the browser extension or the Quick panel. It waits in the Composer of the Task you pick, and Claude sees none of it until you press Send. The **Send to Concierge** window, the Share picker, lets you find a Task or start a **New Task**, in a Project or **No Project**, and says "Nothing is sent until you press Send." How to set up each way to share is in [Quick panel and Share](quick-panel.md).

## Publishing and collaborators

The **Publish** button at the top of a Task makes a Published copy: a read-only copy that opens in a web browser. Turns you send later don't appear in it. The people icon beside it opens **Collaborators**, where you invite others on your Sync server into the Task. Both need a Sync server; see [Accounts, Machines and sync](machines.md).

## Keyboard shortcuts

You can change each of these in Settings, in the **Hotkeys** section.

| Command | macOS | Linux |
| --- | --- | --- |
| New Chat | `⌘N` | `Ctrl+N` |
| Open Settings | `⌘,` | `Ctrl+,` |
| Search every Task | `⌘K` | `Ctrl+K` |
| Previous Task | `⌥↑` | `Alt+Up` |
| Next Task | `⌥↓` | `Alt+Down` |
| Previous Prompt | `⌃⌘↑` | `Ctrl+Shift+Up` |
| Next Prompt | `⌃⌘↓` | `Ctrl+Shift+Down` |
| Show or hide the sidebar | `⌘B` | `Ctrl+B` |
| Show or hide Outputs | `⌥⌘B` | `Ctrl+Alt+B` |
| Close all windows (macOS) or Quit (Linux) | `⌘Q` | `Ctrl+Q` |

## See also

- [Concierge overview](README.md)
- [Projects](projects.md)
- [Quick panel and Share](quick-panel.md)
- [Access and the sandbox](access.md)
- [Connectors](connectors.md)
- [Accounts, Machines and sync](machines.md)
