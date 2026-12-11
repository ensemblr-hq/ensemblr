## Copying settings and sign-ins between Environments, and Open in over SSH.

# Title of the "Copy settings to…" dialog.
copy-settings-title = Einstellungen kopieren
# What copying settings does. $from is the computer the settings come from.
copy-settings-body = Die Einstellungen von { $from } werden auf den gewählten Rechner kopiert. Einstellungen, die Sie hier nicht festgelegt haben, bleiben dort unverändert.
# The destination picker's label.
copy-copy-to = Kopieren nach
# Shown while the plan of what to copy loads.
copy-planning = Einstellungen werden gezählt…
# What would be written. $count is the number of settings, $to the destination computer.
copy-will-write = { $count ->
    [0] Keine Einstellungen zum Kopieren nach { $to }.
    [one] { $count } Einstellung wird auf { $to } geschrieben.
   *[other] { $count } Einstellungen werden auf { $to } geschrieben.
}
# What stays behind. $shown is a comma-separated list of up to five setting keys, $more how many further keys are not listed.
copy-left-out = Diese Einstellungen gelten nur für einen Rechner und werden ausgelassen: { $shown }{ $more ->
    [0] {""}
   *[other] {" "}und { $more } weitere
}.
# The dialog's confirm button once the count is known.
copy-settings-ok = { $count ->
    [one] { $count } Einstellung kopieren
   *[other] { $count } Einstellungen kopieren
}
# The dialog's confirm button before the count is known.
copy-settings-ok-plain = Einstellungen kopieren
# The confirm button while the copy runs.
copy-copying = Kopiert…
# The toast after settings were copied. $count is the number of settings, $to the destination computer.
copy-settings-copied = { $count ->
    [one] { $count } Einstellung nach { $to } kopiert.
   *[other] { $count } Einstellungen nach { $to } kopiert.
}
# The cancel button.
copy-cancel = Abbrechen
# Shown when the plan of settings to copy couldn't be read.
copy-plan-failed = Die zu kopierenden Einstellungen konnten nicht gelesen werden.

# Title of the "Copy sign-in to…" dialog.
copy-sign-in-title = Anmeldung kopieren
# What copying a sign-in does. $from is the computer the sign-in comes from.
copy-sign-in-body = Wählen Sie eine Anmeldung auf { $from } und den Zielrechner.
# The sign-in picker's label.
copy-what = Anmeldung
# Note under the GitHub row.
copy-github-note = Kopiert das Token, das gh für github.com ausgibt. Das kann ein dort für Ensemblr gesetztes GH_TOKEN sein. Auf diesem Rechner wird das Token nie gespeichert.
# Note under the GitLab row.
copy-gitlab-note = Kopiert das Token, das glab für den unten genannten Host verwendet. Das kann ein dort für Ensemblr gesetztes GITLAB_TOKEN sein. Auf diesem Rechner wird das Token nie gespeichert.
# Second note under the GitLab row: browser sign-ins give the other computer no refresh token.
copy-gitlab-oauth-note = Hat sich glab über den Browser angemeldet, läuft dieses Token auf dem anderen Rechner innerhalb von Stunden ab, weil es dort kein Refresh-Token erhält. Melden Sie sich dort mit glab auth login an, um es zu behalten.
# Third note under the GitLab row: a variable on the other computer wins over the copied token.
copy-gitlab-environment-note = Ein GITLAB_TOKEN in der Umgebung des anderen Rechners hat Vorrang vor dem kopierten Token.
# The GitLab host field's label. The field starts as gitlab.com.
copy-gitlab-host = GitLab-Host
# Shown under the GitLab host field when it holds no host.
copy-gitlab-host-missing = Geben Sie einen GitLab-Host ein, etwa gitlab.com.
# The GitLab sign-in's name in the toast. $host is the host.
# Same as English.
copy-gitlab-named = GitLab ({ $host })
# Note under the Linear row.
copy-linear-note = Linear meldet jeden Rechner einzeln an. Der Browser öffnet sich hier, der andere Rechner erhält seinen eigenen Zugang. Tokens werden nie kopiert.
# An Infisical row. $label names the Infisical sign-in.
# Same as English.
copy-infisical = Infisical: { $label }
# Note under an Infisical row.
copy-infisical-note = Kopiert die Client-ID und das Secret der Machine Identity. Das Secret wird einmal über diese App übertragen und hier nie gespeichert.
# Warning shown when the destination keeps secrets in a file. $to is the destination computer.
copy-file-store = { $to } hat keinen Schlüsselbund und speichert Secrets in einer Datei. Wer die Dateien dieses Benutzers lesen kann, kann auch die Anmeldedaten lesen.
# The sign-in dialog's confirm button.
copy-sign-in-ok = Anmeldung kopieren
# The toast after a sign-in was copied. $what names the sign-in, $to the destination computer.
copy-sign-in-copied = Anmeldung für { $what } nach { $to } kopiert.
# The toast after Linear's own sign-in finished on the other computer. $to is that computer.
copy-linear-connected = Linear ist auf { $to } verbunden.
# Shown while the user finishes signing in in their browser.
copy-waiting-browser = Wartet auf den Abschluss der Anmeldung im Browser…
# Shown when there is no sign-in to copy.
copy-no-sign-ins = Nichts zu kopieren.

# The Open in menu's note for a Workspace on another computer.
copy-remote-note = Öffnet per SSH mit Ihrer eigenen SSH-Konfiguration.
