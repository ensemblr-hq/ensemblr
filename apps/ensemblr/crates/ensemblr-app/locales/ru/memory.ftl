## Settings, Memory: what agents remember (ADR 0318).

# Over the list in Settings, Memory, while the Shared memory switch is off.
memory-off = Общая память выключена. Агенты пользуются своей и не читают и не меняют записи из этого списка.

# Button that adds a memory.
memory-add = Добавить

# Title of the dialog that adds a memory.
memory-add-title = Добавить запись

# Title of the dialog that edits a memory.
memory-edit-title = Изменить запись

# Button that saves the dialog.
memory-save = Сохранить

# Label of the field with a short name of the memory.
memory-name = Имя

# Label of the picker of the kind of memory.
memory-type = Тип

# Label of the field with one line about the memory.
memory-description = Описание

# Label of the field with the memory’s full text.
memory-text = Текст

# Label of the picker of where a memory applies.
memory-place = Где действует

# A group title and a choice: memories that every repository gets.
memory-all = Все репозитории

# Shown before the list arrives.
memory-loading = Загрузка…

# Group title when the repository’s Project was removed.
memory-removed-project = Удалённый проект

# Menu item that opens the edit dialog.
memory-edit = Изменить

# Menu item and button that moves memories elsewhere.
memory-move = Переместить в…

# Menu item and button that deletes a memory.
memory-delete = Удалить

# Title of the question before a memory is deleted.
memory-delete-title = Удалить эту запись?

# Button that moves the memories.
memory-move-button = Переместить

# What a picker shows before a place is chosen.
memory-choose = Выбрать…

# A type of memory: about the user.
memory-kind-user = О вас

# A type of memory: how to work, from a correction.
memory-kind-feedback = Замечание

# A type of memory: about the work in a repository.
memory-kind-project = Проект

# A type of memory: where to look something up.
memory-kind-reference = Справка

# A row’s second line: $kind is the type, $by who saved it.
memory-row-line = { $kind } · { $by }

# What a screen reader calls a row’s menu button. $name is the memory’s name.
memory-actions-for = Действия для { $name }

# Title of the Move dialog. $count is how many memories move.
memory-move-title = { $count ->
    [one] Переместить { $count } запись
    [few] Переместить { $count } записи
    [many] Переместить { $count } записей
   *[other] Переместить { $count } записи
}

# Why a change failed.
memory-failure-gone = Эту запись удалили или переместили.

# Why a save failed.
memory-failure-name = Имя — одна строка не длиннее 255 символов.

# Why a save failed.
memory-failure-description = Описание — одна строка не длиннее 1000 символов.

# Why a save failed.
memory-failure-text = Текст не может быть пустым или больше 16 КБ.

# Why a save failed.
memory-failure-secret = Похоже, здесь есть секрет или токен. Уберите его и сохраните снова.

# Shown in place of the list when nothing is remembered for all repositories.
memory-empty-all = Для всех репозиториев пока ничего не запомнено. Агенты сохраняют сюда ваши поправки и постоянные правила.

# Shown in place of the list when nothing is remembered about this repository.
memory-empty-repository = Об этом репозитории пока ничего не запомнено.

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = Неразобранные

# Under the Unsorted title.
memory-unsorted-line = Агенты находят их при поиске, поэтому разбирать их необязательно.

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = { $count ->
    [one] { $count } запись
    [few] { $count } записи
    [many] { $count } записей
   *[other] { $count } записи
}

# What follows deleting a memory.
memory-delete-line = Агенты перестанут её читать.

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
