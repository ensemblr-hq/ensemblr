## Setup: the cards for Claude Code, Codex and Muse Code, installing and signing in, and Computer use's prompt and overlay.

# Status on a harness card: found, but Concierge has to restart to check it.
setup-status-found = Detectado

# Status on a harness card.
setup-status-not-installed = Sin instalar

# Status on a harness card.
setup-status-not-signed-in = Sesión sin iniciar

# Status on a harness card.
setup-status-signed-in = Sesión iniciada

# Status on a harness card when the check couldn't tell.
setup-status-unknown = Desconocido

# Detail under the Found status.
setup-detail-checks-after-restart = Se comprobará cuando Concierge se reinicie

# Detail on a harness card. $version is a version number such as 2.1.296.
setup-detail-version = Versión { $version }

# Shown while an install runs. $harness is Claude Code, Codex or Muse Code.
setup-fix-installing = Instalando { $harness }…

# Shown while signing in happens in the browser.
setup-fix-finish-signing-in = Termina de iniciar sesión en tu navegador.

# Shown for a moment while a sign-in with a code asks for that code.
setup-fix-getting-code = Obteniendo un código de inicio de sesión…

# Over the one-time code of a sign-in. The page opens with the button under it.
setup-fix-enter-code = Escribe este código en la página:

# Button that opens the page that takes the code, in the browser.
setup-fix-open-page = Abrir página

# Headline when an install failed.
setup-fix-install-failed = La instalación no se completó.

# Primary install button.
setup-fix-install = Instalar

# Second install button. It says only how it differs from the first.
setup-fix-use-homebrew = Usar Homebrew

# Where no install button is offered. $harness is Claude Code, Codex or Muse Code.
setup-fix-guide = Hay varias formas de instalar { $harness }. Sigue la guía. Concierge continuará cuando se complete la instalación.

# Button that opens the setup guide in the browser.
setup-fix-open-guide = Abrir la guía de configuración

# Primary sign-in button.
setup-fix-sign-in = Iniciar sesión

# Second sign-in button for Claude Code.
setup-fix-use-console = Usar una cuenta de Console

# Tooltip on that button.
setup-fix-use-console-tip = Usa una cuenta de Anthropic Console, no una suscripción

# Headline when signing in failed.
setup-fix-sign-in-failed = El inicio de sesión no se completó. Inténtalo de nuevo.

# Button that stops a running install.
setup-fix-stop = Detener

# Button that cancels a running sign-in.
setup-fix-cancel = Cancelar

# Button that closes the output of a run.
setup-fix-hide-details = Ocultar detalles

# Button that opens the output of a run.
setup-fix-show-details = Mostrar detalles

# Under a sign-in that runs in the browser. The command shows below it.
setup-fix-browser-didnt-open = ¿No se abrió el navegador? Ejecuta esto en una terminal:

# Over the command of a failed run.
setup-fix-or-run-in-terminal = También puedes ejecutarlo en una terminal:

# Shown in an output box with no lines.
setup-fix-nothing-printed = Todavía no hay salida.

# The keys that stop Computer use on Linux, before the desktop names its own. Shown inside a sentence.
setup-kill-switch-default-linux = Ctrl+Alt+Shift+Esc si no cambiaste el atajo

# The keys that stop Computer use on macOS. Shown inside a sentence.
# Same as English.
setup-kill-switch-default-macos = Control-Option-Shift-Escape

# Title of the Computer use consent prompt. $agent is Claude or Codex.
setup-computer-use-question = ¿Permitir que { $agent } use tu equipo?

# Body of the consent prompt. $title is the Task's title, $agent is Claude or Codex.
setup-computer-use-body = «{ $title }» solicita usar tu equipo. Hasta que termine este turno, { $agent } puede ver la pantalla, mover el puntero, hacer clic y escribir en tus aplicaciones.

# The overlay's line while Computer use runs. $agent is Claude or Codex, $title the Task's title.
setup-computer-use-overlay-line = { $agent } está usando tu equipo para «{ $title }»

# Under the consent prompt. $kill_switch names the keys that stop it.
setup-computer-use-bar-note = Mientras dure el uso del equipo, verás una barra en la parte superior de la pantalla. Para detenerlo, usa el botón «Detener» o { $kill_switch }.

# Button on the consent prompt.
setup-computer-use-deny = Denegar

# Button on the consent prompt.
setup-computer-use-allow = Permitir durante este turno

# Hint on the overlay. $kill_switch names the keys that stop it.
setup-computer-use-overlay-hint = Para detener el uso del equipo, usa «Detener» o { $kill_switch }.

# Button on the overlay that stops Computer use. Keep it short.
setup-computer-use-stop = Detener
