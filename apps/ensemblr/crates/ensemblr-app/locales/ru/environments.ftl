## Environments: Settings' pane, the Add dialog, ssh's questions, the version-mismatch screens and the sidebar's section.

# The line under the pane's title.
environments-pane-line = Компьютеры, на которых работает Ensemblr. На каждом запущена своя копия Ensemblr.
# The own Environment, on a Mac.
environments-this-machine-mac = Этот Mac
# The own Environment, on Linux.
environments-this-machine-other = Этот компьютер
# The section holding the list.
environments-list-title = Ваши компьютеры
# The pane's add button.
environments-add = Добавить окружение…
# Its tooltip.
environments-add-tip = Подключиться к другому компьютеру по SSH
# What the own Environment's route says.
environments-route-own = На этом компьютере
# A fact value when nothing is known yet.
environments-unknown = Пока неизвестно
# The row's Reconnect button, an icon: its tooltip.
environments-reconnect = Переподключить
# The row's ⋯ button: its tooltip.
environments-more = Другие действия
# The ⋯ menu: show the log.
environments-show-log = Показать лог
# Hide it.
environments-hide-log = Скрыть лог
# Edit the entry.
environments-edit = Изменить…
# Remove the entry.
environments-remove = Удалить…
# Nothing in the log yet.
environments-log-empty = Показывать нечего. Ensemblr там пока ничего не сообщал.
# The empty list, under the own row.
environments-none-added = Других компьютеров пока нет. Добавьте компьютер, чтобы запускать на нём агентов и работать с ним отсюда.
# What it explains.
environments-remove-body = Ensemblr перестанет подключаться к нему. На самом компьютере ничего не изменится: его рабочие пространства и сессии останутся на месте, а добавить его можно снова.
# Its button.
environments-remove-ok = Удалить
# The Cancel button.
environments-cancel = Отмена
# How an Environment stands, as the chip says.
environments-state-ready = Подключено
# Connecting.
environments-state-connecting = Подключение
# Can't be reached.
environments-state-unreachable = Недоступно
# Needs an update.
environments-state-update = Нужно обновление
# Its title.
environments-add-title = Добавить окружение
# Its title while editing.
environments-edit-title = Изменить окружение
# What it is.
environments-add-body = Ensemblr входит с вашими настройками SSH, так что хост из вашего ~/.ssh/config работает как есть. На том компьютере должен быть установлен Ensemblr.
# Field label.
environments-field-host = Хост
# Its placeholder.
environments-field-host-placeholder = build-box или build.example.com
# Field label.
environments-field-user = Пользователь
# Field label.
environments-field-port = Порт
# Placeholder.
environments-field-optional = Необязательно
# Field label.
environments-field-key = Файл ключа
# The key file's picker.
environments-key-choose = Выбрать
# No key file.
environments-key-none = Использовать ключ по умолчанию или агент SSH
# The Advanced disclosure.
environments-advanced = Дополнительно
# The remote command.
environments-field-command = Удалённая команда
# Its note.
environments-field-command-note = Оставьте пустым, чтобы Ensemblr сам нашёл себя на том компьютере.
# The connect button.
environments-connect = Подключить
# While dialing.
environments-connecting = Подключение…
# After a successful connection: the save button.
environments-save = Добавить
# Save after editing.
environments-save-edit = Сохранить
# Try again after a failure.
environments-try-again = Повторить
# The failure's title.
environments-failed = Не удалось подключиться
# What a form problem says.
environments-problem-host = Введите имя хоста или адрес.
# A host that ssh would read as an option.
environments-problem-host-dash = Хост не может начинаться с дефиса.
# A bad port.
environments-problem-port = Порт — число от 1 до 65535.
# A user that ssh would read as an option.
environments-problem-user = Имя пользователя не может начинаться с дефиса.
# Their note.
environments-secret-note = Ensemblr передаёт его в ssh и ничего не сохраняет, если вы не попросите. Ensemblr ничего не отправляет на другой компьютер.
# The remember switch.
environments-remember = Запомнить в хранилище ключей
# The field's placeholder.
environments-secret-placeholder = Пароль
# The passphrase's.
environments-passphrase-placeholder = Парольная фраза
# Submit.
environments-submit = Продолжить
# A new host's title.
environments-host-key-title = Доверять этому компьютеру?
# What it says above ssh's text.
environments-host-key-body = Вы ещё не подключались к этому компьютеру. Убедитесь, что отпечаток совпадает с ожидаемым.
# Its button.
environments-host-key-ok = Подключить
# Other questions.
environments-other-title = ssh спрашивает
# Their field.
environments-other-placeholder = Ответ
# The mismatch screen's title.
environments-mismatch-title = Версии не совпадают
# Its action.
environments-mismatch-retry = Проверить снова
# The switcher's tooltip; its label is the Environment's name.
environments-switch-tip = Выберите компьютер, настройки которого показаны
# A greyed switcher entry's tip.
environments-switch-offline = Не подключён
# The Copy button's tooltip, beside the switcher.
environments-copy-tip = Скопировать эти настройки на другой компьютер
# The tooltip of a control that picks a file or folder on this computer,
# off while Settings edits another.
environments-pick-elsewhere = Введите путь на том компьютере: этот выбор показывает только файлы этого.
# The Environments section of the sidebar.
environments-section = Окружения
# A greyed row's line.
environments-cant-reach = Недоступно
# Its click.
environments-retry-now = Повторить сейчас

## Sentences with names and counts.

# The row's Details disclosure, first part: the version, as in "Version 0.3.0 · 4 addresses · What ssh said". `$version` is the Environment's version.
environments-details-version = Версия { $version }
# The row's Details disclosure, last part: a link to what ssh printed.
environments-details-said = Вывод ssh
# How many network addresses a Machine has, as in "1 address", "4 addresses".
environments-addresses = { $count ->
    [one] { $count } адрес
    [few] { $count } адреса
    [many] { $count } адресов
   *[other] { $count } адреса
}
# What the Remove dialog asks. `$name` is the Environment's name.
environments-remove-title = Удалить { $name }?
# The Duplicate state's chip. `$of` is the name of the Environment it repeats.
environments-state-duplicate = То же окружение, что { $of }
# The line after a good connection: what answered. `$machine` is its name, `$version` Ensemblr's version there.
environments-connected-line = Подключено к { $machine }, работает Ensemblr { $version }.
# A password prompt's title. `$host` is the computer asking.
environments-password-title = Пароль для { $host }
# A passphrase prompt's title. `$file` is the key file.
environments-passphrase-title = Парольная фраза для { $file }

## The version-mismatch message, naming the older side.

# The other computer runs the older Ensemblr. `$machine` is its name.
environments-mismatch-environment = На { $machine } работает более старый Ensemblr. Обновите там Ensemblr.
# This app is the older side. `$machine` is the other computer's name.
environments-mismatch-app = На { $machine } установлена более новая версия Ensemblr. Обновите это приложение.
# The other side said nothing about its version. `$machine` is its name.
environments-mismatch-unknown = На { $machine } другая версия Ensemblr. Обновите более старую.

## What a failed dial says, in words; ssh's own text goes under it verbatim.

# The other computer's Ensemblr is older than this app. `$machine` is its name.
environments-dial-no-pipe = На { $machine } установлена более старая версия Ensemblr. Обновите Ensemblr на той системе.
# The two sides are on different release channels. `$theirs` and `$ours` are channel names.
environments-dial-channel = На { $machine } работает канал { $theirs } Ensemblr, а это приложение — { $ours }. Каждый канал подключается только к своему.
# ssh could not reach the computer. `$machine` is its name.
environments-dial-ssh = ssh не смог связаться с { $machine }.
# Ensemblr would not start on the computer. `$machine` is its name.
environments-dial-pipe = Ensemblr не удалось запустить на { $machine }.
# Nothing listens on the computer's socket. `$machine` is its name.
environments-dial-socket = На { $machine } ничего не отвечает.

## Settings' header and panes.

# In place of a pane while another Environment's settings are on their way. `$machine` is its name.
environments-reading = Чтение настроек { $machine }…
# In place of a pane while that Environment can't be reached. `$machine` is its name.
environments-unreachable = { $machine } недоступен. Его настройки появятся здесь после подключения.

## Fallbacks.

# The name of a Machine that has none yet.
environments-another-machine = Другая система
# The tooltip of the key file's clear button in the Add dialog.
environments-key-clear-tip = Использовать ключ по умолчанию
