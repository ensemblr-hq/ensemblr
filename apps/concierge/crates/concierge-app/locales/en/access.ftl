## Access levels, Grants, Approval modes and permission prompts. Access level and Grant names (Sandboxed, Folder access, Home access, Full access, Browser control, Computer use) are glossary terms and arrive as variables.

# The title of the question that comes first when a pick would start Never ask.
access-never-ask-title = Use Never ask?

# What the question before Never ask says.
access-never-ask-detail =
    With Never ask, the agent deletes files for good without asking, even in an Automation nobody watches. The Access level still limits what it reaches.

# The button that goes ahead with Never ask. The other button is Cancel.
access-never-ask-confirm = Use Never ask

# The Access level picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-change-note = A lower level stops { $agent } in this Task at once; a higher one waits for the turn to end. Your next message starts it again at the new level.

# The Grant picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-grant-change-note = Switching one off stops { $agent } in this Task at once; switching one on waits for the turn to end. Your next message starts it again.

# Why something that widens a Task's reach can't be chosen while a Task uses the computer: its pointer could choose it.
access-held-back = Not while a Task is using your computer.

# A Grant below its floor, when the floor is the top level. $level is an Access level name.
access-grant-needs-top = Needs { $level }.

# A Grant below its floor, when a higher level also works. $level is an Access level name.
access-grant-needs-higher = Needs { $level } or higher.

# A Grant only Claude Code can use, in a Task on another agent.
access-grant-needs-claude-code = Needs Claude Code.
# What the Browser control Grant does. $agent is the agent's name.
access-grant-browser = { $agent } uses your real, logged-in browser.

# What the Computer use Grant does. $agent is the agent's name.
access-grant-computer = { $agent } sees the screen and drives the mouse and keyboard, after you allow it each turn.

# What the Sandboxed Access level allows. "Scratch", "Project" and "Memory" are glossary terms.
access-level-sandboxed = Files only in the Task's Scratch and its Project's own directory and Memory.

# What the Folder access level allows.
access-level-folder = A contained shell and the attached Folders.

# What the Home access level allows.
access-level-home = Your home directory except secrets, and open network.

# What the Full access level allows.
access-level-full = Acts as you, with no containment.

# An Access level's description followed by the Grant it would switch off. $note is the description, $grants the Grant names.
access-switches-off = { $note } Switches off { $grants }.

# An Access level's description followed by the reason it can't be chosen. $note is the description, $reason the reason.
access-level-held-back = { $note } { $reason }

# Two or more names joined into one list. $rest is the earlier names, $last the final one.
access-list-and = { $rest } and { $last }

# The Grants button's label with no Grant on.
access-grants-none = No Grants

# The Grants button's label with several Grants on. $count is how many.
access-grants-many = { $count } Grants

# The history line when Grants changed but none is named.
access-grants-changed = Grants changed.

# The history line when Grants were switched on. $names is the Grant names.
access-grants-on = { $names } switched on.

# The history line when Grants were switched off. $names is the Grant names.
access-grants-off = { $names } switched off.

# The history line when some Grants were switched on and others off.
access-grants-on-off = { $on } switched on and { $off } switched off.

# The Task header's one button: Access level and Approval mode. Keep it short.
access-reach = { $level } · { $approval }

# The Task header's one button with at least one Grant on. Keep it short.
access-reach-grants = { $level } · { $approval } · { $grants }

# The reach menu's row that opens the Access levels. Keep it short.
access-row-level = Access Level: { $level }

# The reach menu's row that opens the Approval modes. Keep it short.
access-row-approval = Approval Mode: { $approval }

# The reach menu's row that opens the Grants, with none on. Keep it short.
access-row-grants-none = Grants: None

# The reach menu's row that opens the Grants, with one on. Keep it short.
access-row-grants-one = Grants: { $grant }

# The reach menu's row that opens the Grants, with several on. Keep it short.
access-row-grants-many = Grants: { $count } on

# A permission prompt's sentence when the agent wants to run a command. $agent is the agent's name.
access-asked-bash = { $agent } wants to run a command

# A permission prompt's sentence when the agent wants to read a file.
access-asked-read = { $agent } wants to read a file

# A permission prompt's sentence when the agent wants to write a file.
access-asked-write = { $agent } wants to write a file

# A permission prompt's sentence when the agent wants to change a file.
access-asked-edit = { $agent } wants to change a file

# A permission prompt's sentence when the agent wants to search the user's files.
access-asked-search-files = { $agent } wants to search your files

# A permission prompt's sentence when the agent wants to open a web page.
access-asked-web-fetch = { $agent } wants to open a web page

# A permission prompt's sentence when the agent wants to search the web.
access-asked-web-search = { $agent } wants to search the web

# A permission prompt's sentence for a tool with no everyday words. $shown is the tool's name.
access-asked-other = { $agent } wants to use { $shown }

# Over a permission prompt or Questions: the Subagent that asks, by its Harness, such as "Codex".
access-asker = Subagent on { $harness }
# As above, with a few words on its work, such as "Check the totals".
access-asker-at-work = Subagent on { $harness }: { $description }

# The third answer on a permanent-delete prompt in Auto, when the scope is too long for the button.
access-allow-for-task = Allow for the rest of this Task

# The third answer's button when it names its scope. $what is the program or tool; keep it short.
access-allow-every = Allow every "{ $what }" in this Task

# The third answer's tooltip. $deleter is the deleting program or tool.
access-allow-every-note = Allows every later "{ $deleter }" in this Task without asking.

# How a permission prompt ended: allowed once.
access-outcome-allowed = Allowed

# How a permission prompt ended: allowed for the rest of the Task. $deleter is the program or tool.
access-outcome-allowed-for-task-named = Allowed "{ $deleter }" for the rest of this Task

# How a permission prompt ended: allowed for the rest of the Task, with no program named.
access-outcome-allowed-for-task = Allowed for the rest of this Task

# How a permission prompt ended: denied.
access-outcome-denied = Denied

# How a permission prompt ended: withdrawn.
access-outcome-withdrawn = Withdrawn

# An Approval mode's name: Ask. Keep it short.
access-mode-ask = Ask

# An Approval mode's name: Auto. Keep it short.
access-mode-auto = Auto

# An Approval mode's name: Never ask. Keep it short.
access-mode-never-ask = Never ask

# Why a permission prompt asks: the Task's Approval mode is Ask, so every write, shell command and outbound action needs the user's answer. Shown on the prompt and its line in the history.
access-ask-reason-approval-mode = The Approval mode Ask checks with you before every write, shell command and outbound action.
# Why a permission prompt asks: the action deletes files for good.
access-ask-reason-permanent-delete = This permanently deletes files.
# Why a permission prompt asks: the action goes outside the Task's Access level.
access-ask-reason-outside-access-level = This reaches outside the Task's Access level.
# Why a permission prompt asks: the Connector the call uses is set to Ask first.
access-ask-reason-connector-asks-first = This Connector is set to Ask first.
