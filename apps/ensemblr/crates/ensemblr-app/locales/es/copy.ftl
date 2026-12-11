## Copying settings and sign-ins between Environments, and Open in over SSH.

# Title of the "Copy settings to…" dialog.
copy-settings-title = Copiar configuración
# What copying settings does. $from is the computer the settings come from.
copy-settings-body = Tu configuración de { $from } se guarda en el equipo que elijas. Los ajustes de ese equipo que no hayas definido aquí se conservan.
# The destination picker's label.
copy-copy-to = Copiar a
# Shown while the plan of what to copy loads.
copy-planning = Contando ajustes…
# What would be written. $count is the number of settings, $to the destination computer.
copy-will-write = { $count ->
    [0] No hay nada que copiar. No has definido ajustes que puedan copiarse a { $to }.
    [one] Se copiará { $count } ajuste a { $to }.
   *[other] Se copiarán { $count } ajustes a { $to }.
}
# What stays behind. $shown is a comma-separated list of up to five setting keys, $more how many further keys are not listed.
copy-left-out = Se omitieron porque son exclusivos de un equipo: { $shown }{ $more ->
    [0] {""}
   *[other] {" "}y { $more } más
}.
# The dialog's confirm button once the count is known.
copy-settings-ok = { $count ->
    [one] Copiar { $count } ajuste
   *[other] Copiar { $count } ajustes
}
# The dialog's confirm button before the count is known.
copy-settings-ok-plain = Copiar configuración
# The confirm button while the copy runs.
copy-copying = Copiando…
# The toast after settings were copied. $count is the number of settings, $to the destination computer.
copy-settings-copied = { $count ->
    [one] Se copió { $count } ajuste a { $to }.
   *[other] Se copiaron { $count } ajustes a { $to }.
}
# The cancel button.
copy-cancel = Cancelar
# Shown when the plan of settings to copy couldn't be read.
copy-plan-failed = No se pudo leer la configuración para copiarla.

# Title of the "Copy sign-in to…" dialog.
copy-sign-in-title = Copiar credenciales
# What copying a sign-in does. $from is the computer the sign-in comes from.
copy-sign-in-body = Elige las credenciales de { $from } y el equipo que las recibirá.
# The sign-in picker's label.
copy-what = Credenciales
# Note under the GitHub row.
copy-github-note = Copia el token que gh muestra para github.com. Puede ser un GH_TOKEN definido para Ensemblr en ese equipo. El token nunca se guarda en este equipo.
# Note under the GitLab row.
copy-gitlab-note = Copia el token que glab usa para el host de abajo, que puede ser un GITLAB_TOKEN definido para Ensemblr allí. Nunca se guarda en este ordenador.
# Second note under the GitLab row: browser sign-ins give the other computer no refresh token.
copy-gitlab-oauth-note = Si glab inició sesión a través del navegador, ese token caduca en unas horas en el otro ordenador, que no recibe ningún token de renovación. Inicia sesión allí con glab auth login para conservarlo.
# Third note under the GitLab row: a variable on the other computer wins over the copied token.
copy-gitlab-environment-note = Un GITLAB_TOKEN en el entorno del otro ordenador tiene prioridad sobre el token copiado.
# The GitLab host field's label. The field starts as gitlab.com.
copy-gitlab-host = Host de GitLab
# Shown under the GitLab host field when it holds no host.
copy-gitlab-host-missing = Escribe un host de GitLab, como gitlab.com.
# The GitLab sign-in's name in the toast. $host is the host.
# Same as English.
copy-gitlab-named = GitLab ({ $host })
# Note under the Linear row.
copy-linear-note = Linear inicia sesión por separado en cada equipo. El navegador se abre aquí y el otro equipo recibe su propio acceso. Nunca se copian tokens.
# An Infisical row. $label names the Infisical sign-in.
# Same as English.
copy-infisical = Infisical: { $label }
# Note under an Infisical row.
copy-infisical-note = Copia el ID y el secreto de cliente de la identidad de equipo. El secreto solo pasa una vez por esta aplicación y nunca se guarda aquí.
# Warning shown when the destination keeps secrets in a file. $to is the destination computer.
copy-file-store = { $to } guarda los secretos en un archivo porque no tiene llavero. Cualquiera que pueda leer los archivos del usuario puede leer estas credenciales.
# The sign-in dialog's confirm button.
copy-sign-in-ok = Copiar credenciales
# The toast after a sign-in was copied. $what names the sign-in, $to the destination computer.
copy-sign-in-copied = Se copiaron las credenciales de { $what } a { $to }.
# The toast after Linear's own sign-in finished on the other computer. $to is that computer.
copy-linear-connected = Linear está conectado en { $to }.
# Shown while the user finishes signing in in their browser.
copy-waiting-browser = Esperando a que termines en el navegador…
# Shown when there is no sign-in to copy.
copy-no-sign-ins = No hay nada que copiar.

# The Open in menu's note for a Workspace on another computer.
copy-remote-note = Se abre por SSH con tu configuración de SSH.
