## Phase 11's words (ADR 0115): the commands' labels and what each `agent` failure code says, the lead's; Builder A's words for the toggles, the review bar, the Plan card and the queue's panel are in `modes`, Builder C's for chips, the linked row, the checkpoint picker and the restore dialog in `files`.

# What a phase 11 command is called in every menu. Case: toggle-plan-mode.
agent-label-toggle-plan-mode = Режим плана
# What a phase 11 command is called in every menu. Case: toggle-afk-mode.
# Same as English.
agent-label-toggle-afk-mode = AFK
# What a phase 11 command is called in every menu. Case: approve-plan.
agent-label-approve-plan = Одобрить план
# What a phase 11 command is called in every menu. Case: refine-plan.
agent-label-refine-plan = Доработать план
# What a phase 11 command is called in every menu. Case: hand-off-plan.
agent-label-hand-off-plan = Передать план…
# What a phase 11 command is called in every menu. Case: open-plan.
agent-label-open-plan = Открыть план
# What a phase 11 command is called in every menu. Case: restore-checkpoint.
agent-label-restore-checkpoint = Восстановить контрольную точку…
# What a phase 11 command is called in every menu. Case: attach-folder.
agent-label-attach-folder = Прикрепить папку…
# What a phase 11 command is called in every menu. Case: link-directory.
agent-label-link-directory = Прикрепить директорию…
# What a phase 11 command is called in every menu. Case: show-compute-queue.
agent-label-show-compute-queue = Показать очередь вычислений
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-review-pending.
agent-failure-plan-tool-disconnected = Режим планирования недоступен: Harness не подключён к инструменту планирования Ensemblr. Восстановите подключение и повторите попытку.
agent-failure-plan-review-pending = План ждёт вашей проверки. Сначала одобрите его, доработайте или передайте.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: not-planning.
agent-failure-not-planning = Этот чат не в режиме плана.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: no-pending-plan.
agent-failure-no-pending-plan = Нет плана, ожидающего проверки.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-plan-too-long = План слишком длинный: не больше { $limit } символов.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-write-failed.
agent-failure-plan-write-failed = Не удалось сохранить план. Прежняя версия осталась.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-not-found.
agent-failure-checkpoint-not-found = Этой контрольной точки больше нет: её удалили или она не создавалась.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-turns-running = { $running ->
        [one] В этом рабочем пространстве работает { $running } агент. Дождитесь его завершения или остановите его.
        [few] В этом рабочем пространстве работают { $running } агента. Дождитесь их завершения или остановите их.
        [many] В этом рабочем пространстве работают { $running } агентов. Дождитесь их завершения или остановите их.
       *[other] В этом рабочем пространстве работают { $running } агента. Дождитесь их завершения или остановите их.
    }
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-failed.
agent-failure-checkpoint-failed = Не удалось прочитать или восстановить контрольную точку.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-linked-directory-not-absolute = Нельзя прикрепить { $path }: это не полный путь.
# A directory the user tried to link: nothing exists at the path.
agent-failure-linked-directory-missing = Нельзя прикрепить { $path }: там ничего нет.
# A directory the user tried to link: the path is a file.
agent-failure-linked-directory-not-directory = Нельзя прикрепить { $path }: это не папка.
# A directory the user tried to link: the path is the filesystem root.
agent-failure-linked-directory-root = Нельзя прикрепить { $path }: это весь диск.
# A directory the user tried to link: it is inside the Workspace the agent already reads.
agent-failure-linked-directory-inside-workspace = Нельзя прикрепить { $path }: она внутри этого рабочего пространства, которое агент уже читает.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-too-many-linked-directories = К чату можно прикрепить не больше { $limit } директорий.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: unknown-job.
agent-failure-unknown-job = Этого задания уже нет в очереди.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-connector-locked = { $server } нельзя настроить в этой сессии.
