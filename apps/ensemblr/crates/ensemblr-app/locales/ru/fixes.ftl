## Install and Sign-in fixes: their buttons, the line under them, what a run in progress says and how a failure reads.

# The main button of an Install. Keep it short.
fixes-install = Установить

# The main button of an install, when the program is there but too old.
fixes-update = Обновить
# The main button of a Sign-in. Keep it short.
fixes-sign-in = Войти
# The main button of a Sign-in the user already has. Keep it short.
fixes-sign-in-again = Войти снова
# The button of Claude Code's second way to sign in: an Anthropic Console account.
fixes-use-console = Через аккаунт Console
# Ends a run. Keep it short.
fixes-stop = Остановить
# Starts a failed run again. Keep it short.
fixes-try-again = Повторить
# Clears a failed run. Keep it short.
fixes-dismiss = Скрыть
# Opens the page the code goes to. Keep it short.
fixes-open-page = Открыть страницу
# Under a failure's last lines; a command in a terminal follows.
fixes-run-yourself = Или выполните в терминале:
# Over a code to type on a page; the code follows.
fixes-code-head = Введите этот код на странице:
# The empty output of a run that printed nothing yet.
fixes-no-output = Пока ничего не выведено.
# The account a Harness is signed in as. $account is its name.
fixes-signed-in-as = Вход выполнен как { $account }

# The button of a way that isn't the first. $from names the package manager or the place the daemon uses.
fixes-use-from = Использовать { $from }

# What a run says while it goes on: Git's installer is open in a window.
fixes-working-git-installer = Ожидание установщика macOS. Завершите установку в открывшемся окне.
# What an install run says while it goes on.
fixes-working-installing = Установка…
# What an update of a program that is too old says while it goes on.
fixes-working-updating = Обновление…
# What a sign-in run says before the browser opens.
fixes-working-starting-sign-in = Запуск входа…
# What a sign-in run says while it waits for the browser.
fixes-working-finish-signing-in = Завершите вход в браузере.
# The same, for a named program. $name is the Harness's name or GitHub.
fixes-working-finish-signing-in-to = Завершите вход в { $name } в браузере.

# The line under a way's buttons: Git's install opens Apple's installer.
fixes-says-install-git = Открывает установщик Apple для Command Line Tools
# The line under a way's buttons: a forge's CLI through Homebrew. $forge is the forge: github, gitlab or other.
fixes-says-install-forge-homebrew = { $forge ->
    [gitlab] Запускает формулу glab из Homebrew
   *[other] Запускает формулу gh из Homebrew
}
# The line under a way's buttons: a forge's CLI from its releases. $forge is the forge: github, gitlab or other.
fixes-says-install-forge = { $forge ->
    [gitlab] Скачивает glab из релизов GitLab и проверяет подпись
   *[other] Скачивает gh из релизов GitHub и проверяет подпись
}
# The line under a way's buttons: a Harness through Homebrew. $cask is the cask's name.
fixes-says-install-harness-homebrew = Запускает cask { $cask } в Homebrew
# The line under a way's buttons: Codex's own installer.
fixes-says-install-codex = Запускает установщик OpenAI с chatgpt.com
# What Install does for Muse Code: whose installer it runs, and from where.
fixes-says-install-muse = Запускает установщик Meta с dev.meta.ai
# The line under a way's buttons: Claude Code's own installer.
fixes-says-install-claude-code = Запускает установщик Anthropic с claude.ai
# The line under a way's buttons: another Harness's own installer. $harness is its name.
fixes-says-install-harness = Запускает установщик { $harness }
# The line under a way's buttons: a forge's CLI sign-in. $forge is the forge: github, gitlab or other.
fixes-says-sign-in-forge = { $forge ->
    [gitlab] Открывает вход GitLab CLI в браузере
   *[other] Открывает вход GitHub CLI в браузере
}
# The line under a way's buttons: Claude Code's Console sign-in.
fixes-says-sign-in-console = Использует аккаунт Anthropic Console, а не подписку
# The line under a way's buttons: a Harness's sign-in. $harness is its name.
fixes-says-sign-in-harness = Открывает вход { $harness } в браузере

# What Sign in does for Muse Code: a code shows here, and the user enters it on Meta's page.
fixes-says-sign-in-muse = Показывает код, который нужно ввести на странице Meta

# The line over one GitLab host's sign-in command in Setup. $host is the host, such as gitlab.com.
fixes-sign-in-host = Войти в { $host }
# The tooltip of Run in a terminal on a GitLab host's sign-in: glab asks how to sign in there, so Ensemblr never sees the token.
fixes-says-sign-in-terminal = Открывает терминал с введённой командой входа glab. Браузер, код или токен вы выбираете там.
# Under a GitLab sign-in command while no Workspace is open to run it in.
fixes-terminal-needs-workspace = Скопируйте команду и выполните её в своём терминале или откройте рабочее пространство на этом компьютере, чтобы выполнить её здесь.
