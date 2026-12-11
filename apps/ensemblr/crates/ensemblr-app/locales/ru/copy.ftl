## Copying settings and sign-ins between Environments, and Open in over SSH.

# Title of the "Copy settings to…" dialog.
copy-settings-title = Копирование настроек
# What copying settings does. $from is the computer the settings come from.
copy-settings-body = Ваши настройки с { $from } записываются на выбранный компьютер. Настройки на нём, которые вы не задавали здесь, остаются как есть.
# The destination picker's label.
copy-copy-to = Копировать на
# Shown while the plan of what to copy loads.
copy-planning = Подсчёт настроек…
# What would be written. $count is the number of settings, $to the destination computer.
copy-will-write = { $count ->
    [0] Копировать нечего: вы не задавали ничего, что переносится на { $to }.
    [one] На { $to } будет записана { $count } настройка.
    [few] На { $to } будут записаны { $count } настройки.
    [many] На { $to } будут записаны { $count } настроек.
   *[other] На { $to } будут записаны { $count } настройки.
}
# What stays behind. $shown is a comma-separated list of up to five setting keys, $more how many further keys are not listed.
copy-left-out = Не включены, так как относятся к одному компьютеру: { $shown }{ $more ->
    [0] {""}
   *[other] {" "}и ещё { $more }
}.
# The dialog's confirm button once the count is known.
copy-settings-ok = { $count ->
    [one] Скопировать { $count } настройку
    [few] Скопировать { $count } настройки
    [many] Скопировать { $count } настроек
   *[other] Скопировать { $count } настройки
}
# The dialog's confirm button before the count is known.
copy-settings-ok-plain = Скопировать настройки
# The confirm button while the copy runs.
copy-copying = Копирование…
# The toast after settings were copied. $count is the number of settings, $to the destination computer.
copy-settings-copied = { $count ->
    [one] На { $to } скопирована { $count } настройка.
    [few] На { $to } скопированы { $count } настройки.
    [many] На { $to } скопировано { $count } настроек.
   *[other] На { $to } скопированы { $count } настройки.
}
# The cancel button.
copy-cancel = Отмена
# Shown when the plan of settings to copy couldn't be read.
copy-plan-failed = Не удалось прочитать настройки для копирования.

# Title of the "Copy sign-in to…" dialog.
copy-sign-in-title = Копирование входа
# What copying a sign-in does. $from is the computer the sign-in comes from.
copy-sign-in-body = Выберите вход на { $from } и компьютер, которому его передать.
# The sign-in picker's label.
copy-what = Вход
# Note under the GitHub row.
copy-github-note = Копирует токен, который gh выводит для github.com; это может быть GH_TOKEN, заданный там для Ensemblr. На этом компьютере он нигде не сохраняется.
# Note under the GitLab row.
copy-gitlab-note = Копирует токен, который glab использует для хоста ниже; это может быть GITLAB_TOKEN, заданный там для Ensemblr. На этом компьютере он нигде не сохраняется.
# Second note under the GitLab row: browser sign-ins give the other computer no refresh token.
copy-gitlab-oauth-note = Если glab выполнил вход через браузер, этот токен истекает через несколько часов на другом компьютере, который не получает refresh token. Выполните там вход через glab auth login, чтобы сохранить его.
# Third note under the GitLab row: a variable on the other computer wins over the copied token.
copy-gitlab-environment-note = GITLAB_TOKEN в окружении другого компьютера имеет приоритет над скопированным токеном.
# The GitLab host field's label. The field starts as gitlab.com.
copy-gitlab-host = Хост GitLab
# Shown under the GitLab host field when it holds no host.
copy-gitlab-host-missing = Введите хост GitLab, например gitlab.com.
# The GitLab sign-in's name in the toast. $host is the host.
# Same as English.
copy-gitlab-named = GitLab ({ $host })
# Note under the Linear row.
copy-linear-note = Linear выполняет вход на каждом компьютере отдельно: здесь откроется браузер, а другой компьютер получит собственный доступ. Токены не копируются.
# An Infisical row. $label names the Infisical sign-in.
# Same as English.
copy-infisical = Infisical: { $label }
# Note under an Infisical row.
copy-infisical-note = Копирует идентификатор клиента и секрет Machine Identity. Секрет передаётся через приложение один раз и здесь не сохраняется.
# Warning shown when the destination keeps secrets in a file. $to is the destination computer.
copy-file-store = На { $to } нет хранилища ключей, поэтому секреты сохраняются в файле. Любой, у кого есть доступ на чтение к файлам этого пользователя, сможет прочитать данные для входа.
# The sign-in dialog's confirm button.
copy-sign-in-ok = Скопировать вход
# The toast after a sign-in was copied. $what names the sign-in, $to the destination computer.
copy-sign-in-copied = Вход { $what } скопирован на { $to }.
# The toast after Linear's own sign-in finished on the other computer. $to is that computer.
copy-linear-connected = Linear подключён на { $to }.
# Shown while the user finishes signing in in their browser.
copy-waiting-browser = Ждём, пока вы завершите вход в браузере…
# Shown when there is no sign-in to copy.
copy-no-sign-ins = Копировать нечего.

# The Open in menu's note for a Workspace on another computer.
copy-remote-note = Открывается по SSH с вашими настройками SSH.
