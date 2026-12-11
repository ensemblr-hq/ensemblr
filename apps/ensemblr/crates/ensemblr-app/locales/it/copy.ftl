## Copying settings and sign-ins between Environments, and Open in over SSH.

# Title of the "Copy settings to…" dialog.
copy-settings-title = Copia impostazioni
# What copying settings does. $from is the computer the settings come from.
copy-settings-body = Le impostazioni che hai configurato su { $from } verranno scritte sul computer che scegli. Le altre impostazioni del computer di destinazione resteranno invariate.
# The destination picker's label.
copy-copy-to = Copia su
# Shown while the plan of what to copy loads.
copy-planning = Conteggio impostazioni…
# What would be written. $count is the number of settings, $to the destination computer.
copy-will-write = { $count ->
    [0] Non hai configurato impostazioni che puoi copiare su { $to }.
    [one] Verrà scritta { $count } impostazione su { $to }.
   *[other] Verranno scritte { $count } impostazioni su { $to }.
}
# What stays behind. $shown is a comma-separated list of up to five setting keys, $more how many further keys are not listed.
copy-left-out = Escluse perché legate a un solo computer: { $shown }{ $more ->
    [0] {""}
   *[other] {" "}e altre { $more }
}.
# The dialog's confirm button once the count is known.
copy-settings-ok = { $count ->
    [one] Copia { $count } impostazione
   *[other] Copia { $count } impostazioni
}
# The dialog's confirm button before the count is known.
copy-settings-ok-plain = Copia impostazioni
# The confirm button while the copy runs.
copy-copying = Copia in corso…
# The toast after settings were copied. $count is the number of settings, $to the destination computer.
copy-settings-copied = { $count ->
    [one] Copiata { $count } impostazione su { $to }.
   *[other] Copiate { $count } impostazioni su { $to }.
}
# The cancel button.
copy-cancel = Annulla
# Shown when the plan of settings to copy couldn't be read.
copy-plan-failed = Impossibile leggere le impostazioni da copiare.

# Title of the "Copy sign-in to…" dialog.
copy-sign-in-title = Copia accesso
# What copying a sign-in does. $from is the computer the sign-in comes from.
copy-sign-in-body = Scegli un accesso su { $from } e il computer a cui trasferirlo.
# The sign-in picker's label.
copy-what = Accesso
# Note under the GitHub row.
copy-github-note = Copia il token che gh restituisce per github.com. Può essere un GH_TOKEN impostato lì per Ensemblr. Su questo computer non viene mai salvato.
# Note under the GitLab row.
copy-gitlab-note = Copia il token che glab usa per l’host qui sotto, che può essere un GITLAB_TOKEN impostato lì per Ensemblr. Non viene mai salvato su questo computer.
# Second note under the GitLab row: browser sign-ins give the other computer no refresh token.
copy-gitlab-oauth-note = Se glab ha effettuato l’accesso tramite il browser, quel token scade entro poche ore sull’altro computer, che non riceve alcun token di aggiornamento. Accedi lì con glab auth login per mantenerlo.
# Third note under the GitLab row: a variable on the other computer wins over the copied token.
copy-gitlab-environment-note = Un GITLAB_TOKEN nell’ambiente dell’altro computer ha la precedenza sul token copiato.
# The GitLab host field's label. The field starts as gitlab.com.
copy-gitlab-host = Host GitLab
# Shown under the GitLab host field when it holds no host.
copy-gitlab-host-missing = Inserisci un host GitLab, ad esempio gitlab.com.
# The GitLab sign-in's name in the toast. $host is the host.
# Same as English.
copy-gitlab-named = GitLab ({ $host })
# Note under the Linear row.
copy-linear-note = Linear richiede un accesso distinto per ogni computer. Il browser si apre qui e l’altro computer ottiene un accesso proprio. I token non vengono mai copiati.
# An Infisical row. $label names the Infisical sign-in.
# Same as English.
copy-infisical = Infisical: { $label }
# Note under an Infisical row.
copy-infisical-note = Copia l’ID client e il segreto dell’identità della macchina. Il segreto attraversa l’app una sola volta e qui non viene salvato.
# Warning shown when the destination keeps secrets in a file. $to is the destination computer.
copy-file-store = { $to } conserva i segreti in un file perché non ha un portachiavi. Chiunque possa leggere i file dell’utente può leggere questi dati di accesso.
# The sign-in dialog's confirm button.
copy-sign-in-ok = Copia accesso
# The toast after a sign-in was copied. $what names the sign-in, $to the destination computer.
copy-sign-in-copied = Accesso a { $what } copiato su { $to }.
# The toast after Linear's own sign-in finished on the other computer. $to is that computer.
copy-linear-connected = Linear è connesso su { $to }.
# Shown while the user finishes signing in in their browser.
copy-waiting-browser = Attendo che tu finisca nel browser…
# Shown when there is no sign-in to copy.
copy-no-sign-ins = Niente da copiare.

# The Open in menu's note for a Workspace on another computer.
copy-remote-note = Si apre via SSH con la tua configurazione.
