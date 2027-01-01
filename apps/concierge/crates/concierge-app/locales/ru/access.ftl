## Access levels, Grants, Approval modes and permission prompts. Access level and Grant names (Sandboxed, Folder access, Home access, Full access, Browser control, Computer use) are glossary terms and arrive as variables.

# The title of the question that comes first when a pick would start Never ask.
access-never-ask-title = Включить режим «Не спрашивать»?

# What the question before Never ask says.
access-never-ask-detail =
    В режиме «Не спрашивать» агент удаляет файлы безвозвратно и ничего не спрашивает, даже в автоматизации, за которой никто не следит. Уровень доступа по-прежнему ограничивает, до чего агент может добраться.

# The button that goes ahead with Never ask. The other button is Cancel.
access-never-ask-confirm = Включить «Не спрашивать»

# The Access level picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-change-note = Более низкий уровень сразу останавливает { $agent } в этой задаче, а более высокий ждёт окончания хода. Ваше следующее сообщение запустит его снова на новом уровне.

# The Grant picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-grant-change-note = Отключение разрешения сразу останавливает { $agent } в этой задаче, а включение ждёт окончания хода. Ваше следующее сообщение запустит его снова.

# Why something that widens a Task's reach can't be chosen while a Task uses the computer: its pointer could choose it.
access-held-back = Недоступно, пока задача управляет вашим компьютером.

# A Grant below its floor, when the floor is the top level. $level is an Access level name.
access-grant-needs-top = Требуется: { $level }.

# A Grant below its floor, when a higher level also works. $level is an Access level name.
access-grant-needs-higher = Требуется: { $level } или выше.

# A Grant only Claude Code can use, in a Task on another agent.
access-grant-needs-claude-code = Требуется Claude Code.
# What the Browser control Grant does. $agent is the agent's name.
access-grant-browser = { $agent } работает в вашем обычном браузере, где вы уже вошли в аккаунты.

# What the Computer use Grant does. $agent is the agent's name.
access-grant-computer = { $agent } видит экран и управляет мышью и клавиатурой, если вы разрешаете это на каждом ходе.

# What the Sandboxed Access level allows. "Scratch", "Project" and "Memory" are glossary terms.
access-level-sandboxed = Файлы только в черновиках задачи, а также в каталоге и памяти её проекта.

# What the Folder access level allows.
access-level-folder = Изолированная оболочка и прикреплённые папки.

# What the Home access level allows.
access-level-home = Ваша домашняя папка, кроме секретов, и открытая сеть.

# What the Full access level allows.
access-level-full = Действует от вашего имени, без изоляции.

# An Access level's description followed by the Grant it would switch off. $note is the description, $grants the Grant names.
access-switches-off = { $note } Будут отключены: { $grants }.

# An Access level's description followed by the reason it can't be chosen. $note is the description, $reason the reason.
access-level-held-back = { $note } { $reason }

# Two or more names joined into one list. $rest is the earlier names, $last the final one.
access-list-and = { $rest } и { $last }

# The Grants button's label with no Grant on.
access-grants-none = Нет разрешений

# The Grants button's label with several Grants on. $count is how many.
access-grants-many = Разрешения: { $count }

# The history line when Grants changed but none is named.
access-grants-changed = Разрешения изменены.

# The history line when Grants were switched on. $names is the Grant names.
access-grants-on = Включено: { $names }.

# The history line when Grants were switched off. $names is the Grant names.
access-grants-off = Выключено: { $names }.

# The history line when some Grants were switched on and others off.
access-grants-on-off = Включено: { $on }. Выключено: { $off }.

# The Task header's one button: Access level and Approval mode. Keep it short.
access-reach = { $level } · { $approval }

# The Task header's one button with at least one Grant on. Keep it short.
access-reach-grants = { $level } · { $approval } · { $grants }

# The reach menu's row that opens the Access levels. Keep it short.
access-row-level = Уровень доступа: { $level }

# The reach menu's row that opens the Approval modes. Keep it short.
access-row-approval = Режим подтверждения: { $approval }

# The reach menu's row that opens the Grants, with none on. Keep it short.
access-row-grants-none = Разрешения: нет

# The reach menu's row that opens the Grants, with one on. Keep it short.
access-row-grants-one = Разрешения: { $grant }

# The reach menu's row that opens the Grants, with several on. Keep it short.
access-row-grants-many = Разрешения: включено { $count }

# A permission prompt's sentence when the agent wants to run a command. $agent is the agent's name.
access-asked-bash = { $agent } хочет выполнить команду

# A permission prompt's sentence when the agent wants to read a file.
access-asked-read = { $agent } хочет прочитать файл

# A permission prompt's sentence when the agent wants to write a file.
access-asked-write = { $agent } хочет записать файл

# A permission prompt's sentence when the agent wants to change a file.
access-asked-edit = { $agent } хочет изменить файл

# A permission prompt's sentence when the agent wants to search the user's files.
access-asked-search-files = { $agent } хочет поискать в ваших файлах

# A permission prompt's sentence when the agent wants to open a web page.
access-asked-web-fetch = { $agent } хочет открыть веб-страницу

# A permission prompt's sentence when the agent wants to search the web.
access-asked-web-search = { $agent } хочет поискать в интернете

# A permission prompt's sentence for a tool with no everyday words. $shown is the tool's name.
access-asked-other = { $agent } хочет использовать { $shown }

# Over a permission prompt or Questions: the Subagent that asks, by its Harness, such as "Codex".
access-asker = Суб-агент в { $harness }
# As above, with a few words on its work, such as "Check the totals".
access-asker-at-work = Суб-агент в { $harness }: { $description }

# The third answer on a permanent-delete prompt in Auto, when the scope is too long for the button.
access-allow-for-task = Разрешить до конца задачи

# The third answer's button when it names its scope. $what is the program or tool; keep it short.
access-allow-every = Разрешать «{ $what }» в этой задаче

# The third answer's tooltip. $deleter is the deleting program or tool.
access-allow-every-note = Все последующие вызовы «{ $deleter }» в этой задаче будут разрешены без вопросов.

# How a permission prompt ended: allowed once.
access-outcome-allowed = Разрешено

# How a permission prompt ended: allowed for the rest of the Task. $deleter is the program or tool.
access-outcome-allowed-for-task-named = «{ $deleter }» разрешено до конца этой задачи

# How a permission prompt ended: allowed for the rest of the Task, with no program named.
access-outcome-allowed-for-task = Разрешено до конца этой задачи

# How a permission prompt ended: denied.
access-outcome-denied = Отклонено

# How a permission prompt ended: withdrawn.
access-outcome-withdrawn = Отозвано

# An Approval mode's name: Ask. Keep it short.
access-mode-ask = Спрашивать

# An Approval mode's name: Auto. Keep it short.
access-mode-auto = Авто

# An Approval mode's name: Never ask. Keep it short.
access-mode-never-ask = Не спрашивать

# Why a permission prompt asks: the Task's Approval mode is Ask, so every write, shell command and outbound action needs the user's answer. Shown on the prompt and its line in the history.
access-ask-reason-approval-mode = Режим подтверждения «Спрашивать» запрашивает ваше подтверждение перед каждой записью, командой оболочки и исходящим действием.
# Why a permission prompt asks: the action deletes files for good.
access-ask-reason-permanent-delete = Это навсегда удалит файлы.
# Why a permission prompt asks: the action goes outside the Task's Access level.
access-ask-reason-outside-access-level = Это выходит за рамки уровня доступа задачи.
# Why a permission prompt asks: the Connector the call uses is set to Ask first.
access-ask-reason-connector-asks-first = Этот коннектор настроен на «Спрашивать».
