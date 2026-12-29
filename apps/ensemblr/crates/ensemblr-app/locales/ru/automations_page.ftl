automations-page-add = Добавить
automations-page-add-pickup = Подхват задач…
automations-page-add-command = Команда по расписанию…
automations-page-add-pickup-button = Добавить подхват задач
automations-page-add-command-button = Добавить команду по расписанию
automations-page-add-own = Или добавьте своё
automations-page-factory = Настроить factory
automations-page-add-factory = Настроить factory
automations-page-factory-button = Настроить
automations-page-factory-body = Агенты разбирают ваши задачи и открывают pull request для каждой готовой. При настройке в новом пространстве откроется чат с уже набранным сообщением: отправьте его, влейте ветку, а затем включите подхваты здесь.
automations-page-creating = Создание пространства…
automations-page-runs-on = Запускается на
automations-page-use-default = По умолчанию ({ $machine })
automations-page-not-cloned-there = Там не клонирован
automations-page-change-default = Изменить по умолчанию…
automations-page-line-follows = Ваша система по умолчанию. Для этого репозитория можно выбрать другую.
automations-page-line-own = Выбрана только для этого репозитория. По умолчанию у вас { $machine }.
automations-page-line-own-alone = Выбрана только для этого репозитория.
automations-page-line-no-remote = Без удалённого репозитория git этот репозиторий всегда использует систему по умолчанию.
automations-page-line-no-remote-elsewhere = Без удалённого репозитория git этот репозиторий всегда использует систему по умолчанию. На { $machine } его нет, поэтому ничего не запускается.
automations-page-line-same-issues = { $first } и { $second } берут одни и те же задачи, но { $second } выполняется на { $machine }. Ничего нового не запустится, пока оба не будут на одной системе.
automations-page-line-stopping-shared = { $count ->
        [one] Запустится на { $to }, когда { $from } закончит работу над задачами, общими с этим репозиторием.
        [few] Запустится на { $to }, когда { $from } закончат работу над задачами, общими с этим репозиторием.
        [many] Запустится на { $to }, когда { $from } закончат работу над задачами, общими с этим репозиторием.
       *[other] Запустится на { $to }, когда { $from } закончат работу над задачами, общими с этим репозиторием.
    }
automations-page-line-no-fleet = Запускается на этой системе.
automations-page-line-outside = { $machine } не входит в ваш Fleet. Она запускает то, что вы включаете здесь, что бы вы ни выбрали для остальных.
automations-page-line-none = Система не выбрана, поэтому ничего не запускается.

# Under Runs on: the Machine the user chose for this repository alone was removed from the Fleet.
automations-page-line-removed = Система, выбранная для этого репозитория, больше не входит в ваш Fleet. Выберите другую.
automations-page-line-unreachable = { $machine } недоступна. Возможно, на ней всё ещё идут автоматизации.
automations-page-line-outdated = Чтобы запускать это, на { $machine } нужно обновить Ensemblr.
automations-page-line-stopping = { $count ->
        [one] Запустится на { $to }, когда { $from } закончит здесь работу.
        [few] Запустится на { $to }, когда { $from } закончат здесь работу.
        [many] Запустится на { $to }, когда { $from } закончат здесь работу.
       *[other] Запустится на { $to }, когда { $from } закончат здесь работу.
    }
automations-page-line-asking = { $machine } сначала опрашивает Fleet, затем запускает.
automations-page-line-not-cloned = Этого репозитория нет на { $machine }. Создайте там пространство, чтобы клонировать его.
automations-page-new-workspace = Новое пространство
automations-page-issues-from = Задачи из
automations-page-edit-in-issues = Изменить в «Задачах»
# Same as English.
automations-page-source = { $names } · { $tracker }
automations-page-pickups = Подхват задач
automations-page-commands = Команды по расписанию
automations-page-marked = Задачи с отметкой { $marker }
automations-page-not-merged = Не влито. Закоммитьте и влейте { $workspace }, затем включите.
automations-page-open = Открыть { $workspace }
automations-page-off = Выключено. Включите, чтобы запускать.
automations-page-off-no-machine = Выключено. Сначала выберите систему.
automations-page-off-connecting = Выключено. Подключение к { $machine }.
automations-page-off-unreachable = Выключено.
automations-page-off-outdated = Выключено. На { $machine } нужно обновление.
automations-page-off-not-cloned = Выключено. Этого репозитория нет на { $machine }.
automations-page-command-changed = Команда изменилась. Проверьте и включите.
automations-page-prompt-changed = Изменился статус или промпт. Проверьте и включите.
automations-page-links-changed = Связи задач изменились. Проверьте их выше и включите.
automations-page-repository-changed = Репозиторий изменился. Проверьте и включите.
automations-page-no-machine = Система не выбрана.
automations-page-connecting = Подключение к { $machine }.
automations-page-unreachable = { $machine } недоступна.
automations-page-outdated = На { $machine } нужно обновление.
automations-page-waiting = Ожидание остановки: { $machines }.
automations-page-held = Ожидание: см. «Запускается на».
automations-page-not-cloned = Этого репозитория нет на { $machine }.
automations-page-signed-out = На { $machine } не выполнен вход в { $tracker }.
automations-page-signed-out-command = На { $machine } не выполнен вход в { $tracker }. Выполните это на { $machine }:
automations-page-connect = Подключить { $tracker }
automations-page-cli-missing = На { $machine } не установлен { $cli }.
automations-page-install-cli = Установить { $cli }
automations-page-no-source = Нечего брать: ничего не связано.
automations-page-link-issues = Связать задачи
automations-page-unknown-marker = Нет статуса или метки с названием { $marker }.
automations-page-failed = Сбой { $ago } назад.
automations-page-failed-exit = Сбой { $ago } назад: код { $code }.
automations-page-failed-reason = Сбой { $ago } назад: { $reason }
automations-page-running = Выполняется { $span }.
automations-page-started = { $ago } назад: запущено { $count }
automations-page-none-ready = { $ago } назад: готовых задач нет
automations-page-checked = { $ago } назад: проверка для архивации
automations-page-next = Следующий через { $span }
automations-page-edit = Изменить…
automations-page-show-run = Показать запуск
automations-page-runs = Запуски…
automations-page-took = Заняло { $span }
automations-page-remove-body = Автоматизация будет удалена из settings.toml пространства { $workspace }. До слияния этой ветки она продолжит работать.
automations-page-remove-body-new = Автоматизация будет удалена из settings.toml в новом пространстве. До слияния этой ветки она продолжит работать.
automations-page-form-command-title = Добавить команду по расписанию
automations-page-form-command = Команда
automations-page-form-timeout = Остановить через
automations-page-form-save-in = Сохранить в
automations-page-form-new-workspace = Новое пространство
automations-page-form-next = Далее: закоммитьте и влейте ветку, затем включите здесь.
automations-page-form-next-in = Далее: закоммитьте и влейте { $workspace }, затем включите здесь.
automations-page-form-again = Далее: закоммитьте и влейте ветку, затем снова включите здесь. До этого будет выключено.
automations-page-form-again-in = Далее: закоммитьте и влейте { $workspace }, затем снова включите здесь. До этого будет выключено.
automations-page-problem-command = Введите команду.
automations-page-problem-timeout = Целое число и s, m или h, например 1h.
automations-page-busy = Создаётся пространство этого репозитория. Повторите чуть позже.
# In Edit, when the merged block changed under the dialog.
automations-page-form-base-changed = { $name } изменилась в базовой ветке после того, как вы открыли это окно. Ничего не сохранено. Сохраните ещё раз, чтобы заменить это изменение своей версией.
# In Edit, when the Workspace saved in holds neither the merged block nor the one shown.
automations-page-form-other-block = В { $workspace } другая версия { $name }. Ничего не сохранено. Сохраните в «Новое пространство».
# After Remove or Keep, when its Workspace went meanwhile.
automations-page-target-gone = { $workspace } в архиве или удалено, поэтому ничего не изменено.
automations-page-at-once = Задач одновременно
automations-page-at-once-line = Сколько задач одного репозитория берёт одна система.
automations-page-repositories = Репозитории
automations-page-cant-run = Не может запуститься. { $cause }
automations-page-failing = Со сбоями
automations-page-at-work = В работе: { $count }
automations-page-turned-off = Выключены
automations-page-idle = Бездействуют
automations-page-missing = Нет связи с { $machines }. Репозиториев, которые есть только там, в списке нет.
automations-page-none = Пока ни в одном репозитории нет автоматизаций.
automations-page-none-hint = Добавьте автоматизацию на странице «Автоматизации» репозитория.
automations-page-runs-title = Запуски: { $name }
automations-page-runs-reading = Чтение запусков…
automations-page-runs-kept = Хранятся последние 50 запусков.
automations-page-runs-log = Показать журнал
automations-page-today = Сегодня
automations-page-yesterday = Вчера
automations-page-runs-span = С { $from } по { $to }
automations-page-runs-empty =
    { $count ->
        [one] { $count } запуск, готовых задач не было
        [few] { $count } запуска, готовых задач не было
        [many] { $count } запусков, готовых задач не было
       *[other] { $count } запуска, готовых задач не было
    }
automations-page-runs-started = Запущено: { $count }
automations-page-runs-left-out = { $count ->
        [one] Пропущена { $count } задача
        [few] Пропущено { $count } задачи
        [many] Пропущено { $count } задач
       *[other] Пропущено { $count } задачи
    }
automations-page-runs-ended = { $outcome }: { $reason }
automations-page-source-file = { $names } · { $tracker } · из `settings.toml`
automations-page-source-own = { $names } · { $tracker } · ваш список
automations-page-stopped = Остановлено: см. «Запускается на».
automations-page-cant-run-see = Не может запуститься: откройте, чтобы узнать почему
automations-page-signed-out-skipped = На { $machine } не выполнен вход в { $tracker }, поэтому задачи оттуда пропускаются.
automations-page-signed-out-skipped-command = На { $machine } не выполнен вход в { $tracker }, поэтому задачи оттуда пропускаются. Выполните это на { $machine }:
automations-page-cli-missing-skipped = На { $machine } не установлен { $cli }, поэтому задачи { $tracker } пропускаются.
automations-page-repositories-line = Откройте репозиторий, чтобы изменить, где запускаются его автоматизации.
automations-page-open-automations-of = Открыть автоматизации { $repository }
automations-page-show-all = Показать полностью
automations-page-show-less = Свернуть
automations-page-started-of = { $ago } назад: запущено { $started } из { $count }
automations-page-runs-started-of = Запущено: { $started } из { $count }
automations-page-shares-issues = Берёт те же задачи, что и { $repository }, который выполняется на { $machine }.
automations-page-form-issues-from = Задачи из: { $sources }
automations-page-form-no-source = Задачи ещё не связаны.
