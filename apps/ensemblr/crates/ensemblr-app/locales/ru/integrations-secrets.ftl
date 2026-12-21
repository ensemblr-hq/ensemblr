## The keyring's, Machine Identities' and Secret rows' words.

# The Secrets pane's line while the computer that holds its Project isn't connected, so nothing it asks can be read or saved.
integrations-secrets-not-connected = Система с этим проектом не подключена, поэтому его секреты нельзя прочитать или сохранить.
# Why one Machine Identity's projects are missing from a merged picker. Case: auth-failed.
integrations-secrets-narrowed-auth-failed = Не удалось получить список проектов Infisical для { $label }: его учётные данные клиента отклонены.
# Why one Machine Identity's projects are missing from a merged picker. Case: unreachable.
integrations-secrets-narrowed-unreachable = Не удалось получить список проектов Infisical для { $label }: его экземпляр недоступен.
# Why one Machine Identity's projects are missing from a merged picker. Case: keyring-unavailable.
integrations-secrets-narrowed-keyring-unavailable = Не удалось получить список проектов Infisical для { $label }: не удалось прочитать секрет клиента из хранилища ключей.
# Why one Machine Identity's projects are missing from a merged picker. Case: secret-missing.
integrations-secrets-narrowed-secret-missing = Не удалось получить список проектов Infisical для { $label }: в хранилище ключей нет секрета клиента.
# What `failure` says. Case: keyring-unavailable.
integrations-secrets-failure-keyring-unavailable = Хранилище ключей недоступно. Перед сохранением секрета выберите зашифрованное файловое хранилище.
# What `failure` says. Case: infisical-insecure-url.
integrations-secrets-failure-infisical-insecure-url = Для Infisical используйте HTTPS, кроме экземпляра в этой системе.
# What `failure` says. Case: infisical-auth-failed.
integrations-secrets-failure-infisical-auth-failed = Infisical отклонил этот ID клиента и секрет клиента.
# What `failure` says. Case: infisical-unreachable.
integrations-secrets-failure-infisical-unreachable = Infisical недоступен.
# What `failure` says. Case: unknown-infisical-account.
integrations-secrets-failure-unknown-infisical-account = Этой Machine Identity больше нет в этой системе.
# What `failure` says. Case: infisical-no-account.
integrations-secrets-failure-infisical-no-account = Ни одна Machine Identity не имеет доступа к связанному экземпляру Infisical.
# What `failure` says. Case: infisical-ambiguous-account.
integrations-secrets-failure-infisical-ambiguous-account = Выберите, какая Machine Identity должна обслуживать эту связь с секретами.
# What `failure` says. Case: invalid-env-name.
integrations-secrets-failure-invalid-env-name = Используйте имя переменной окружения вроде API_KEY. Имена с префиксом ENSEMBLR_ зарезервированы.
# What `notice` says. Case: infisical-fallback-used.
integrations-secrets-notice-infisical-fallback-used = Infisical не ответил, поэтому этот запуск использовал последние полученные значения.
# What `notice` says. Case: infisical-unavailable.
integrations-secrets-notice-infisical-unavailable = Infisical не ответил. Процесс запущен без его переменных.
# What `notice` says. Case: infisical-no-account-for-link.
integrations-secrets-notice-infisical-no-account-for-link = Для этой связи с секретами в этой системе нет подходящей Machine Identity.
# What `notice` says. Case: weak-secret-store-in-use.
integrations-secrets-notice-weak-secret-store-in-use = Секреты лежат в зашифрованном файле, ключ от которого хранится рядом. Это слабее системного хранилища ключей.
# A Secrets notice's fix, where a Workspace shows it.
integrations-secrets-open-secrets = Открыть настройки секретов
# The tooltip of a Workspace's Secrets notice's ×.
integrations-secrets-hide-notice = Скрыть в этом рабочем пространстве до перезапуска Ensemblr
# The Project's link that no Machine Identity here can read.
integrations-secrets-no-identity = Ни одна Machine Identity в этой системе не может прочитать эту связь, поэтому запуски не получают её секреты.
# Keyring.
integrations-secrets-keyring = Хранилище секретов
# Keyring line.
integrations-secrets-keyring-line = Где этот компьютер хранит учётные данные и секреты.
# The same inside a Fleet: it stands above the three account lists.
integrations-secrets-keyring-line-fleet = Где этот компьютер хранит учётные данные и секреты. Аккаунты Linear, Kaneo и Infisical общие для всех систем вашего Fleet.
# The store's row in its card: where they are kept now.
integrations-secrets-stored-in = Хранятся в
# System keyring.
integrations-secrets-system-keyring = Системное хранилище ключей
# Weak file.
integrations-secrets-weak-file = Зашифрованный файл (слабее)
# Memory.
integrations-secrets-memory = Только в памяти
# Unavailable.
integrations-secrets-unavailable = Недоступно
# Accept weak.
integrations-secrets-accept-weak = Использовать зашифрованный файл
# Confirm weak.
integrations-secrets-confirm-weak = Использовать зашифрованный файл
# Weak question.
integrations-secrets-weak-question = Хранить секреты в зашифрованном файле?
# Weak warning.
integrations-secrets-weak-warning = Файл зашифрован, но его ключ хранится рядом. Тот, кто может прочитать оба файла, сможет восстановить секреты.
# Identities.
# Same as English.
integrations-secrets-identities = Infisical
# Identities line.
integrations-secrets-identities-line = Каждая Machine Identity даёт доступ лишь к разрешённым для неё проектам Infisical.
# Add identity.
integrations-secrets-add-identity = Добавить Machine Identity
# Recheck.
integrations-secrets-recheck = Проверить снова
# Remove.
integrations-secrets-remove = Удалить
# Remove line.
integrations-secrets-remove-line = Связанные через неё проекты перестанут получать секреты, пока вы не добавите её снова.
# The question before removing a Machine Identity.
integrations-secrets-remove-question = Удалить { $label }?
# Connected.
integrations-secrets-connected = Подключено
# Auth failed.
integrations-secrets-auth-failed = Учётные данные клиента отклонены
# Unreachable.
integrations-secrets-unreachable = Экземпляр недоступен
# Keyring unavailable.
integrations-secrets-keyring-unavailable = Хранилище ключей недоступно, секрет клиента не прочитан
# Secret missing.
integrations-secrets-secret-missing = Секрет клиента отсутствует: добавьте Machine Identity снова
# Label.
integrations-secrets-label = Название
# Site.
integrations-secrets-site = Экземпляр
# Client id.
integrations-secrets-client-id = ID клиента
# Client secret.
integrations-secrets-client-secret = Секрет клиента
# The fields' placeholders: an example where a label would only repeat.
integrations-secrets-label-placeholder = Например, production
# Client id placeholder.
integrations-secrets-client-id-placeholder = Из Universal Auth этой Machine Identity
# Add.
integrations-secrets-add = Добавить
# Cancel.
integrations-secrets-cancel = Отмена
# Repo link.
integrations-secrets-repo-link = Связь с секретами
# Repo link line.
integrations-secrets-repo-link-line = Связь указывает проект, окружение и путь в Infisical. Значения подставляются только при запуске терминала или скрипта.
# Secret rows.
integrations-secrets-secret-rows = Строки секретов
# Secret rows line.
integrations-secrets-secret-rows-line = Значения только для записи. Ensemblr показывает имена и поля для замены, но не сохранённые значения.
# Value.
integrations-secrets-value = Новое значение
# Delete.
integrations-secrets-delete = Удалить
# Delete line.
integrations-secrets-delete-line = Его значение будет удалено из этой системы без возможности восстановления.
# The question before deleting a secret.
integrations-secrets-delete-question = Удалить { $name }?
# No link.
integrations-secrets-no-link = Для этого репозитория не задана связь с Infisical.
# Loading.
integrations-secrets-loading = Чтение секретов…
# App scope.
integrations-secrets-app-scope = Приложение
# Repository scope.
integrations-secrets-repository-scope = Репозиторий
# Workspace scope.
integrations-secrets-workspace-scope = Рабочее пространство
# Link project.
integrations-secrets-link-project = Проект
# Link environment.
integrations-secrets-link-environment = Окружение
# Link path.
integrations-secrets-link-path = Путь
integrations-secrets-link-path-line = / читает корневую папку окружения.
# Save link.
integrations-secrets-save-link = Сохранить связь
# Save detected line.
integrations-secrets-save-detected-line = Сохранение записывает этот выбор в .ensemblr/settings.toml.
# Detected.
integrations-secrets-detected = Найдено в .infisical.json
# Committed.
integrations-secrets-committed = Сохранено в .ensemblr/settings.toml
# Dismiss.
integrations-secrets-dismiss = Скрыть
# Choose identity.
integrations-secrets-choose-identity = Выбрать Machine Identity
# Workspace.
integrations-secrets-workspace = Записывать через рабочее пространство
# Site needs https.
integrations-secrets-site-needs-https = Адрес начинается с https://.
# Needs client id.
integrations-secrets-needs-client-id = Введите ID клиента этой Machine Identity.
# Needs secret.
integrations-secrets-needs-secret = Введите секрет клиента этой Machine Identity.
# More than one Machine Identity matches the instance.
integrations-secrets-ambiguous-identity = Для этого экземпляра подходят несколько Machine Identity.
# The heading over the names a Secret resolves to.
integrations-secrets-resolved-names = Итоговые имена
# A stored Secret's line.
integrations-secrets-stored-here = Хранится в этой системе. Значение скрыто.
# Under the new Secret's name.
integrations-secrets-name-replaces = Если имя уже есть, его значение будет заменено.
# Secrets with no Project chosen.
integrations-secrets-choose-project = Выберите проект, чтобы изменить его секреты.
# A link whose Machine Identity is gone.
integrations-secrets-unknown-identity = Неизвестная Machine Identity
# What a computer-wide Secret reaches.
integrations-secrets-scope-everywhere = Все проекты и рабочие пространства в этой системе.
# What a Project's Secret reaches.
integrations-secrets-scope-project = Все рабочие пространства этого проекта.
# What a Workspace's Secret reaches.
integrations-secrets-scope-workspace = Только выбранное рабочее пространство.
# The empty list of machine identities.
integrations-secrets-no-identities = Machine Identity пока нет
# The add row's name once an identity is listed.
integrations-secrets-another-identity = Другая Machine Identity
# The add dialog's line: what a machine identity is for.
integrations-secrets-add-identity-line = Machine Identity позволяет Ensemblr читать секреты ваших проектов из Infisical в этой системе при запуске терминала или скрипта.
# Under the client secret field.
integrations-secrets-secret-once = Он отправляется один раз и больше не показывается.

# The hint under the instance field. $us and $eu are the two cloud addresses.
integrations-secrets-site-hint = США: { $us } · ЕС: { $eu }

integrations-secrets-remove-line-fleet = Она будет удалена со всех систем вашего Fleet. Связанные через неё проекты не будут получать секреты, пока вы не добавите её снова.

integrations-secrets-delete-line-fleet = Его значение будет удалено со всех систем вашего Fleet без возможности восстановления.

integrations-secrets-stored-shared = Общее для вашего Fleet. Значение скрыто.

integrations-secrets-stored-only-here = Только в этой системе. Значение скрыто.

integrations-secrets-only-here = Только в этой системе

integrations-secrets-share-question = Сделать { $name } общим для Fleet?

integrations-secrets-share-line = В вашем Fleet уже есть строка с таким именем. Это значение заменит её на всех системах.

integrations-secrets-share-ok = Поделиться
