## Setup: the cards for Claude Code, Codex and Muse Code, installing and signing in, and Computer use's prompt and overlay.

# Status on a harness card: found, but Concierge has to restart to check it.
setup-status-found = Найден

# Status on a harness card.
setup-status-not-installed = Не установлен

# Setup status: the program is there, but too old to run a Task.
setup-status-too-old = Слишком старая

# Status on a harness card.
setup-status-not-signed-in = Вход не выполнен

# Status on a harness card.
setup-status-signed-in = Вход выполнен

# Status on a harness card when the check couldn't tell.
setup-status-unknown = Неизвестно

# Detail under the Found status.
setup-detail-checks-after-restart = Проверка после перезапуска Concierge

# Detail on a harness card. $version is a version number such as 2.1.296.
setup-detail-version = Версия { $version }

# The version of a program too old to run a Task, and the oldest one that can.
setup-detail-too-old = Версия { $version }. Concierge нужна { $oldest } или новее.

# Shown while an install runs. $harness is Claude Code, Codex or Muse Code.
setup-fix-installing = Установка { $harness }…

# Shown while an install brings a program that is too old up to date. $harness is Claude Code, Codex or Muse Code.
setup-fix-updating = Обновление { $harness }…

# Shown while signing in happens in the browser.
setup-fix-finish-signing-in = Завершите вход в браузере.

# Shown for a moment while a sign-in with a code asks for that code.
setup-fix-getting-code = Получение кода для входа…

# Over the one-time code of a sign-in. The page opens with the button under it.
setup-fix-enter-code = Введите этот код на странице:

# Button that opens the page that takes the code, in the browser.
setup-fix-open-page = Открыть страницу

# Headline when an install failed.
setup-fix-install-failed = Установка не завершилась.

# Primary install button.
setup-fix-install = Установить

# Primary install button when the program is there but too old.
setup-fix-update = Обновить

# Second install button. It says only how it differs from the first.
setup-fix-use-homebrew = Через Homebrew

# Button, second choice beside Update for a Muse Code that Homebrew installed: runs the vendor's installer instead.
setup-fix-use-meta-installer = Через установщик Meta

# The same button for a Codex that Homebrew installed.
setup-fix-use-openai-installer = Через установщик OpenAI

# Under Claude Code's install button: whose installer runs and where it comes from.
setup-fix-says-install-claude-code = Запускает установщик Anthropic с claude.ai

# Under Codex's install button.
setup-fix-says-install-codex = Запускает установщик OpenAI с chatgpt.com

# Under Muse Code's install button.
setup-fix-says-install-muse = Запускает установщик Meta с dev.meta.ai

# Tooltip of the Homebrew button. $cask is the cask it installs.
setup-fix-says-install-homebrew = Запускает cask { $cask } в Homebrew

# Under a sign-in button. $harness is Claude Code or Codex.
setup-fix-says-sign-in-harness = Открывает вход { $harness } в браузере

# Under Muse Code's sign-in button.
setup-fix-says-sign-in-muse = Показывает код, который нужно ввести на странице Meta

# Where no install button is offered. $harness is Claude Code, Codex or Muse Code.
setup-fix-guide = { $harness } можно установить несколькими способами. Следуйте руководству, и Concierge продолжит работу после установки.

# The same when the program is there but too old. $harness is its name.
setup-fix-guide-update = Обновите { $harness } тем способом, которым устанавливали. Способы описаны в руководстве, и Concierge продолжит работу после обновления.

# Button that opens the setup guide in the browser.
setup-fix-open-guide = Открыть руководство по настройке

# Primary sign-in button.
setup-fix-sign-in = Войти

# Second sign-in button for Claude Code.
setup-fix-use-console = Через аккаунт Console

# Tooltip on that button.
setup-fix-use-console-tip = Используется аккаунт Anthropic Console, а не подписка

# Headline when signing in failed.
setup-fix-sign-in-failed = Вход не завершился. Попробуйте ещё раз.

# Button that stops a running install.
setup-fix-stop = Остановить

# Button that cancels a running sign-in.
setup-fix-cancel = Отмена

# Button that closes the output of a run.
setup-fix-hide-details = Скрыть подробности

# Button that opens the output of a run.
setup-fix-show-details = Показать подробности

# Under a sign-in that runs in the browser. The command shows below it.
setup-fix-browser-didnt-open = Браузер не открылся? Выполните в терминале:

# Over the command of a failed run.
setup-fix-or-run-in-terminal = Или выполните в терминале:

# Shown in an output box with no lines.
setup-fix-nothing-printed = Пока ничего не выведено.

# The keys that stop Computer use on Linux, before the desktop names its own. Shown inside a sentence.
setup-kill-switch-default-linux = Ctrl+Alt+Shift+Esc, если вы не меняли сочетание

# The keys that stop Computer use on macOS. Shown inside a sentence.
# Same as English.
setup-kill-switch-default-macos = Control-Option-Shift-Escape

# Title of the Computer use consent prompt. $agent is Claude or Codex.
setup-computer-use-question = Разрешить { $agent } управлять вашим компьютером?

# Body of the consent prompt. $title is the Task's title, $agent is Claude or Codex.
setup-computer-use-body = Задача «{ $title }» запрашивает управление компьютером. Пока ход не закончится, { $agent } видит ваш экран, двигает указатель, нажимает и вводит текст в ваших приложениях.

# The overlay's line while Computer use runs. $agent is Claude or Codex, $title the Task's title.
setup-computer-use-overlay-line = { $agent } управляет вашим компьютером для задачи «{ $title }»

# Under the consent prompt. $kill_switch names the keys that stop it.
setup-computer-use-bar-note = Всё это время вверху экрана остаётся панель. Кнопка «Остановить» на ней прекращает управление, как и { $kill_switch }.

# Button on the consent prompt.
setup-computer-use-deny = Не разрешать

# Button on the consent prompt.
setup-computer-use-allow = Разрешить на этот ход

# Hint on the overlay. $kill_switch names the keys that stop it.
setup-computer-use-overlay-hint = Остановить можно кнопкой «Остановить» или сочетанием { $kill_switch }.

# Button on the overlay that stops Computer use. Keep it short.
setup-computer-use-stop = Остановить
