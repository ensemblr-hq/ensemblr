## Settings, Memory: what agents remember (ADR 0318).

# Label of the Shared memory switch.
memory-switch = Общая память

# Under that label: what the switch does.
memory-switch-line = Claude Code, Codex и Pi пользуются одной памятью во всём вашем Fleet. Если выключить её, каждый снова будет использовать свою.

# Under the switch while it is off.
memory-restart = Уже запущенные чаты используют её, пока не перезапустятся.

# On a repository’s page while the switch is off.
memory-off = Общая память выключена.

# In place of an empty list under All repositories while the switch is off.
memory-nothing = Пока ничего нет.

# Button that adds a memory.
memory-add = Добавить

# Title of the dialog that adds a memory.
memory-add-title = Добавить запись

# Title of the dialog that edits a memory.
memory-edit-title = Изменить запись

# Button that saves the dialog.
memory-save = Сохранить

# Label of the field with one line that says what to remember.
memory-summary = Кратко

# What the empty Summary field shows.
memory-summary-hint = Что должны запомнить агенты?

# Label of the field with the memory’s full text.
memory-details = Подробности (необязательно)

# What the empty Details field shows.
memory-details-hint = Что ещё должны знать агенты?

# Label of the picker of where a memory applies.
memory-place = Где действует

# A group title and a choice: memories that every repository gets.
memory-all = Все репозитории

# The choice and the timeline word for the repository at hand.
memory-this-repository = Этот репозиторий

# On a repository’s page while no repository is picked.
memory-no-repository = Репозиторий не выбран.

# Shown before the list arrives.
memory-loading = Загрузка…

# Menu item that opens the edit dialog.
memory-edit = Изменить

# Menu item and button that moves memories elsewhere.
memory-move = Переместить в…

# Menu item and button that deletes a memory.
memory-delete = Удалить

# Title of the question before a memory is deleted.
memory-delete-title = Удалить эту запись?

# What a screen reader calls a row’s menu button. $name is the memory’s summary.
memory-actions-for = Действия для { $name }

# Why a change failed.
memory-failure-gone = Эту запись удалили или переместили.

# Why a save failed.
memory-failure-description = «Кратко» — одна строка не длиннее 1000 символов.

# Why a save failed.
memory-failure-text = Подробности не могут быть больше 16 КБ.

# Why a save failed.
memory-failure-secret = Похоже, здесь есть секрет или токен. Уберите его и сохраните снова.

# Shown in place of the list when nothing is remembered there.
memory-empty = Пока ничего нет. Агенты сохраняют сюда ваши поправки и постоянные правила.

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = Неразобранные

# Under the Unsorted title: where these came from, and that sorting them is optional.
memory-unsorted-line = Из старых папок Claude Code, которые не подходят ни к одному репозиторию. Агенты находят их при поиске, поэтому их можно оставить здесь.

# The same line while the Shared memory switch is off.
memory-unsorted-line-off = Из старых папок Claude Code, которые не подходят ни к одному репозиторию.

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = { $count ->
    [one] { $count } запись
    [few] { $count } записи
    [many] { $count } записей
   *[other] { $count } записи
}

# Who saved a row and when: $who is a product name such as Claude Code, or memory-you; $when such as "2 days ago".
memory-by = { $who }, { $when }

# The user, as the one who saved a memory.
memory-you = Вы

# Who saved a row that was brought in from a Harness’s own memory files.
memory-imported = Импортировано

# Shown when the daemon that keeps the memories doesn’t answer.
memory-unanswered = Демон Ensemblr не отвечает, поэтому записи нельзя ни прочитать, ни изменить.

# What a screen reader calls a group’s Move to… button. $folder is its name.
memory-move-folder = Переместить всё из { $folder }
