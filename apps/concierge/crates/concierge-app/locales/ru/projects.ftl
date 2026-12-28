## Projects and Folders: the Project view, Folder rows and menus, Folder modes and where a Folder is on this Machine.

# The Folder menu's Read and write choice, under its name.
projects-mode-read-write-detail = Агент может читать и изменять файлы в ней.
# The Folder menu's Read only choice, under its name.
projects-mode-read-only-detail = Агент может читать файлы в ней, но не менять их.
# Why a Task can't make one of its Project's Folders read and write.
projects-mode-project-keeps-read-only = Проект оставляет эту папку только для чтения.
# The error shown when the daemon refused to make a Folder read and write.
projects-mode-switch-failed-read-write = Не удалось разрешить чтение и запись в папке
# The error shown when the daemon refused to make a Folder read only.
projects-mode-switch-failed-read-only = Не удалось сделать папку доступной только для чтения

# Under an unmapped Folder's name.
projects-folder-not-here = Нет на этой системе
# Under an unmapped Folder's name when it was attached on another Machine. $machine is that Machine's name.
projects-folder-not-here-attached-on = Нет на этой системе · Прикреплена на «{ $machine }»
# The composer's warning about one Folder with no path here. $name is the Folder's name.
projects-folder-warning-one = Папки «{ $name }» нет на этой системе.
# The composer's warning about several Folders with no path here. $names is a comma-separated list, $last the final name.
projects-folder-warning-many = Папок { $names } и { $last } нет на этой системе.

# The confirmation before deleting a Project says what goes with it.
projects-delete-note = Инструкции и память проекта будут удалены. Его задачи останутся вне проектов.
# The confirmation's question before deleting a Project. $name is the Project's name.
projects-delete-question = Удалить проект «{ $name }»?

## The Folder chips and buttons in a Task's context line.

# The context line's button that attaches a Folder, shown with its label when the line has no Folder to read beside it.
projects-folder-add = Добавить папку
# The tooltip of the button that attaches a Folder.
projects-folder-attach = Прикрепить папку
# The tooltip and label of the button that opens the Task's Scratch. The Scratch isn't a Folder, so the words don't call it one.
projects-open-scratch = Открыть черновики
# The tooltip of the arrow beside it, which opens the Task's other places.
projects-open-place = Открыть папку этой задачи
# A Folder chip's note when the Folder comes from the Task's Project. $project is the Project's name.
projects-folder-from-project = Из проекта «{ $project }»
# A line of a Folder chip's tooltip. $path is where the Folder was attached.
projects-folder-attached-as = Прикреплена как { $path }
# A line of a Folder chip's tooltip. $machine is the Machine it was attached on.
projects-folder-attached-on = Прикреплена на «{ $machine }»
# The button on a Folder chip that forgets where the Folder is on this Machine; keep it short.
projects-folder-forget = Забыть путь
# The tooltip of that button.
projects-folder-forget-tip = Забыть этот путь на этой системе
# The tooltip of the button that detaches a Folder from a Task.
projects-folder-detach-tip = Открепить эту папку

# The tooltip of the button that opens an attached Folder's menu.
projects-mode-tooltip = Чтение и запись или только чтение

## The Project view: its tabs' sections.

# The placeholder of the box a Project is renamed in.
projects-name-placeholder = Название проекта
# The button beside a list that couldn't be read; keep it short.
projects-try-again = Повторить
# What the Instructions section says when it couldn't be read.
projects-read-failed-instructions = Не удалось прочитать инструкции.
# What the Memory section says when it couldn't be read.
projects-read-failed-memory = Не удалось прочитать память.
# What the Outputs section says when it couldn't be read.
projects-read-failed-outputs = Не удалось прочитать результаты.
# The Project header's button that starts a Task; keep it short.
projects-new-task = Новая задача
# The tooltip of that button.
projects-new-task-tip = Начинает задачу в этом проекте с его папками и инструкциями
# The tooltip of the Project header's menu button.
projects-actions = Действия с проектом

## The Instructions and Memory sections.

# What the Instructions section says while they are empty.
projects-instructions-empty = Инструкций пока нет. Опишите, как агенту работать в этом проекте: для кого он, что учитывать, чего избегать.
# The Instructions section's heading.
projects-instructions-heading = Инструкции
# The line under the Instructions heading. Keep CLAUDE.md as it is.
projects-instructions-line = Им следуют все агенты в каждой задаче этого проекта: Claude Code, Codex и Pi. Это файл CLAUDE.md проекта.
# The button that opens the Instructions in the user's editor.
projects-edit-in-editor = Изменить в редакторе
# The Memory section's heading.
projects-memory-heading = Память
# The Connectors section's heading.
projects-connectors-heading = Коннекторы
# The note under a cut Instructions preview.
projects-instructions-truncated = Показано начало. Целиком текст виден в редакторе.

## The Outputs section.

# What the Outputs section says while it is empty.
projects-outputs-empty = Результатов пока нет. Здесь появятся файлы, которые создают или меняют задачи этого проекта.
# The Outputs section's heading.
projects-outputs-heading = Результаты
# The line under the Outputs heading.
projects-outputs-line = Файлы, которые создали или изменили задачи этого проекта, сначала самые свежие. Нажмите правой кнопкой, чтобы увидеть больше действий.

## The Tasks section.

# What the Tasks section says while it is empty.
projects-tasks-empty = В этом проекте пока нет задач. Кнопка «Новая задача» создаёт первую.
# How many Tasks the Project's list shows. $count is the number.
projects-tasks-summary = { $count ->
    [1] 1 задача
    [one] { $count } задача, сначала недавно активные
    [few] { $count } задачи, сначала недавно активные
    [many] { $count } задач, сначала недавно активные
   *[other] { $count } задачи, сначала недавно активные
}
# The switch that lists the archived Tasks too. $count is how many are archived.
projects-show-archived = Показать архивные ({ $count })
# The tag on an archived Task; keep it short.
projects-archived = В архиве

## The Automations section.

# What the Automations section says while it is empty.
projects-automations-empty = В этом проекте пока не запускаются автоматизации.
# The Automations section's heading.
projects-automations-heading = Автоматизации
# The line under the Automations heading.
projects-automations-line = Автоматизации, которые запускаются в этом проекте. Каждый запуск — это задача в нём.
# What an Automation row says when it never ran.
projects-automation-no-runs = Запусков пока нет
# What an Automation row says about its last Run. $when is a relative time such as "2 hours ago".
projects-automation-last-run = Последний запуск: { $when }
# The tooltip of an Automation's switch while it is on.
projects-automation-pause-tip = Приостановить триггер. Запуск вручную продолжит работать.
# The tooltip of an Automation's switch while it is off.
projects-automation-resume-tip = Снова разрешить триггеру запускать
# The tooltip of the button that starts a new Automation in this Project.
projects-new-automation-tip = Создаёт автоматизацию, которая запускается в этом проекте

## The Folders section.

# What the Folders section says while it is empty.
projects-folders-empty = Папок пока нет. Прикрепите папку, чтобы все задачи проекта получили её файлы.
# The Folders section's heading.
projects-folders-heading = Папки
# The line under the Folders heading.
projects-folders-line = Каждая задача этого проекта получает эти папки в дополнение к своим.
# The button that maps a Folder to a path on this Machine; keep it short.
projects-folder-map = Указать…
# The tooltip of that button.
projects-folder-map-tip = Выберите, где эта папка находится на этой системе
# The button that takes a Folder away from the Project; keep it short.
projects-folder-detach = Открепить
# The tooltip of that button.
projects-folder-detach-project-tip = Убирает эту папку у задач проекта
# The tooltip of the button that attaches a Folder to every Task in the Project.
projects-folder-attach-project-tip = Даёт папку каждой задаче этого проекта

## The Ensemblr section.

# The heading over the Ensemblr setting for this Project's Tasks.
projects-ensemblr-heading = Для задач этого проекта

## The Project view's tab bar and summary line.

# A Project tab's name in the bar; keep it short.
projects-tab-tasks = Задачи
# A Project tab's name in the bar; keep it short.
projects-tab-outputs = Результаты
# A Project tab's name in the bar; keep it short.
projects-tab-folders = Папки
# A Project tab's name in the bar; keep it short.
projects-tab-automations = Автоматизации
# A Project tab's name in the bar; keep it short.
projects-tab-instructions = Инструкции
# A Project tab's name in the bar; keep it short.
projects-tab-memory = Память
# A Project tab's name in the bar; keep it short.
projects-tab-connectors = Коннекторы
# A Project tab's name in the bar; keep it short.
# Same as English.
projects-tab-ensemblr = Ensemblr

## The Memory section.

# What the Memory section says when nothing is remembered yet.
projects-memory-empty = Пока пусто. Задачи этого проекта сохраняют здесь то, что узнают по ходу работы, и все агенты это читают.
# What the Memory section says under its title.
projects-memory-line = То, что запоминают задачи этого проекта, какой бы агент их ни выполнял. Claude Code, Codex и Pi читают это и дополняют.
# The question before deleting a Memory file. $name is the file's name.
projects-memory-delete-question = Удалить «{ $name }» из памяти?
# What deleting a Memory file takes with it.
projects-memory-delete-note = Задачи этого проекта перестанут это помнить, каким бы агентом они ни выполнялись, а строка в индексе исчезнет. Это нельзя отменить.
# What the Memory section calls the index file.
projects-memory-index = Индекс

## The question before detaching a Folder from a Project.

# The question's title. $folder is the Folder's name, $project the Project's.
projects-detach-question = Открепить «{ $folder }» от проекта «{ $project }»?
# What detaching does when no Task is in the Project.
projects-detach-losing-none = Ни у одной задачи проекта её пока нет, и новые её не получат.
# What detaching does to the Project's only Task.
projects-detach-losing-one = Единственная задача проекта потеряет к ней доступ.
# What detaching does when all the Project's Tasks lose the Folder. $count
# is how many Tasks.
projects-detach-losing-many = Задачи проекта ({ $count }) потеряют к ней доступ.
# What detaching does when the Project has Tasks and none of them loses
# the Folder.
projects-detach-losing-nobody = Ни одна задача проекта не потеряет к ней доступ.
# What detaching does when one of several Tasks loses the Folder.
projects-detach-losing-some-one = Одна из задач проекта потеряет к ней доступ.
# What detaching does when some Tasks lose the Folder. $count is how many.
projects-detach-losing-some-many = Задачи проекта, которые потеряют к ней доступ: { $count }.
# What happens to the only Task that loses the Folder when it is working.
projects-detach-busy-only = Сейчас она работает и сразу остановится.
# What happens when one of the Tasks that lose the Folder is working.
projects-detach-busy-one = Одна из них сейчас работает и сразу остановится.
# What happens when several of those Tasks are working. $busy is how many.
projects-detach-busy-many = Работающих сейчас: { $busy }. Они сразу остановятся.
# What happens to the files.
projects-detach-nothing-deleted = Ничего не удаляется: папка и её файлы остаются на месте.

# The line under the Ensemblr setting's heading.
projects-ensemblr-line = Что получает каждая задача этого проекта, если задача не изменит это. Задаче также нужен связанный проект Ensemblr ниже.

# The line under a Project's name. $folders is how many Folders, $tasks how many Tasks (archived ones don't count), $automations how many Automations. A count of none starts with a capital only at the line's start in English.
projects-summary = Папки: { $folders }, задачи: { $tasks }, автоматизации: { $automations }
