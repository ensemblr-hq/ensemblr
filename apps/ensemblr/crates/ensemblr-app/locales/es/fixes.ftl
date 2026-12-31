## Install and Sign-in fixes: their buttons, the line under them, what a run in progress says and how a failure reads.

# The main button of an Install. Keep it short.
fixes-install = Instalar

# The main button of an install, when the program is there but too old.
fixes-update = Actualizar
# The main button of a Sign-in. Keep it short.
fixes-sign-in = Iniciar sesión
# The main button of a Sign-in the user already has. Keep it short.
fixes-sign-in-again = Volver a iniciar sesión
# The button of Claude Code's second way to sign in: an Anthropic Console account.
fixes-use-console = Usar una cuenta de Console
# Ends a run. Keep it short.
fixes-stop = Detener
# Starts a failed run again. Keep it short.
fixes-try-again = Reintentar
# Clears a failed run. Keep it short.
fixes-dismiss = Descartar
# Opens the page the code goes to. Keep it short.
fixes-open-page = Abrir página
# Under a failure's last lines; a command in a terminal follows.
fixes-run-yourself = También puedes ejecutarlo en una terminal:
# Over a code to type on a page; the code follows.
fixes-code-head = Escribe este código en la página:
# The empty output of a run that printed nothing yet.
fixes-no-output = Aún no hay salida.
# The account a Harness is signed in as. $account is its name.
fixes-signed-in-as = Sesión iniciada como { $account }

# The button of a way that isn't the first. $from names the package manager or the place the daemon uses.
fixes-use-from = Usar { $from }

# What a run says while it goes on: Git's installer is open in a window.
fixes-working-git-installer = Esperando al instalador de macOS. Completa la instalación en la ventana que se abrió.
# What an install run says while it goes on.
fixes-working-installing = Instalando…
# What an update of a program that is too old says while it goes on.
fixes-working-updating = Actualizando…
# What a sign-in run says before the browser opens.
fixes-working-starting-sign-in = Iniciando sesión…
# What a sign-in run says while it waits for the browser.
fixes-working-finish-signing-in = Completa el inicio de sesión en el navegador.
# The same, for a named program. $name is the Harness's name or GitHub.
fixes-working-finish-signing-in-to = Completa el inicio de sesión en { $name } desde el navegador.

# The line under a way's buttons: Git's install opens Apple's installer.
fixes-says-install-git = Abre el instalador de Apple para las herramientas de línea de comandos
# The line under a way's buttons: a forge's CLI through Homebrew. $forge is the forge: github, gitlab or other.
fixes-says-install-forge-homebrew = { $forge ->
    [gitlab] Ejecuta la fórmula glab de Homebrew
   *[other] Ejecuta la fórmula gh de Homebrew
}
# The line under a way's buttons: a forge's CLI from its releases. $forge is the forge: github, gitlab or other.
fixes-says-install-forge = { $forge ->
    [gitlab] Descarga glab desde las versiones publicadas en GitLab y verifica su firma
   *[other] Descarga gh desde las versiones publicadas en GitHub y verifica su firma
}
# The line under a way's buttons: a Harness through Homebrew. $cask is the cask's name.
fixes-says-install-harness-homebrew = Ejecuta el cask { $cask } de Homebrew
# The line under a way's buttons: Codex's own installer.
fixes-says-install-codex = Ejecuta el instalador de OpenAI desde chatgpt.com
# What Install does for Muse Code: whose installer it runs, and from where.
fixes-says-install-muse = Ejecuta el instalador de Meta desde dev.meta.ai
# The line under a way's buttons: Claude Code's own installer.
fixes-says-install-claude-code = Ejecuta el instalador de Anthropic desde claude.ai
# The line under a way's buttons: another Harness's own installer. $harness is its name.
fixes-says-install-harness = Ejecuta el instalador de { $harness }
# The line under a way's buttons: a forge's CLI sign-in. $forge is the forge: github, gitlab or other.
fixes-says-sign-in-forge = { $forge ->
    [gitlab] Abre el inicio de sesión de la CLI de GitLab en el navegador
   *[other] Abre el inicio de sesión de la CLI de GitHub en el navegador
}
# The line under a way's buttons: Claude Code's Console sign-in.
fixes-says-sign-in-console = Usa una cuenta de Anthropic Console en lugar de una suscripción
# The line under a way's buttons: a Harness's sign-in. $harness is its name.
fixes-says-sign-in-harness = Abre el inicio de sesión de { $harness } en el navegador
# What Sign in does for Muse Code: a code shows here, and the user enters it on Meta's page.
fixes-says-sign-in-muse = Muestra un código que debes escribir en la página de Meta
# The line over one GitLab host's sign-in command in Setup. $host is the host, such as gitlab.com.
fixes-sign-in-host = Iniciar sesión en { $host }
# The tooltip of Run in a terminal on a GitLab host's sign-in: glab asks how to sign in there, so Ensemblr never sees the token.
fixes-says-sign-in-terminal = Abre una terminal con el inicio de sesión de glab ya escrito. Allí eliges el navegador, un código o un token.
# Under a GitLab sign-in command while no Workspace is open to run it in.
fixes-terminal-needs-workspace = Copia el comando y ejecútalo en tu propia terminal, o abre un espacio de trabajo de este ordenador para ejecutarlo aquí.
