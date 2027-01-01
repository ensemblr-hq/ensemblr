## Access levels, Grants, Approval modes and permission prompts. Access level and Grant names (Sandboxed, Folder access, Home access, Full access, Browser control, Computer use) are glossary terms and arrive as variables.

# The title of the question that comes first when a pick would start Never ask.
access-never-ask-title = „Nie fragen“ verwenden?

# What the question before Never ask says.
access-never-ask-detail =
    Bei „Nie fragen“ löscht der Agent Dateien endgültig, ohne zu fragen, auch in einer Automation, die niemand beobachtet. Die Zugriffsstufe begrenzt weiterhin, was er erreicht.

# The button that goes ahead with Never ask. The other button is Cancel.
access-never-ask-confirm = „Nie fragen“ verwenden

# The Access level picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-change-note = Eine niedrigere Stufe stoppt { $agent } in dieser Aufgabe sofort; eine höhere wartet, bis der Turn endet. Ihre nächste Nachricht startet ihn mit der neuen Stufe erneut.

# The Grant picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-grant-change-note = Ausschalten stoppt { $agent } in dieser Aufgabe sofort; Einschalten wartet, bis der Turn endet. Ihre nächste Nachricht startet ihn erneut.

# Why something that widens a Task's reach can't be chosen while a Task uses the computer: its pointer could choose it.
access-held-back = Nicht, solange eine Aufgabe Ihren Computer nutzt.

# A Grant below its floor, when the floor is the top level. $level is an Access level name.
access-grant-needs-top = Erfordert { $level }.

# A Grant below its floor, when a higher level also works. $level is an Access level name.
access-grant-needs-higher = Erfordert { $level } oder höher.

# A Grant only Claude Code can use, in a Task on another agent.
access-grant-needs-claude-code = Erfordert Claude Code.
# What the Browser control Grant does. $agent is the agent's name.
access-grant-browser = { $agent } nutzt Ihren echten, angemeldeten Browser.

# What the Computer use Grant does. $agent is the agent's name.
access-grant-computer = Mit Ihrer Erlaubnis kann { $agent } Ihren Bildschirm sehen und Maus und Tastatur steuern. Die Erlaubnis gilt jeweils für einen Turn.

# What the Sandboxed Access level allows. "Scratch", "Project" and "Memory" are glossary terms.
access-level-sandboxed = Dateien nur im Scratch der Aufgabe sowie im Verzeichnis und im Gedächtnis ihres Projekts.

# What the Folder access level allows.
access-level-folder = Eine abgeschirmte Shell und die angehängten Ordner.

# What the Home access level allows.
access-level-home = Ihr Home-Verzeichnis ohne Secrets und freier Netzwerkzugriff.

# What the Full access level allows.
access-level-full = Handelt als Sie, ohne Abschirmung.

# An Access level's description followed by the Grant it would switch off. $note is the description, $grants the Grant names.
access-switches-off = { $note } Schaltet { $grants } aus.

# An Access level's description followed by the reason it can't be chosen. $note is the description, $reason the reason.
# Same as English.
access-level-held-back = { $note } { $reason }

# Two or more names joined into one list. $rest is the earlier names, $last the final one.
access-list-and = { $rest } und { $last }

# The Grants button's label with no Grant on.
access-grants-none = Keine Freigaben

# The Grants button's label with several Grants on. $count is how many.
access-grants-many = { $count } Freigaben

# The history line when Grants changed but none is named.
access-grants-changed = Freigaben geändert.

# The history line when Grants were switched on. $names is the Grant names.
access-grants-on = { $names } eingeschaltet.

# The history line when Grants were switched off. $names is the Grant names.
access-grants-off = { $names } ausgeschaltet.

# The history line when some Grants were switched on and others off.
access-grants-on-off = { $on } eingeschaltet und { $off } ausgeschaltet.

# The Task header's one button: Access level and Approval mode. Keep it short.
# Same as English.
access-reach = { $level } · { $approval }

# The Task header's one button with at least one Grant on. Keep it short.
# Same as English.
access-reach-grants = { $level } · { $approval } · { $grants }

# The reach menu's row that opens the Access levels. Keep it short.
access-row-level = Zugriffsstufe: { $level }

# The reach menu's row that opens the Approval modes. Keep it short.
access-row-approval = Freigabemodus: { $approval }

# The reach menu's row that opens the Grants, with none on. Keep it short.
access-row-grants-none = Freigaben: keine

# The reach menu's row that opens the Grants, with one on. Keep it short.
access-row-grants-one = Freigaben: { $grant }

# The reach menu's row that opens the Grants, with several on. Keep it short.
access-row-grants-many = Freigaben: { $count } an

# A permission prompt's sentence when the agent wants to run a command. $agent is the agent's name.
access-asked-bash = { $agent } möchte einen Befehl ausführen

# A permission prompt's sentence when the agent wants to read a file.
access-asked-read = { $agent } möchte eine Datei lesen

# A permission prompt's sentence when the agent wants to write a file.
access-asked-write = { $agent } möchte eine Datei schreiben

# A permission prompt's sentence when the agent wants to change a file.
access-asked-edit = { $agent } möchte eine Datei ändern

# A permission prompt's sentence when the agent wants to search the user's files.
access-asked-search-files = { $agent } möchte Ihre Dateien durchsuchen

# A permission prompt's sentence when the agent wants to open a web page.
access-asked-web-fetch = { $agent } möchte eine Webseite öffnen

# A permission prompt's sentence when the agent wants to search the web.
access-asked-web-search = { $agent } möchte im Web suchen

# A permission prompt's sentence for a tool with no everyday words. $shown is the tool's name.
access-asked-other = { $agent } möchte { $shown } verwenden

# Over a permission prompt or Questions: the Subagent that asks, by its Harness, such as "Codex".
access-asker = Subagent auf { $harness }
# As above, with a few words on its work, such as "Check the totals".
access-asker-at-work = Subagent auf { $harness }: { $description }

# The third answer on a permanent-delete prompt in Auto, when the scope is too long for the button.
access-allow-for-task = Für den Rest dieser Aufgabe erlauben

# The third answer's button when it names its scope. $what is the program or tool; keep it short.
access-allow-every = Jedes „{ $what }“ in dieser Aufgabe erlauben

# The third answer's tooltip. $deleter is the deleting program or tool.
access-allow-every-note = Erlaubt jedes weitere „{ $deleter }“ in dieser Aufgabe ohne Rückfrage.

# How a permission prompt ended: allowed once.
access-outcome-allowed = Erlaubt

# How a permission prompt ended: allowed for the rest of the Task. $deleter is the program or tool.
access-outcome-allowed-for-task-named = „{ $deleter }“ für den Rest dieser Aufgabe erlaubt

# How a permission prompt ended: allowed for the rest of the Task, with no program named.
access-outcome-allowed-for-task = Für den Rest dieser Aufgabe erlaubt

# How a permission prompt ended: denied.
access-outcome-denied = Abgelehnt

# How a permission prompt ended: withdrawn.
access-outcome-withdrawn = Zurückgezogen

# An Approval mode's name: Ask. Keep it short.
access-mode-ask = Fragen

# An Approval mode's name: Auto. Keep it short.
# Same as English.
access-mode-auto = Auto

# An Approval mode's name: Never ask. Keep it short.
access-mode-never-ask = Nie fragen

# Why a permission prompt asks: the Task's Approval mode is Ask, so every write, shell command and outbound action needs the user's answer. Shown on the prompt and its line in the history.
access-ask-reason-approval-mode = Der Freigabemodus ‚Fragen‘ holt vor jedem Schreibvorgang, Shell-Befehl und jeder ausgehenden Aktion Ihre Zustimmung ein.
# Why a permission prompt asks: the action deletes files for good.
access-ask-reason-permanent-delete = Dabei werden Dateien endgültig gelöscht.
# Why a permission prompt asks: the action goes outside the Task's Access level.
access-ask-reason-outside-access-level = Das geht über die Zugriffsstufe der Aufgabe hinaus.
# Why a permission prompt asks: the Connector the call uses is set to Ask first.
access-ask-reason-connector-asks-first = Dieser Connector steht auf „Erst fragen“.
