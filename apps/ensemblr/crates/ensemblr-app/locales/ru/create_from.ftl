## Create from…'s words, and the Project header menu's that open it and its neighbours.

# A tab's name. Case: pull-requests.
create_from-tab-pull-requests = { $forge ->
    [gitlab] Запросы на слияние
   *[other] Pull request
}
# A tab's name. Case: branches.
create_from-tab-branches = Ветки
# A tab's name. Case: issues.
create_from-tab-issues = Задачи
# What the search field says it searches, on `tab`. Case: pull-requests.
create_from-search-pull-requests = Поиск по названию, номеру или автору
# What the search field says it searches, on `tab`. Case: branches.
create_from-search-branches = Поиск по названию
# What the search field says it searches, on `tab`. Case: issues.
create_from-search-issues = Поиск по идентификатору или названию задачи
# The list while the daemon is asked.
create_from-loading = Загрузка…
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests = { $forge ->
    [gitlab] Нет запросов на слияние, подходящих под запрос.
   *[other] Нет pull request, подходящих под запрос.
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests-2 = { $forge ->
    [gitlab] Нет открытых запросов на слияние.
   *[other] Нет открытых pull request.
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches = Нет веток, подходящих под запрос.
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches-2 = Веток нет.
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues = Для этого репозитория нет подходящих задач, ожидающих начала работы.
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues-2 = Для этого репозитория нет задач, ожидающих начала работы.
# The Pull requests tab of a Project with no GitHub or GitLab remote.
create_from-not-on-forge = У этого проекта нет удалённого репозитория на GitHub или GitLab, поэтому pull request и запросов на слияние здесь нет.
# The default choice in the Issues tab's Linear and Kaneo project filter.
create_from-all-projects = Все проекты Linear и Kaneo
create_from-issues-loading = Загрузка задач с «{ $machine }»…
# The Issues list with nothing in it because the repository's Machine can't be reached. $machine is its name.
create_from-issues-offline = Не удаётся подключиться к «{ $machine }», поэтому задачи не загружаются. Они загрузятся после восстановления связи.
# The Issues list with nothing in it because $machine's issues couldn't be read.
create_from-issues-failed = Не удалось загрузить задачи с «{ $machine }».
# The button from an empty Issues list to the Issues view.
create_from-open-issues = Открыть задачи
# The destination Machine picker's tooltip; the picker shows the Machine's name.
# The destination Project button's tooltip.
create_from-repository-tip = Репозиторий
# The button that cuts a new branch.
create_from-create = Создать
# The button that takes a branch over, its pull request with it.
create_from-continue = Продолжить
# See [`CONTINUE`].
create_from-continue-tip = Работать в самой этой ветке. Её pull request или запрос на слияние останется с рабочим пространством.
# The button that opens the Workspace that has the branch.
create_from-open = Открыть
# The button that cuts a new branch from the row's tip.
create_from-new-branch = Новая ветка
# See [`NEW_BRANCH`].
create_from-new-branch-tip = Начать новую ветку от последнего коммита этой. Она будет вливаться обратно в эту ветку.
# A pull or merge request's tag when its head repository can't be named, after its author.
create_from-from-a-fork = Из форка
# A pull or merge request's tag: its author and the repository it comes from. $author is a login, $repository an owner/name or From a fork.
create_from-author-from = { $author } · { $repository }
# The row's Create button for a pull or merge request from another repository.
create_from-fork-tip = Создаёт вашу собственную ветку из коммитов этого запроса. У неё будет собственный pull request или запрос на слияние.
# The question before running another repository's code. $repository is its owner/name.
create_from-fork-ask-title = Запустить код из { $repository }?
# The same question when the repository can't be named.
create_from-fork-ask-title-gone = Запустить код из удалённого или закрытого форка?
# The question's words. $request is the pull or merge request, like #12 or !12. $author is its author's login. $commit is the short commit id.
create_from-fork-ask-body = { $request } от { $author } — из репозитория, который не ваш. В новом рабочем пространстве скрипт настройки, агенты и терминалы выполняют этот код с доступом к вашим файлам, входам в учётные записи и секретам этого репозитория. Ensemblr не изолирует его в песочнице. Сначала прочитайте изменения на странице запроса. Это разрешение действует только для коммита { $commit }.
# The question's button.
create_from-fork-ask-ok = Запустить
# The chosen row's button while its Workspace is made.
create_from-creating = Создание…
# The chosen row's button after its Workspace couldn't be made.
create_from-try-again = Повторить
# Why nothing was made: the Project makes one Workspace at a time.
create_from-one-at-a-time = В этом проекте уже создаётся другое рабочее пространство. Повторите через минуту.
# A draft pull request's tag: its author and that it is a draft. $author is the author's login.
create_from-author-draft = { $author } · Черновик
# A branch only the remote has.
create_from-remote = Удалённая
# The Project header menu's items, in Title Case as every menu is.
create_from-new-workspace = Новое пространство
# See [`NEW_WORKSPACE`].
create_from-create-from = Создать пространство из…
# See [`NEW_WORKSPACE`].
create_from-workspace-archive = Архив
# See [`NEW_WORKSPACE`].
create_from-repository-settings = Настройки
# See [`NEW_WORKSPACE`].
create_from-delete-repository = Удалить репозиторий…
# The delete dialog's title.
create_from-delete-title = Удалить { $project }?
# What deleting a Project with no live Workspace does.
create_from-delete-body = { $archived ->
        [0] Ensemblr забудет репозиторий. Папка { $path } и всё в ней останутся на диске.
        [one] Ensemblr забудет репозиторий и { $archived } архивное рабочее пространство. Папка { $path } и всё в ней останутся на диске.
        [few] Ensemblr забудет репозиторий и его { $archived } архивных рабочих пространства. Папка { $path } и всё в ней останутся на диске.
        [many] Ensemblr забудет репозиторий и его { $archived } архивных рабочих пространств. Папка { $path } и всё в ней останутся на диске.
       *[other] Ensemblr забудет репозиторий и его { $archived } архивных рабочих пространства. Папка { $path } и всё в ней останутся на диске.
    }
# The delete dialog's title while live Workspaces block it: it says what holds instead of asking what it can't do.
create_from-delete-blocked-title = Пока нельзя удалить { $project }
# Why a Project with live Workspaces can't be deleted yet.
create_from-delete-blocked = { $live ->
        [one] Сначала архивируйте { $live } рабочее пространство. Ensemblr удаляет репозиторий, только когда в нём не осталось рабочих пространств.
        [few] Сначала архивируйте его { $live } рабочих пространства. Ensemblr удаляет репозиторий, только когда в нём не осталось рабочих пространств.
        [many] Сначала архивируйте его { $live } рабочих пространств. Ensemblr удаляет репозиторий, только когда в нём не осталось рабочих пространств.
       *[other] Сначала архивируйте его { $live } рабочих пространства. Ensemblr удаляет репозиторий, только когда в нём не осталось рабочих пространств.
    }
create_from-delete-locked = { $locked ->
        [one] В нём заблокировано { $locked } архивное рабочее пространство. Сначала разблокируйте или удалите его в истории.
        [few] В нём заблокированы { $locked } архивных рабочих пространства. Сначала разблокируйте или удалите их в истории.
        [many] В нём заблокировано { $locked } архивных рабочих пространств. Сначала разблокируйте или удалите их в истории.
       *[other] В нём заблокировано { $locked } архивных рабочих пространства. Сначала разблокируйте или удалите их в истории.
    }
create_from-delete-body-machines = { $archived ->
        [0] Ensemblr забудет репозиторий везде, где он клонирован ({ $machines }). Папки останутся на диске.
        [one] Ensemblr забудет репозиторий везде, где он клонирован ({ $machines }) и удалит { $archived } архивное рабочее пространство. Папки останутся на диске.
        [few] Ensemblr забудет репозиторий везде, где он клонирован ({ $machines }) и удалит { $archived } архивных рабочих пространства. Папки останутся на диске.
        [many] Ensemblr забудет репозиторий везде, где он клонирован ({ $machines }) и удалит { $archived } архивных рабочих пространств. Папки останутся на диске.
       *[other] Ensemblr забудет репозиторий везде, где он клонирован ({ $machines }) и удалит { $archived } архивных рабочих пространства. Папки останутся на диске.
    }
create_from-delete-unreachable = { $count ->
        [one] Сейчас недоступны: { $machines }. Копии там останутся и снова появятся в списке, когда связь восстановится.
        [few] Сейчас недоступны: { $machines }. Копии там останутся и снова появятся в списке, когда связь восстановится.
        [many] Сейчас недоступны: { $machines }. Копии там останутся и снова появятся в списке, когда связь восстановится.
       *[other] Сейчас недоступны: { $machines }. Копии там останутся и снова появятся в списке, когда связь восстановится.
    }
create_from-delete-kept = { $machine }: репозиторий остался. { $reason }
create_from-delete-blocked-machines = { $live ->
        [one] Сначала архивируйте { $live } рабочее пространство здесь: { $machines }. Ensemblr удаляет репозиторий, только когда в нём не осталось рабочих пространств.
        [few] Сначала архивируйте его { $live } рабочих пространства здесь: { $machines }. Ensemblr удаляет репозиторий, только когда в нём не осталось рабочих пространств.
        [many] Сначала архивируйте его { $live } рабочих пространств здесь: { $machines }. Ensemblr удаляет репозиторий, только когда в нём не осталось рабочих пространств.
       *[other] Сначала архивируйте его { $live } рабочих пространства здесь: { $machines }. Ensemblr удаляет репозиторий, только когда в нём не осталось рабочих пространств.
    }
create_from-delete-locked-machines = { $locked ->
        [one] В нём заблокировано { $locked } архивное рабочее пространство здесь: { $machines }. Сначала разблокируйте или удалите его в истории.
        [few] В нём заблокированы { $locked } архивных рабочих пространства здесь: { $machines }. Сначала разблокируйте или удалите их в истории.
        [many] В нём заблокировано { $locked } архивных рабочих пространств здесь: { $machines }. Сначала разблокируйте или удалите их в истории.
       *[other] В нём заблокировано { $locked } архивных рабочих пространства здесь: { $machines }. Сначала разблокируйте или удалите их в истории.
    }
# The delete dialog's red button.
create_from-delete = Удалить репозиторий
