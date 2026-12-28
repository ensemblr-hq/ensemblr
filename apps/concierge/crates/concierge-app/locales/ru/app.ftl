## The app shell: the tray icon, and the notices the app raises when a request fails.

# The tray menu's first item: brings the Main window forward.
app-tray-open = Открыть Concierge
# The tray menu's item that opens the Quick panel.
app-tray-quick-panel = Быстрая панель
# The tray menu's item that starts a new Chat.
app-tray-new-chat = Новый чат
# The tray menu's item that opens Settings.
app-tray-settings = Настройки…
# The tray menu's last item: the only way to end the app (it keeps running with its windows closed).
app-tray-quit = Выйти
# The tray icon's tooltip while Tasks wait for the user to allow something or answer.
app-tray-waiting = { $count ->
    [one] { $count } задача ждёт вас
    [few] { $count } задачи ждут вас
    [many] { $count } задач ждут вас
   *[other] { $count } задачи ждут вас
}

# The error notice or empty-state line when a request has no daemon to go to.
app-cant-reach-concierge-in-the-background = Не удаётся связаться с Concierge в фоне.

# The notice when a Task is started while another is still being started.
app-concierge-is-already-starting-a-task = Concierge уже запускает задачу.

# The start of a failure notice: starting a new Chat failed. A reason follows it.
app-couldnt-start-a-chat = Не удалось начать чат

# The start of a failure notice: starting a Cowork task failed. A reason follows it.
app-couldnt-start-a-cowork-task = Не удалось начать совместную задачу

# The start of a failure notice: starting a Task in a Project failed. A reason follows it.
app-couldnt-start-a-task = Не удалось начать задачу

# A failure notice: what failed (a sentence without its full stop, one of the "Couldn't ..." messages), then the reason from the daemon.
app-failed-try-again = { $failure }. Попробуйте ещё раз. ({ $error })

# The start of a failure notice: saving an Automation failed. A reason follows it.
app-couldnt-save-the-automation = Не удалось сохранить автоматизацию

# The start of a failure notice: turning an Automation on failed. A reason follows it.
app-couldnt-enable-the-automation = Не удалось включить автоматизацию

# The start of a failure notice: turning an Automation off failed. A reason follows it.
app-couldnt-disable-the-automation = Не удалось выключить автоматизацию

# The start of a failure notice: renaming an Automation failed. A reason follows it.
app-couldnt-rename-the-automation = Не удалось переименовать автоматизацию

# The start of a failure notice: moving an Automation failed. A reason follows it.
app-couldnt-move-the-automation = Не удалось переместить автоматизацию

# The start of a failure notice: deleting an Automation failed. A reason follows it.
app-couldnt-delete-the-automation = Не удалось удалить автоматизацию

# The start of a failure notice: starting a Run of an Automation failed. A reason follows it.
app-couldnt-start-a-run = Не удалось начать запуск

# The start of a failure notice: making a new secret for an Automation's trigger failed. A reason follows it.
app-couldnt-make-a-new-secret = Не удалось создать новый секрет

# The notice when the Task's Project is gone from the daemon, so its folder can't be opened.
app-this-task-isnt-in-a-project-any = Эта задача больше не относится к проекту.

# The start of a failure notice: opening a folder in the file manager failed. A reason follows it.
app-couldnt-open-the-file-manager = Не удалось открыть файловый менеджер

# The start of a failure notice: opening a file failed. A reason follows it.
app-couldnt-open-the-file = Не удалось открыть файл

# The start of a failure notice: showing a file in its folder failed. A reason follows it.
app-couldnt-show-the-file-in-its-folder = Не удалось показать файл в его папке

# The notice when a file the user asked to open is gone. `name` is its file name.
app-file-gone = Файла { $name } больше нет на диске. Возможно, его переместили или удалили.

# What the picker says about a Share for a Task the daemon doesn't have. `task` is its id.
app-no-such-task = В Concierge нет задачи { $task }. Выберите другую.

# The reason shown when Settings can't open the global shortcuts' settings because the shortcut service isn't running. Lowercase: it follows a lead-in.
app-global-shortcuts-not-running = глобальные горячие клавиши не работают

# The start of a failure notice: restarting the daemon's service failed. A reason follows it.
app-couldnt-restart-the-service = Не удалось перезапустить службу

# The notice when a file chosen as a Skill couldn't be added. `name` is its file name, `reason` why.
app-couldnt-add-skill = Не удалось добавить { $name } в навыки. ({ $reason })

# Why a chosen file isn't added as a Skill. Lowercase: it follows a lead-in.
app-skill-too-big = он слишком велик для навыка

# The start of a failure notice: renaming a Task failed. A reason follows it.
app-couldnt-rename-the-task = Не удалось переименовать задачу

# The start of a failure notice: pinning a Task failed. A reason follows it.
app-couldnt-pin-the-task = Не удалось закрепить задачу

# The start of a failure notice: unpinning a Task failed. A reason follows it.
app-couldnt-unpin-the-task = Не удалось открепить задачу

# The start of a failure notice: moving a Task failed. A reason follows it.
app-couldnt-move-the-task = Не удалось переместить задачу

# The start of a failure notice: deleting a Task failed. A reason follows it.
app-couldnt-delete-the-task = Не удалось удалить задачу

# The start of a failure notice: creating a Project failed. A reason follows it.
app-couldnt-create-the-project = Не удалось создать проект

# The start of a failure notice: renaming a Project failed. A reason follows it.
app-couldnt-rename-the-project = Не удалось переименовать проект

# The start of a failure notice: deleting a Project failed. A reason follows it.
app-couldnt-delete-the-project = Не удалось удалить проект

# The start of a failure notice: moving a Project failed. A reason follows it.
app-couldnt-move-the-project = Не удалось переместить проект

# The start of a failure notice: attaching a Folder to a Project failed. A reason follows it.
app-couldnt-attach-the-folder = Не удалось прикрепить папку

# The start of a failure notice: detaching a Folder from a Project failed. A reason follows it.
app-couldnt-detach-the-folder = Не удалось открепить папку

# The start of a failure notice: mapping a Folder to a place on this computer failed. A reason follows it.
app-couldnt-map-the-folder = Не удалось указать расположение папки

# The start of a failure notice: forgetting where a Folder is on this computer failed. A reason follows it.
app-couldnt-forget-where-the-folder-is = Не удалось забыть расположение папки

# The start of a failure notice: opening a Project's Instructions failed. A reason follows it.
app-couldnt-open-the-instructions = Не удалось открыть инструкции

# The notice when something is asked of Concierge before its setup is finished.
app-concierge-isnt-set-up-yet-finish-on = Concierge ещё не настроен. Сначала завершите настройку на экране настройки.

# The start of a failure notice: starting the install of Claude Code failed. A reason follows it.
app-couldnt-start-installing = Не удалось начать установку

# The start of a failure notice: stopping the install of Claude Code failed. A reason follows it.
app-couldnt-stop-installing = Не удалось остановить установку

# The start of a failure notice: starting Claude's sign-in failed. A reason follows it.
app-couldnt-start-signing-in = Не удалось начать вход

# The start of a failure notice: cancelling Claude's sign-in failed. A reason follows it.
app-couldnt-cancel-signing-in = Не удалось отменить вход

# The name of the global shortcut that opens or closes the Quick panel, in the desktop's own shortcut settings.
app-open-or-close-the-concierge-quick-panel = Открыть или закрыть быструю панель Concierge

# The name of the global shortcut that sends the copied text to Concierge (macOS), in the desktop's shortcut settings.
app-send-copied-text-to-concierge = Отправить скопированный текст в Concierge

# The name of the global shortcut that sends the selected text to Concierge (Linux), in the desktop's shortcut settings.
app-send-selection-to-concierge = Отправить выделенное в Concierge

# Why the daemon can't start: the app's code signature was refused. Shown in Settings after a lead-in.
app-bad-signature = macOS не принимает подпись этой копии; переустановите Concierge

# A refusal from macOS's background-service manager. `said` is the system's description, `code` its error code to look up.
app-service-error = { $said } (ошибка SMAppService { $code })

# Why the daemon can't start from an app without its launch agent. Shown in Settings after a lead-in.
app-missing-part = в этой копии Concierge не хватает компонента; переустановите его

# Why the daemon doesn't start while the user has its launch agent turned off. `where` names the macOS settings page.
app-agent-turned-off = Concierge не разрешено работать в фоне; включите это в разделе { $where }

# Shown when a pasted picture can't be kept (Linux). The two names are environment variables and stay as written.
app-nowhere-for-pictures-linux = Не заданы ни XDG_CACHE_HOME, ни HOME, поэтому вставленное изображение негде сохранить.

# Shown when a pasted picture can't be kept (macOS). HOME is an environment variable and stays as written.
app-nowhere-for-pictures-macos = Не задана HOME, поэтому вставленное изображение негде сохранить.

# Shown when a picture can't be copied because the desktop has no clipboard Concierge can reach.
app-no-clipboard = Некуда копировать изображение: у рабочего стола нет ни Wayland data control, ни X11.

# What the Automation form says once a save went through.
app-saved = Сохранено.

# What the Automation form says once Run now started a Run on this computer.
app-started-a-run-it-shows-under-runs = Запуск начат. Он появится в разделе «Запуски».

# What the Automation form says once its trigger's secret was replaced.
app-made-a-new-secret-the-old-one = Создан новый секрет. Старый больше не работает.

# What the Automation editor says when there is nowhere to write the prompt file.
app-concierge-cant-find-your-cache-directory-so = Concierge не нашёл вашу папку кэша, поэтому не может открыть промпт в редакторе.

# The start of a failure notice: opening an Automation's prompt in the user's editor failed. A reason follows it.
app-couldnt-open-the-prompt-in-your-editor = Не удалось открыть промпт в редакторе

# What the Automation editor says once it took in a save from the user's editor.
app-took-in-the-prompt-you-saved-in = Взят промпт, сохранённый в редакторе. Чтобы оставить его, нажмите «Сохранить».

app-couldnt-read-the-prompt-you-saved = Не удалось прочитать промпт, сохранённый в редакторе

# The notice when the composer's @ file search failed. `error` says why.
app-couldnt-look-for-files = Не удалось найти файлы. ({ $error })

# The start of a failure notice: sending the user's answer to a Computer use request failed. A reason follows it.
app-couldnt-send-your-answer = Не удалось отправить ваш ответ

# The start of a failure notice: stopping a Computer use session failed. A reason follows it.
app-couldnt-stop-computer-use = Не удалось остановить управление компьютером

# The start of a failure notice: starting a Computer use session failed. A reason follows it.
app-couldnt-start-computer-use = Не удалось начать управление компьютером

# What "Couldn't change ..." names when several Connectors were changed at once. Lowercase: it sits inside a sentence.
app-the-connectors = коннекторы

# The notice when saving a Connector's setting failed. `subject` is the Connector's name, or "the Connectors"; `error` says why.
app-couldnt-change-connectors = Не удалось изменить: { $subject }. Попробуйте ещё раз. ({ $error })

# The notice when reading Ensemblr's Projects failed. `what` is the sentence saying it, `error` why.
app-links-read-failed = { $what }. ({ $error })

# The folder chooser's confirm button (it attaches the chosen Folder).
app-attach = Прикрепить

# What the UI says when the folder chooser can't open on Linux. The portal package names stay as written.
app-no-file-chooser-linux = Concierge не удалось открыть выбор файлов. Установите портал XDG desktop portal с такой функцией, например xdg-desktop-portal-gtk или xdg-desktop-portal-kde.

# What the UI says when the folder chooser can't open on macOS.
app-no-file-chooser-macos = Concierge не удалось открыть выбор файлов.

# What a picture's placeholder says when the daemon couldn't be asked about it.
app-couldnt-ask-for-it-it-shows-once = Не удалось запросить. Оно появится, когда Concierge вернётся.

# Why a picture isn't shown: it is outside the Task's Folders.
app-picture-its-outside-this-tasks-folders = Оно вне папок этой задачи.

# Why a picture isn't shown: loading pictures from the web is off.
app-picture-pictures-from-the-web-are-off-in = Изображения из интернета выключены в настройках.

# Why a picture isn't shown: its web address isn't https.
app-picture-its-address-isnt-secure-so-it-wasnt = Его адрес не защищён, поэтому оно не загружено.

# Why a picture isn't shown: the Task's Access level can't reach the web.
app-picture-this-tasks-access-level-doesnt-reach-the = Уровень доступа этой задачи не даёт выхода в интернет.

# Why a picture isn't shown: the file doesn't exist.
app-picture-theres-no-such-file = Такого файла нет.

# Why a picture isn't shown: the file is over the size limit.
app-picture-its-larger-than-10-mb = Оно больше 10 МБ.

# Why a picture isn't shown: the file isn't an image.
app-picture-it-isnt-a-picture = Это не изображение.

# Why a picture isn't shown: the address didn't answer.
app-picture-couldnt-reach-it = Не удалось связаться с адресом.

# Why a picture isn't shown: its address is on the local network, which answers can't reach.
app-picture-local-address = Оно находится в сети этого компьютера, до которой ответы не доходят.

# What the dialog says when the Accounts pane was busy at its last step.
app-another-request-about-the-accounts-is-running = Выполняется другой запрос по аккаунтам. Попробуйте через минуту.

# The notice when deleting a Memory file failed. `name` is the file's name, `error` why.
app-couldnt-delete-memory-file = Не удалось удалить { $name }. Попробуйте ещё раз. ({ $error })

# The start of a failure notice: changing the Task's model failed. A reason follows it.
app-couldnt-change-the-model = Не удалось изменить модель

# The start of a failure notice: changing the Task's thinking level failed. A reason follows it.
app-couldnt-change-the-thinking-level = Не удалось изменить уровень размышления

# The start of a failure notice: changing the Task's agent (Harness) failed. A reason follows it.
app-couldnt-change-the-agent-for-this-task = Не удалось изменить агента для этой задачи

# The start of a failure notice: changing which Account a Task syncs to failed. A reason follows it.
app-couldnt-change-where-this-task-syncs = Не удалось изменить, где синхронизируется эта задача

# The start of a failure notice: changing the Task's Access level; `access` is the level's name failed. A reason follows it.
app-couldnt-change-access = Не удалось изменить уровень доступа на «{ $access }»

# The start of a failure notice: turning a Grant on for a Task failed. A reason follows it.
app-couldnt-switch-grant-on = Не удалось включить «{ $grant }»

# The start of a failure notice: turning a Grant off for a Task failed. A reason follows it.
app-couldnt-switch-grant-off = Не удалось выключить «{ $grant }»

# The open panel's button when Open with… asks which app to use.
app-open = Открыть

# What the Share picker says when there is nothing to send.
app-theres-nothing-to-share = Нечего отправлять.

# What the Share picker says when the shortcut found no selected text and the clipboard is empty.
app-no-text-is-selected-and-the-clipboard = Текст не выделен, и буфер обмена пуст.

# Notice when the AppImage couldn't install itself as the app started. { $reason } is the system's own error, in English.
app-couldnt-set-up-start-at-login = Не удалось настроить запуск Concierge при входе. Чтобы повторить, запустите AppImage с параметром --install в терминале. ({ $reason })
