# Same as English.
integrations-kaneo-name = Kaneo
# The connect row's name while no account is listed.
integrations-kaneo-not-connected = Ни один аккаунт Kaneo не подключён
integrations-kaneo-description = Учётная запись открывает доступ ко всем вашим организациям Kaneo и проектам Kaneo.
integrations-kaneo-connect = Подключить Kaneo
integrations-kaneo-connect-key = Подключить по ключу API
integrations-kaneo-browser = Войти через браузер
integrations-kaneo-address = Адрес Kaneo
integrations-kaneo-address-help = Адрес, по которому вы открываете Kaneo. Нужен HTTPS, кроме localhost и петлевых адресов.
integrations-kaneo-api-address = Адрес API (необязательно)
integrations-kaneo-key = Ключ API
integrations-kaneo-key-help = Создайте ключ в Kaneo: Settings → Account → API Keys.
integrations-kaneo-key-required = Введите ключ API или войдите через браузер.
integrations-kaneo-connected = Подключено
integrations-kaneo-reconnect = Переподключить
integrations-kaneo-reconnect-required = Требуется переподключение
integrations-kaneo-unreachable = Недоступно
integrations-kaneo-spec-refused = Спецификация отклонена
integrations-kaneo-disconnect = Отключить
# The question the disconnect dialog asks.
integrations-kaneo-disconnect-title = Отключить эту учётную запись Kaneo?
integrations-kaneo-disconnect-body = Её токен и кэшированные задачи будут удалены с этого компьютера.
integrations-kaneo-address-invalid = Введите адрес HTTPS; HTTP разрешён только для localhost и петлевых адресов.
integrations-kaneo-spec-notice = В этом экземпляре Kaneo отсутствует { $missing }. Поддерживается с { $floor }.
integrations-kaneo-unauthorized = Kaneo отклонил данные доступа. Переподключите учётную запись.
integrations-kaneo-rate-limited = Kaneo ограничивает запросы. Повторите позже.
integrations-kaneo-sign-in-timed-out = Время входа в Kaneo истекло. Повторите.
integrations-kaneo-sign-in-denied = Вход в Kaneo отклонён. Повторите.
integrations-kaneo-sign-in-canceled = Вход в Kaneo отменён.
integrations-kaneo-ports-busy = Порты обратного вызова заняты. Закройте другой вход и повторите.
integrations-kaneo-asset-host-refused = Kaneo отклонил адрес вложения.
integrations-kaneo-narrowed = Некоторые учётные записи Kaneo недоступны. Показаны задачи из кеша.
integrations-kaneo-close-out-skipped = Не удалось закрыть связанную задачу Kaneo.
integrations-kaneo-project-key-ambiguous = Ключ соответствует нескольким проектам Kaneo. Укажите id проекта Kaneo.
integrations-kaneo-sync-paused = Синхронизация Kaneo приостановлена из-за лимита запросов. Продолжится при следующем обновлении.
# Same as English.
integrations-kaneo-account-line = Вход выполнен как { $user } · { $state }{ $has-refusal ->
        [yes] { " " }· { $refusal }
       *[no] { "" }
    }{ $has-expiry ->
        [yes] { " " }· { $expiry }
       *[no] { "" }
    }
integrations-kaneo-expires = Сессия истекает: { $expiry }
integrations-kaneo-copy-note = Данные Kaneo однократно копируются в хранилище секретов выбранного окружения.

# Same as English.
integrations-kaneo-account-name = { $name } · { $detail }
integrations-kaneo-account-name-both = { $name } · { $authority } · { $person }
# Same as English.
integrations-kaneo-copy-name = Kaneo: { $account }

integrations-kaneo-disconnect-body-fleet = Его токен и кэшированные задачи будут удалены со всех систем вашего Fleet.
