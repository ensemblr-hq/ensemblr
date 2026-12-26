## The Fleet's words: the Settings section, "Add to My Fleet", Remove and what a Fleet route says when it fails.

# Same as English.
fleet-section-title = Fleet

# The note under the Fleet section's title.
fleet-section-note = Системы вашего Fleet подключаются к окружениям друг друга без входа и делятся аккаунтами Linear, Kaneo и Infisical, секретами и привязками задач к репозиториям. Каждая система хранит свой ключ.

# Heading of the card describing this computer.
fleet-this-title = Эта система

# Status when this Machine is in no Fleet.
fleet-not-joined = Не в Fleet

# Explains how to join a Fleet.
fleet-not-joined-body = Присоединитесь из окружения, к которому подключаетесь по SSH, через «Добавить в мой Fleet». Обе системы получат ключ и узнают адреса друг друга.

# Status when this Machine is in a Fleet.
fleet-in-fleet = В Fleet

# This Machine's key fingerprint, with its label. $fingerprint is the fingerprint.
fleet-fingerprint = Отпечаток: { $fingerprint }

# Heading of the listening choice.
fleet-listen-title = Приём подключений

# Listening choice: every network interface.
fleet-listen-all = Все интерфейсы

# Listening choice: only chosen addresses.
fleet-listen-chosen = Выбранные адреса

# Listening choice: not listening.
fleet-listen-off = Выключено

# Explains the "Every interface" choice.
fleet-listen-all-note = Любая система Fleet может подключиться по любой сети, в которой находится эта система.

# Explains the "Chosen addresses" choice.
fleet-listen-chosen-note = Система принимает подключения Fleet только по этим адресам.

# Explains the "Off" choice.
fleet-listen-off-note = Сюда никто не подключается. Эта система по-прежнему может подключаться к другим.

# Warning when "Chosen addresses" has no address ticked.
fleet-listen-none-chosen = Адресов пока нет. Выберите хотя бы один, иначе никто не принимает подключения.

# Label before the addresses this Machine listens on.
fleet-listening-on = Принимает на

# The disclosure that holds the port and the hostnames.
fleet-reach-title = Порт и имена хостов

# Label of the port field.
fleet-port = Порт

# Error under the port field when the typed port is not a number from 1 to 65535.
fleet-port-problem = Порт — число от 1 до 65535.

# The port field while it is empty: the Channel picks one.
fleet-port-placeholder = По умолч.

# Heading of the hostnames list.
fleet-hostnames-title = Имена хостов

# Explains what hostnames are for.
fleet-hostnames-note = Имена, которые другие системы могут попробовать при смене адреса, например из DNS или tailnet.

# Example hostname in the empty hostname field; keep it as a plausible example name.
# Same as English.
fleet-hostname-placeholder = mac-studio.tailnet.ts.net

# Button that adds a typed hostname; keep it short.
fleet-hostname-add = Добавить

# Tooltip of the button that removes a hostname.
fleet-hostname-remove-tip = Удалить это имя хоста

# Shown when no hostname was added.
fleet-hostnames-none = Имён хостов нет.

# Heading of the list of Machines in the Fleet.
fleet-members-title = Участники

# Shown when the Fleet has no other Machine.
fleet-members-none = Других систем пока нет.

# Badge on the row that is this Machine; keep it short.
fleet-member-you = Эта система

# A member's status: it answers.
fleet-member-reachable = Доступна

# A member's status: it doesn't answer.
fleet-member-unreachable = Недоступна

# A member's status while it is being checked.
fleet-member-checking = Проверка

# Which Machine added a member. $name is that Machine's name.
fleet-added-by = Добавлено системой { $name }

# A member's ⋯ button: its tooltip.
fleet-more = Другие действия

# Button that adds an Environment's computer to My Fleet.
fleet-add-to-fleet = Добавить в мой Fleet

# Note shown on a Mac before the first add.
fleet-add-mac-note = В первый раз macOS спросит, разрешить ли входящие подключения. Разрешите, иначе другие системы не смогут подключиться к этой.

# Button label while adding; keep it short.
fleet-adding = Добавление

# Tooltip of "Add to My Fleet".
fleet-add-tip = Обе системы присоединяются к Fleet и узнают, как связаться друг с другом.

# Headline when adding failed; a reason may follow.
fleet-add-failed = Не удалось добавить в Fleet.

# Toast after a Machine was removed.
fleet-removed-from-fleet = Удалено из Fleet

# A member's status, and the reason a route fails, when the Fleet no longer admits it.
fleet-not-admitted = Больше не в этом Fleet

# Toast when removing failed.
fleet-remove-failed = Не удалось удалить из Fleet. Повторите попытку.

# Toast when saving a Fleet setting failed.
fleet-save-failed = Не удалось сохранить. Повторите попытку.

# Confirm button of the Remove dialog.
fleet-remove-ok = Удалить из Fleet

# Menu item that adds to My Fleet.
fleet-menu-add = Добавить в мой Fleet

# Menu item that opens the Remove dialog.
fleet-menu-remove = Удалить из Fleet…

# Menu item that opens the Fleet section of Settings.
# Same as English.
fleet-menu-settings = Fleet…

# Route line of an entry reached through the Fleet.
fleet-route-fleet = Через ваш Fleet

# Route line of an entry with both routes. { $ssh } is the SSH route's text.
fleet-route-fleet-or-ssh = Через ваш Fleet или { $ssh }

# Remove dialog title. { $name } is the Machine's name.
fleet-remove-title = Удалить { $name } из Fleet?

# Remove dialog body. { $name } is the Machine's name.
fleet-remove-body = { $name } не сможет подключиться ни к одному окружению здесь, пока не присоединится заново.

# Remove dialog, after the body, when the Machine holds something shared. "It" is the Machine.
fleet-remove-forgets = Она забудет всё общее в вашем Fleet, как только узнает об этом.

# Remove dialog, last, when the Machine added others. { $added } is a comma-separated list of names.
fleet-remove-added = Она добавила: { $added }. Они остаются, и Fleet по-прежнему их учитывает.

# Why "Add to My Fleet" failed; this computer has no keyring that can keep the key. { $machine } is the Machine's name.
fleet-add-no-keyring-here = У { $machine } нет хранилища ключей, в котором можно держать ключ Fleet. Откройте «Настройки», «Интеграции», выберите { $choice } и добавьте снова.

# Why "Add to My Fleet" failed on another computer. { $machine } is its name; keep the command as is.
fleet-add-no-keyring-there = У { $machine } нет хранилища ключей, в котором можно держать ключ Fleet. На { $machine } выполните `ensemblr secrets use-file-store` и добавьте снова.

# The headline of a failed add, then the reason. { $reason } is a sentence.
fleet-add-failed-reason = Не удалось добавить в Fleet. { $reason }

# A Fleet route failed: this Machine is in no Fleet.
fleet-tunnel-not-joined = Эта система пока не в Fleet.

# A Fleet route failed: no address answered. { $name } is the Machine, { $tried } the addresses tried.
fleet-tunnel-unreachable = { $name } не ответила по адресам: { $tried }.

# A Fleet route failed: the other side runs another Fleet version. { $name } is the Machine, { $theirs } and { $ours } version numbers.
fleet-tunnel-version-theirs = { $name } нужно обновить: у неё версия Fleet { $theirs }, у этой стороны { $ours }.

# Same, when this Machine is the older one.
fleet-tunnel-version-ours = эту систему нужно обновить: у неё версия Fleet { $theirs }, у этой стороны { $ours }.

# A Fleet route failed: the other Machine took too long. { $name } is the Machine.
fleet-tunnel-timeout = { $name } слишком долго отвечала.

# Remove dialog, the heading of what to do if the Machine is lost. { $name } is the Machine's name.
fleet-remove-lost = Если система { $name } потеряна

# Under that heading. "It" is the Machine; the steps are the rows below.
fleet-remove-lost-line = Копии на ней остаются. Эти шаги сделают их бесполезными.

# The step for every Linear account, beside their names.
fleet-remove-lost-linear = Отключите и подключите снова.

# The step for every Kaneo account.
fleet-remove-lost-kaneo = Замените API-ключ или завершите сеанс в Kaneo.

# The step for every Infisical Machine Identity.
fleet-remove-lost-infisical = Замените секреты клиента в Infisical.

# The shared Secret rows, counted: a row's name, its step under it.
fleet-remove-lost-rows = { $count ->
        [one] { $count } общий секрет
        [few] { $count } общих секрета
        [many] { $count } общих секретов
       *[other] { $count } общего секрета
    }

# The step for the { $count } shared Secret rows.
fleet-remove-lost-rows-step = { $count ->
        [one] Замените его значение там, где он получен.
        [few] Замените их значения там, где они получены.
        [many] Замените их значения там, где они получены.
       *[other] Замените их значения там, где они получены.
    }

fleet-shared-notice = Теперь ваш Fleet делится аккаунтами Linear, Kaneo и Infisical, секретами и привязками задач к репозиториям. Различавшиеся секреты остаются на каждой системе с пометкой «Только в этой системе».
