## The Automation editor: its header, tabs, Trigger, Settings, Connectors and Run history, and the lines the sidebar shows for an Automation.

## Header and tabs

# The tag beside the Trigger line while the Trigger is armed. Keep it short.
automations-standing-listening = Ожидает
# The tag while the Trigger is turned on but can't fire. Keep it short.
automations-standing-not-listening = Не ожидает
# The tag, and the sidebar's second line, for an Automation that is turned off.
automations-disabled = Отключена
# The editor's name field, empty.
automations-name-placeholder = Название автоматизации
# The Prompt tab's editor, empty.
automations-prompt-placeholder = Что агент должен делать при каждом запуске?
# The label of the switch that turns a saved Automation on and off.
automations-header-enabled = Включена
# The switch's tooltip while the Automation is on.
automations-header-enabled-tip-on = Приостановить триггер. Запуск вручную продолжит работать.
# The switch's tooltip while the Automation is off.
automations-header-enabled-tip-off = Снова разрешить триггеру запускать
# The header's button that starts a Run at once. Keep it short.
automations-header-run-now = Запустить
# The header's Save button. Keep it short.
automations-header-save = Сохранить
# The tooltip of the header's Delete button.
automations-header-delete-tip = Удалить эту автоматизацию
# Shown in the header's line while the saved Automation has edits not yet saved.
automations-header-unsaved = Есть несохранённые изменения
# The header's line after the Trigger, naming when the last Run was. $when is a span such as "2 h ago".
automations-header-last-run = Последний запуск: { $when }
# A part of the header's line that follows the Trigger, set off by a dot. $text is the part, such as the last Run or where Runs happen.
automations-header-dotted = · { $text }

automations-header-runs-every = Запускается на каждой системе
automations-header-runs-on = Запускается на { $machines }
automations-run-now-asked = Отправлен запрос на запуск: { $machines }.
# A tab's name. Keep it short.
automations-tab-prompt = Промпт
# A tab's name. Keep it short.
automations-tab-settings = Настройки
# A tab's name. Keep it short.
automations-tab-connectors = Коннекторы
# A tab's name. Keep it short.
automations-tab-runs = Запуски

## Run now tooltips

# The Run now tooltip when this Machine isn't one of the ones that run the Automation. $machines is a list of Machine names.
automations-run-now-elsewhere = Начать запуск на: { $machines }
# The Run now tooltip when the form has edits not yet saved.
automations-run-now-saved = Начать запуск сохранённой версии
# The Run now tooltip.
automations-run-now-plain = Начать запуск, не дожидаясь триггера

## The header's line about the Trigger

# The header's line for a schedule: the schedule in words, then when it next runs. $words is such as "Every weekday at 09:00", $next such as "Next Run tomorrow at 09:00, in 14 h.".
automations-header-schedule = { $words }. { $next }
# The header's line for a schedule that is still empty.
automations-header-no-schedule = Расписания пока нет.
# The header's line for a schedule the daemon can't read.
automations-header-bad-schedule = Concierge не может прочитать это расписание.
# The header's line for a Watched Folder Trigger with no Folder chosen.
automations-header-no-folder = Папка для отслеживания пока не выбрана.
# The header's line for a Watched Folder Trigger. $name is the Folder's name.
automations-header-next-folder = Следующий запуск: когда что-то изменится в «{ $name }»
# The header's line for a Local webhook Trigger.
automations-header-next-webhook = Следующий запуск: когда будет вызван его вебхук
# The header's line for a Login or wake Trigger.
automations-header-next-login = Следующий запуск: когда вы войдёте в систему или выведете компьютер из сна
# The header's line for a Terminal command Trigger. $command is the command to type.
automations-header-next-terminal = Следующий запуск: когда вы выполните «{ $command }» в терминале
# The header's line for a turned-off Automation. $kind is the Trigger's kind, $off the sentence saying nothing starts.
automations-header-off = { $kind }. { $off }

## Schedules in words

# What a turned-off Automation's schedule says instead of its next Run.
automations-turned-off = Выключена, поэтому запуски не начнутся, пока вы её не включите.
# What a schedule that never matches again says.
automations-never-again = По этому расписанию больше не будет запусков.
# The next Run of a schedule. $when is such as "tomorrow at 09:00", $span such as "in 14 h".
automations-next-run-in = Следующий запуск: { $when }, { $span }.
# A time today. $time is such as "09:00".
automations-when-today = сегодня в { $time }
# A time tomorrow. $time is such as "09:00".
automations-when-tomorrow = завтра в { $time }
# A time on a later day. $day is a weekday or a date, such as "Monday" or "1 January 2027". $time is such as "09:00".
automations-when-day = { $day }, { $time }
# How far a time is from now, ahead. $count is a number of minutes.
automations-in-minutes = через { $count } мин
# How far a time is from now, behind. $count is a number of minutes.
automations-minutes-ago = { $count } мин назад
# How far a time is from now, ahead. $count is a number of hours.
automations-in-hours = через { $count } ч
# How far a time is from now, behind. $count is a number of hours.
automations-hours-ago = { $count } ч назад
# How far a time is from now, ahead. $count is a number of days.
automations-in-days = через { $count } д
# How far a time is from now, behind. $count is a number of days.
automations-days-ago = { $count } д назад
# A time less than a minute ahead.
automations-in-under-a-minute = менее чем через минуту
# A time less than a minute behind.
automations-just-now = только что

## Kinds of Trigger

# A kind of Trigger, on its button and in the Run history. Keep it short.
automations-trigger-schedule = Расписание
# A kind of Trigger. Keep it short.
automations-trigger-watched-folder = Отслеживаемая папка
# A kind of Trigger. Keep it short.
automations-trigger-local-webhook = Локальный вебхук
# A kind of Trigger. Keep it short.
automations-trigger-login-or-wake = Вход или пробуждение
# A kind of Trigger. Keep it short.
automations-trigger-terminal-command = Команда терминала
# What the Run history calls a Run the user started with Run now.
automations-cause-run-now = Запуск вручную

## Why a form can't be saved

# The error under an empty name.
automations-error-blank-name = Дайте автоматизации название.
# The error under an empty prompt.
automations-error-blank-prompt = Опишите, что агент должен делать при каждом запуске.
# The error under an empty schedule.
automations-error-blank-schedule = Введите расписание, например 0 9 * * MON для понедельников в { $time }.
# The error under a schedule the app can't read. $why says what is wrong.
automations-error-bad-schedule = Concierge не может прочитать это расписание: { $why }.

automations-schedule-fault-blank = оно пустое
automations-schedule-fault-fields = в нём { $count ->
        [one] { $count } часть
        [few] { $count } части
       *[other] { $count } частей
    }, а нужно пять: минута, час, день месяца, месяц и день недели
# The error under a Watched Folder Trigger with no Folder.
automations-error-no-watched-folder = Выберите папку для отслеживания.
# The error under a watched Folder that isn't a full path.
automations-error-relative-watched-folder = Для отслеживаемой папки нужен полный путь, начинающийся с /.
# The error under the Machines row when every Machine is switched off.
automations-error-no-machines = Выберите хотя бы одну систему для запуска.
# A field's name inside a sentence, with its article.
automations-field-name = название
# A field's name inside a sentence, with its article.
automations-field-prompt = промпт
# A field's name inside a sentence, with its article.
automations-field-schedule = расписание
# A field's name inside a sentence, with its article.
automations-field-watched-folder = отслеживаемая папка
# A field's name inside a sentence, with its article.
automations-field-machines = системы
# Joins a list of field names with the last one. $rest is the earlier names joined by commas, $last the last name.
automations-join-and = { $rest } и { $last }
# The separator between the earlier names in a list.
automations-join-comma = {", "}
# What the form says over its fields when Save is refused. $fields is such as "the Prompt and the Schedule".
automations-refusal = Пока нельзя сохранить. Проверьте: { $fields }.

## The sidebar's lines and the Run history's rows

# The sidebar's line for an Automation whose Trigger can't fire. Keep it short.
automations-wont-start = Сама не запустится
# The sidebar's line for an Automation in a Project. $project is the Project's name, $state the line that would show without it.
automations-summary-with-project = { $project } · { $state }
# The sidebar's line for a schedule. $when is such as "in 2 h".
automations-next-run = Следующий запуск { $when }
# The sidebar's line for a Watched Folder Trigger. $name is the Folder's name.
automations-watching = Отслеживает «{ $name }»
# What the Run history says for a Run with no title yet.
automations-untitled-run = Без названия
# What the Run history says for a Run whose Task was deleted.
automations-task-deleted = Задача удалена
# What the question before deleting an Automation says goes with it.
automations-deletion-note = Её триггер удалится вместе с ней. Её запуски останутся как задачи.
# The question before deleting an Automation. $name is its name.
automations-deletion-question = Удалить автоматизацию «{ $name }»?
# What deleting a Task adds to its question when the Task is a Run. $automation is the Automation's name.
automations-run-deletion-note = Эта задача — запуск автоматизации «{ $automation }». История запусков сохранит запуск, но без диалога.
# The Run history's detail under a Run's title. $cause is what started it, $started when.
automations-history-cause-started = { $cause } · { $started }

## Prompt tab

# The count of lines under the prompt.
automations-line-count = { $count ->
    [one] { $count } строка
    [few] { $count } строки
    [many] { $count } строк
   *[other] { $count } строки
}
# What the foot of the Prompt tab says while the prompt is open in the user's own editor.
automations-prompt-open-elsewhere = Открыто в вашем редакторе. Сохранение там вернёт изменения сюда.
# The button that opens the prompt in the user's Markdown app. Keep it short.
automations-prompt-open-in-editor = Открыть в редакторе
# The tooltip of that button.
automations-prompt-open-in-editor-tip = Изменить в вашем приложении для Markdown
# The button that turns the formatted prompt into its editor. Keep it short.
automations-prompt-edit = Изменить
# The tooltip of that button.
automations-prompt-edit-tip = Изменить его Markdown
# The button that turns the editor back into the formatted prompt. Keep it short.
automations-prompt-read = Читать
# The tooltip of that button.
automations-prompt-read-tip = Читать с форматированием

## Settings tab: Trigger

# The Trigger section's title.
automations-trigger-title = Триггер
# The Trigger section's line.
automations-trigger-line = Когда эта автоматизация запускается сама. Запуск вручную работает всегда.
# The note under a Login or wake Trigger.
automations-trigger-login-note = Запуск начинается, когда вы входите в систему и когда компьютер выходит из сна.
# The hint above the cron field. The text in backticks is a cron line and stays as it is.
automations-trigger-cron-hint = Минута, час, день месяца, месяц и день недели. `0 9 * * 1-5` — каждый будний день в { $time }.
# The label of the schedule field.
automations-field-schedule-label = Расписание
# The button that shows or hides the cron field.
automations-schedule-advanced = Дополнительно: cron
# A day of the week on the schedule's picker. Keep it to three letters or fewer.
automations-day-mon = Пн
# A day of the week on the schedule's picker. Keep it short.
automations-day-tue = Вт
# A day of the week on the schedule's picker. Keep it short.
automations-day-wed = Ср
# A day of the week on the schedule's picker. Keep it short.
automations-day-thu = Чт
# A day of the week on the schedule's picker. Keep it short.
automations-day-fri = Пт
# A day of the week on the schedule's picker. Keep it short.
automations-day-sat = Сб
# A day of the week on the schedule's picker. Keep it short.
automations-day-sun = Вс
# The word between the days and the time on the schedule's picker, as in "Mon Tue at 09:00". Keep it short.
automations-schedule-at = в
# The tooltip of the hour menu.
automations-schedule-hour = Час
# The tooltip of the minute menu.
automations-schedule-minute = Минута
# Shown instead of the picker when the schedule needs more than days and a time.
automations-schedule-cron-only = Это расписание сложнее набора дней и времени. Чтобы изменить его, отредактируйте выражение cron ниже.
# The button that goes back to the days and time picker.
automations-schedule-simple = Выбрать дни и время
# The label of the watched Folder field.
automations-watched-label = Отслеживаемая папка
# The hint under that label.
automations-watched-hint = Запуск начинается, когда что-то в этой папке меняется.
# What the field says before a Folder is chosen.
automations-watched-none = Папка не выбрана
# The button that changes the watched Folder.
automations-watched-change = Сменить папку
# The button that chooses the watched Folder.
automations-watched-choose = Выбрать папку
# The note where the webhook's URL and secret will be, while the Automation is unsaved.
automations-webhook-unsaved = Сохраните автоматизацию, чтобы получить URL и секрет вебхука.
# The label of the webhook's URL field.
# Same as English.
automations-webhook-url = URL
# The hint under that label.
automations-webhook-url-hint = Вызывайте его с этого компьютера методом POST.
# The label of the webhook's secret field.
automations-webhook-secret = Секрет
# The hint under that label. The text in backticks is a header and stays as it is.
automations-webhook-secret-hint = Передавайте его как `Authorization: Bearer <secret>`. Вызов без него будет отклонён.
# The button that replaces the webhook's secret.
automations-webhook-rotate = Создать новый секрет
# The tooltip of that button.
automations-webhook-rotate-tip = Старый секрет перестанет работать
# The label of the terminal command field.
automations-command-label = Команда
# The hint under that label.
automations-command-hint = Выполните её в терминале после сохранения автоматизации.
# The tooltip of the button that copies the webhook's URL.
automations-copy-url = Копировать URL
# The tooltip of the button that copies the webhook's secret.
automations-copy-secret = Копировать секрет
# The tooltip of the button that copies the terminal command.
automations-copy-command = Копировать команду

## Settings tab: Project, Folders, Access

# A Project's row label, and the menu's choice for no Project.
automations-where-project = Проект
# The line under that label.
automations-where-project-line = Его инструкции, память и папки передаются в каждый запуск.
# The Project's picker when no Project is chosen.
automations-no-project = Без проекта
# The Folders row's label.
automations-where-folders = Папки
# The line under that label.
automations-where-folders-line = Каждый запуск получает их в дополнение к папкам проекта.
# The button that adds a Folder.
automations-add-folder = Добавить папку
# The section's title.
automations-where-title = Проект и папки
# The section's line.
automations-where-line = С чем работает каждый запуск.
# A Folder chip's tooltip line for a Folder that comes from the Project. $name is the Project's name.
automations-folder-from-project = Из проекта «{ $name }»
# The tooltip of the button that takes a Folder off the Automation.
automations-remove-folder-tip = Убрать эту папку
# The Access level row's label.
automations-access-level = Уровень доступа
# The Approval mode row's label.
automations-approval-mode = Режим подтверждения
# The section's title.
automations-access-title = Доступ
# The section's line.
automations-access-line = К чему есть доступ при запуске и когда требуется ваше разрешение.
# The section's title.
automations-grants-title = Разрешения
# The section's line.
automations-grants-line = Что доступно каждому запуску сверх его уровня доступа.

## Settings tab: Account and Machines

# The Account row's label and its section's title.
automations-account-title = Аккаунт
# The line under the Account row.
automations-account-line = Где она синхронизируется вместе со своими запусками. После сохранения изменить это можно пунктом «Переместить в аккаунт» в её меню.
# The Machines section's title.
automations-machines-title = Системы
# The section's line.
automations-machines-line = Где срабатывает триггер и проходит каждый запуск.
# The row of the switch that runs the Automation on every Machine.
automations-machines-every = Все системы
# The line under the every-Machine switch while it is on. $machines is a list of Machine names.
automations-every-note-on = Запускается на: { $machines }, а также на любой системе, которая войдёт позже. Триггер срабатывает на каждой отдельно.
# The line under the every-Machine switch while it is off.
automations-every-note-off = Или только на системах, включённых ниже. Триггер срабатывает на каждой отдельно.
# The line under this Machine's name.
automations-machine-this = Эта система.
# The line under a Machine that was picked but isn't signed in to the Account any more.
automations-machine-signed-out = Больше не вошла в аккаунт.

## Connectors tab

# The Connectors section's title.
automations-connectors-title = Коннекторы
# The note under a new Automation's Connectors.
automations-connectors-unsaved-note = Они сохранятся вместе с автоматизацией.

## Runs tab

# The Run history's title.
automations-history-title = История запусков
# The line under that title.
automations-history-line = Выберите запуск, чтобы открыть его задачу. Запуск остаётся здесь и после удаления задачи.
# What the history says before there is a Run.
automations-history-no-runs = Запусков пока нет. Нажмите «Запустить», чтобы проверить автоматизацию.
# What the history says when the daemon didn't give its Runs.
automations-history-runs-failed = Не удалось прочитать запуски.
# The button that reads the Runs again.
automations-history-try-again = Повторить
# What the history says while the Automation isn't saved.
automations-history-not-saved = Запуски появятся здесь после сохранения автоматизации.
# A Run's state, in the tag beside its title in the Run history.
automations-run-state-running = Выполняется
automations-run-state-awaiting-approval = Ждёт подтверждения
automations-run-state-awaiting-answer = Ждёт ответа
automations-run-state-completed = Завершён
automations-run-state-failed = Сбой
automations-run-state-interrupted = Прерван

# A schedule that runs every few minutes, all day. $step is the number of minutes.
automations-words-minutes = { $step ->
    [1] Каждую минуту
    [few] Каждые { $step } минуты
   *[many] Каждые { $step } минут
}
# A schedule that runs every few hours. $step is the number of hours, $minute the minute past the hour, $past that minute with two digits, such as "05".
automations-words-hours = { $step ->
    [1] Каждый час
    [few] Каждые { $step } часа
   *[many] Каждые { $step } часов
} { $minute ->
    [0] в начале часа
   *[other] в :{ $past }
}
# A schedule that runs every day. $times is the time or times as the system writes them, such as "09:00 and 17:00".
automations-words-daily = Каждый день в { $times }
# A schedule that runs Monday to Friday. $times is such as "09:00".
automations-words-working-days = По будням в { $times }
# A schedule that runs on some weekdays. $days is such as "Monday and Friday", $times such as "09:00".
automations-words-weekly = Еженедельно: { $days }, в { $times }
# A schedule that runs on one day of every month. $day is the day of the month, $times such as "09:00".
automations-words-monthly = Каждый месяц, { $day }-го числа, в { $times }
# A schedule that runs on one day of every year. $day is the day of the month, $month the month from 1 to 12, $times such as "09:00".
automations-words-yearly = Каждый год, { $day } { $month ->
    [1] января
    [2] февраля
    [3] марта
    [4] апреля
    [5] мая
    [6] июня
    [7] июля
    [8] августа
    [9] сентября
    [10] октября
    [11] ноября
   *[12] декабря
}, в { $times }
# A schedule with no sentence of its own. $cron is its cron expression.
automations-words-custom = Своё расписание: { $cron }
# A weekday inside a sentence: "Every Monday", "Next Run Monday at 09:00". $day is the weekday, 0 for Sunday.
automations-weekday = { $day ->
    [1] понедельник
    [2] вторник
    [3] среда
    [4] четверг
    [5] пятница
    [6] суббота
   *[0] воскресенье
}
