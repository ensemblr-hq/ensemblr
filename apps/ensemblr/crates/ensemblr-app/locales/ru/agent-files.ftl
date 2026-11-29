## Builder C's words (phase 11): the attach-and-link button and its menu, the linked row, the offer to link a folder outside the Workspace, the prompt's Restore item, the checkpoint picker, and the restore dialog.

# The attach-and-link button's tooltip.
agent-files-menu = Прикрепить папку или сводку либо привязать директорию
# The attach-and-link button's label while no directory is linked.
agent-files-add = Добавить папку
# The menu's heading over the directories linked lately.
agent-files-recent = Недавние
# The menu's heading over the Workspace's saved Session summaries, shown only when there is one to attach.
agent-files-summaries = Сводки
# A summary's row: its title and when it was saved.
agent-files-summary-row = { $title } · { $ago }
# The menu's Recent heading with nothing under it.
agent-files-no-recent = Директорий пока нет
# The folder picker's accept button for Attach Folder….
agent-files-pick-attach = Прикрепить
# The folder picker's accept button for Link Directory….
agent-files-pick-link = Прикрепить
# The linked row's label.
agent-files-linked = Прикреплено
# The linked row's tooltip: what a link lets the agent do, and what it doesn't hold back (ADR 0109).
agent-files-linked-tooltip = Агент может читать эти папки. Его файловые инструменты не могут в них писать, а команда оболочки может, пока режим разрешений не требует спрашивать.
# The linked row while a turn runs and the change waits.
agent-files-pending = Применится при следующей отправке
# A linked directory's remove button.
agent-files-unlink = Открепить
# The offer's button.
agent-files-link-it = Прикрепить директорию
# The offer's dismiss button.
agent-files-dismiss = Скрыть
# The offer beside a folder the Workspace doesn't hold.
agent-files-outside = { $path } находится вне этого рабочего пространства.
# A prompt's menu item.
agent-files-restore-item = Вернуть файлы к состоянию до этого хода…
# Why a prompt's Restore item is off. Case: turns-running.
agent-files-blocked-turns-running = Дождитесь, пока агенты этого рабочего пространства закончат.
# Why a prompt's Restore item is off. Case: disconnected.
agent-files-blocked-disconnected = Ensemblr не подключён к своему демону.
# Why a prompt's Restore item is off. Case: pruned.
agent-files-blocked-pruned = Этой контрольной точки больше нет: хранятся только 200 последних.
# The restore dialog's title once the restore failed.
agent-files-restore-failed = Не удалось восстановить файлы
# The picker's title.
agent-files-picker-title = Восстановить контрольную точку
# The picker's line under its title.
agent-files-picker-note = Выберите ход, чтобы восстановить файлы рабочего пространства в том виде, в каком они были перед его началом.
# The picker with nothing to list.
agent-files-picker-empty = Контрольных точек пока нет. Перед каждым ходом создаётся новая точка.
# A backup's line in the picker: the files as they were before a restore.
agent-files-backup = Ваши файлы до восстановления
# A checkpoint whose chat is gone.
agent-files-no-chat = Закрытый чат
# How long ago, in the picker's words.
agent-files-ago-just-now = только что
# How long ago, in the picker's words.
agent-files-ago-minutes = { $minutes } мин назад
# How long ago, in the picker's words.
agent-files-ago-hours = { $hours } ч назад
# How long ago, in the picker's words.
agent-files-ago-yesterday = вчера
# How long ago, in the picker's words.
agent-files-ago-days = { $days ->
        [one] { $days } день назад
        [few] { $days } дня назад
        [many] { $days } дней назад
       *[other] { $days } дня назад
    }
# `files` files.
agent-files-count-files = { $files ->
        [one] { $files } файл
        [few] { $files } файла
        [many] { $files } файлов
       *[other] { $files } файла
    }
# The restore dialog's title.
agent-files-restore-title-some = Вернуть файлы к состоянию до «{ $prompt }»?
# The restore dialog's title. Case: none.
agent-files-restore-title-none = Вернуть файлы к состоянию до этого хода?
# The dialog's heading over the files.
agent-files-files-change-none = Файлы не изменятся: они уже в этом состоянии.
# The dialog's heading over the files.
agent-files-files-change = { $files ->
        [one] Изменится { $files } файл
        [few] Изменятся { $files } файла
        [many] Изменятся { $files } файлов
       *[other] Изменятся { $files } файла
    }
# The dialog's promise.
agent-files-backup-note = Сначала текущие файлы сохранятся как контрольная точка, так что это можно отменить.
# The commits since the checkpoint, which stay.
agent-files-commits-since = { $commits ->
        [one] { $commits } коммит, сделанный после, останется; его изменения появятся как неиндексированные.
        [few] { $commits } коммита, сделанных после, останутся; их изменения появятся как неиндексированные.
        [many] { $commits } коммитов, сделанных после, останутся; их изменения появятся как неиндексированные.
       *[other] { $commits } коммита, сделанных после, останутся; их изменения появятся как неиндексированные.
    }
# What a restore does to one file. Case: remove.
agent-files-undo-remove = удалён
# What a restore does to one file. Case: revert.
agent-files-undo-revert = возвращён к прежнему виду
# What a restore does to one file. Case: bring-back.
agent-files-undo-bring-back = восстановлен
# The checkbox under the files.
agent-files-branch = Также создать здесь ветку диалога
# Asks the daemon again after a load failed.
agent-files-retry = Повторить
# The dialog's Cancel.
agent-files-cancel = Отмена
# The dialog's confirm.
agent-files-restore = Восстановить файлы
# The confirm while the restore runs.
agent-files-restoring = Восстановление…
# The toast once it's done.
agent-files-restored = { $files ->
        [one] Восстановлен { $files } файл. Прежние файлы сохранены в контрольной точке.
        [few] Восстановлено { $files } файла. Прежние файлы сохранены в контрольной точке.
        [many] Восстановлено { $files } файлов. Прежние файлы сохранены в контрольной точке.
       *[other] Восстановлено { $files } файла. Прежние файлы сохранены в контрольной точке.
    }
