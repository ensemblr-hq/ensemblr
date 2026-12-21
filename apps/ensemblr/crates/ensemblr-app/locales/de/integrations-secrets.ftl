## The keyring's, Machine Identities' and Secret rows' words.

# The Secrets pane's line while the computer that holds its Project isn't connected, so nothing it asks can be read or saved.
integrations-secrets-not-connected = Der Computer mit diesem Projekt ist nicht verbunden, daher lassen sich seine Secrets weder lesen noch speichern.
# Why one Machine Identity's projects are missing from a merged picker. Case: auth-failed.
integrations-secrets-narrowed-auth-failed = Infisical-Projekte für { $label } ließen sich nicht auflisten: Seine Client-Zugangsdaten wurden abgelehnt.
# Why one Machine Identity's projects are missing from a merged picker. Case: unreachable.
integrations-secrets-narrowed-unreachable = Infisical-Projekte für { $label } ließen sich nicht auflisten: Seine Instanz war nicht erreichbar.
# Why one Machine Identity's projects are missing from a merged picker. Case: keyring-unavailable.
integrations-secrets-narrowed-keyring-unavailable = Infisical-Projekte für { $label } ließen sich nicht auflisten: Der Schlüsselbund lieferte sein Client-Secret nicht.
# Why one Machine Identity's projects are missing from a merged picker. Case: secret-missing.
integrations-secrets-narrowed-secret-missing = Infisical-Projekte für { $label } ließen sich nicht auflisten: Sein Client-Secret fehlt im Schlüsselbund.
# What `failure` says. Case: keyring-unavailable.
integrations-secrets-failure-keyring-unavailable = Kein Schlüsselbund verfügbar. Wählen Sie den verschlüsselten Dateispeicher, bevor Sie ein Secret speichern.
# What `failure` says. Case: infisical-insecure-url.
integrations-secrets-failure-infisical-insecure-url = Nutzen Sie HTTPS für Infisical, außer bei einer Instanz auf diesem Computer.
# What `failure` says. Case: infisical-auth-failed.
integrations-secrets-failure-infisical-auth-failed = Infisical hat diese Client-ID und dieses Client-Secret abgelehnt.
# What `failure` says. Case: infisical-unreachable.
integrations-secrets-failure-infisical-unreachable = Infisical war nicht erreichbar.
# What `failure` says. Case: unknown-infisical-account.
integrations-secrets-failure-unknown-infisical-account = Diese Machine Identity gibt es auf diesem Computer nicht mehr.
# What `failure` says. Case: infisical-no-account.
integrations-secrets-failure-infisical-no-account = Keine Machine Identity erreicht die verknüpfte Infisical-Instanz.
# What `failure` says. Case: infisical-ambiguous-account.
integrations-secrets-failure-infisical-ambiguous-account = Wählen Sie, welche Machine Identity diese Secrets-Verknüpfung auflösen soll.
# What `failure` says. Case: invalid-env-name.
integrations-secrets-failure-invalid-env-name = Nutzen Sie einen Namen für Umgebungsvariablen wie API_KEY. Namen mit ENSEMBLR_ sind reserviert.
# What `notice` says. Case: infisical-fallback-used.
integrations-secrets-notice-infisical-fallback-used = Infisical antwortete nicht, daher nutzte dieser Start die zuletzt gelieferten Werte.
# What `notice` says. Case: infisical-unavailable.
integrations-secrets-notice-infisical-unavailable = Infisical antwortete nicht. Der Prozess startete ohne seine Variablen.
# What `notice` says. Case: infisical-no-account-for-link.
integrations-secrets-notice-infisical-no-account-for-link = Für diese Secrets-Verknüpfung gibt es auf diesem Computer keine passende Machine Identity.
# What `notice` says. Case: weak-secret-store-in-use.
integrations-secrets-notice-weak-secret-store-in-use = Secrets liegen in einer verschlüsselten Datei, deren Schlüssel daneben liegt. Das ist schwächer als der Systemschlüsselbund.
# A Secrets notice's fix, where a Workspace shows it.
integrations-secrets-open-secrets = Secrets-Einstellungen öffnen
# The tooltip of a Workspace's Secrets notice's ×.
integrations-secrets-hide-notice = In diesem Workspace bis zum Neustart von Ensemblr ausblenden
# The Project's link that no Machine Identity here can read.
integrations-secrets-no-identity = Keine Machine Identity auf diesem Computer kann diese Verknüpfung lesen, daher bekommen Starts keines ihrer Secrets.
# Keyring.
integrations-secrets-keyring = Secret-Speicher
# Keyring line.
integrations-secrets-keyring-line = Wo dieser Computer Zugangsdaten und Secrets aufbewahrt.
# The same inside a Fleet: it stands above the three account lists.
integrations-secrets-keyring-line-fleet = Wo dieser Computer Zugangsdaten und Secrets aufbewahrt. Konten bei Linear, Kaneo und Infisical werden mit jedem Rechner Ihrer Flotte geteilt.
# The store's row in its card: where they are kept now.
integrations-secrets-stored-in = Gespeichert in
# System keyring.
integrations-secrets-system-keyring = Systemschlüsselbund
# Weak file.
integrations-secrets-weak-file = Verschlüsselte Datei (schwächer)
# Memory.
integrations-secrets-memory = Nur Arbeitsspeicher
# Unavailable.
integrations-secrets-unavailable = Nicht verfügbar
# Accept weak.
integrations-secrets-accept-weak = Verschlüsselte Datei nutzen
# Confirm weak.
integrations-secrets-confirm-weak = Verschlüsselte Datei nutzen
# Weak question.
integrations-secrets-weak-question = Secrets in einer verschlüsselten Datei speichern?
# Weak warning.
integrations-secrets-weak-warning = Die Datei ist verschlüsselt, aber ihr Schlüssel liegt daneben. Wer beide Dateien lesen kann, kann die Secrets wiederherstellen.
# Identities.
# Same as English.
integrations-secrets-identities = Infisical
# Identities line.
integrations-secrets-identities-line = Jede Identity liest nur die Infisical-Projekte, für die sie freigegeben ist.
# Add identity.
integrations-secrets-add-identity = Machine Identity hinzufügen
# Recheck.
integrations-secrets-recheck = Erneut prüfen
# Remove.
integrations-secrets-remove = Entfernen
# Remove line.
integrations-secrets-remove-line = Darüber verknüpfte Projekte bekommen keine Secrets mehr, bis Sie sie wieder hinzufügen.
# The question before removing a Machine Identity.
integrations-secrets-remove-question = { $label } entfernen?
# Connected.
integrations-secrets-connected = Verbunden
# Auth failed.
integrations-secrets-auth-failed = Client-Zugangsdaten abgelehnt
# Unreachable.
integrations-secrets-unreachable = Instanz nicht erreichbar
# Keyring unavailable.
integrations-secrets-keyring-unavailable = Schlüsselbund nicht verfügbar, daher ließ sich das Client-Secret nicht lesen
# Secret missing.
integrations-secrets-secret-missing = Client-Secret fehlt: Fügen Sie die Machine Identity erneut hinzu
# Label.
# Same as English.
integrations-secrets-label = Name
# Site.
integrations-secrets-site = Instanz
# The hint under the instance field. $us and $eu are the two cloud addresses.
integrations-secrets-site-hint = USA: { $us } · EU: { $eu }
# Client id.
integrations-secrets-client-id = Client-ID
# Client secret.
integrations-secrets-client-secret = Client-Secret
# The fields' placeholders: an example where a label would only repeat.
integrations-secrets-label-placeholder = Zum Beispiel production
# Client id placeholder.
integrations-secrets-client-id-placeholder = Aus Universal Auth der Identity
# Add.
integrations-secrets-add = Hinzufügen
# Cancel.
integrations-secrets-cancel = Abbrechen
# Repo link.
integrations-secrets-repo-link = Secrets-Verknüpfung
# Repo link line.
integrations-secrets-repo-link-line = Eine Verknüpfung nennt ein Infisical-Projekt, eine Umgebung und einen Pfad. Werte werden erst beim Start eines Terminals oder Skripts aufgelöst.
# Secret rows.
integrations-secrets-secret-rows = Secret-Zeilen
# Secret rows line.
integrations-secrets-secret-rows-line = Werte sind nur schreibbar. Ensemblr zeigt Namen und Felder zum Ersetzen, nie gespeicherte Werte.
# Value.
integrations-secrets-value = Neuer Wert
# Delete.
integrations-secrets-delete = Löschen
# Delete line.
integrations-secrets-delete-line = Sein Wert wird von diesem Computer entfernt und lässt sich nicht wiederherstellen.
# The question before deleting a secret.
integrations-secrets-delete-question = { $name } löschen?
# No link.
integrations-secrets-no-link = Für dieses Repository ist keine Infisical-Verknüpfung gesetzt.
# Loading.
integrations-secrets-loading = Secrets werden gelesen…
# App scope.
# Same as English.
integrations-secrets-app-scope = App
# Repository scope.
# Same as English.
integrations-secrets-repository-scope = Repository
# Workspace scope.
# Same as English.
integrations-secrets-workspace-scope = Workspace
# Link project.
integrations-secrets-link-project = Projekt
# Link environment.
integrations-secrets-link-environment = Umgebung
# Link path.
integrations-secrets-link-path = Pfad
integrations-secrets-link-path-line = / liest den Stammordner der Umgebung.
# Save link.
integrations-secrets-save-link = Verknüpfung speichern
# Save detected line.
integrations-secrets-save-detected-line = Speichern schreibt diese Auswahl in .ensemblr/settings.toml.
# Detected.
integrations-secrets-detected = Aus .infisical.json erkannt
# Committed.
integrations-secrets-committed = In .ensemblr/settings.toml gespeichert
# Dismiss.
integrations-secrets-dismiss = Ausblenden
# Choose identity.
integrations-secrets-choose-identity = Identity wählen
# Workspace.
integrations-secrets-workspace = Über Workspace schreiben
# Site needs https.
integrations-secrets-site-needs-https = Die Adresse beginnt mit https://.
# Needs client id.
integrations-secrets-needs-client-id = Geben Sie die Client-ID der Identity ein.
# Needs secret.
integrations-secrets-needs-secret = Geben Sie das Client-Secret der Identity ein.
# More than one Machine Identity matches the instance.
integrations-secrets-ambiguous-identity = Mehr als eine Identity passt zu dieser Instanz.
# The heading over the names a Secret resolves to.
integrations-secrets-resolved-names = Aufgelöste Namen
# A stored Secret's line.
integrations-secrets-stored-here = Auf diesem Computer gespeichert. Der Wert bleibt verborgen.
# Under the new Secret's name.
integrations-secrets-name-replaces = Bei gleichem Namen wird der bisherige Wert ersetzt.
# Secrets with no Project chosen.
integrations-secrets-choose-project = Wählen Sie ein Projekt, um seine Secrets zu bearbeiten.
# A link whose Machine Identity is gone.
integrations-secrets-unknown-identity = Unbekannte Identity
# What a computer-wide Secret reaches.
integrations-secrets-scope-everywhere = Jedes Projekt und jeder Workspace auf diesem Computer.
# What a Project's Secret reaches.
integrations-secrets-scope-project = Jeder Workspace in diesem Projekt.
# What a Workspace's Secret reaches.
integrations-secrets-scope-workspace = Nur der gewählte Workspace.
# The empty list of machine identities.
integrations-secrets-no-identities = Noch keine Machine Identities
# The add row's name once an identity is listed.
integrations-secrets-another-identity = Weitere Machine Identity
# The add dialog's line: what a machine identity is for.
integrations-secrets-add-identity-line = Mit einer Machine Identity liest Ensemblr die Secrets Ihrer Projekte aus Infisical auf diesem Computer, wenn ein Terminal oder Skript startet.
# Under the client secret field.
integrations-secrets-secret-once = Es wird einmal gesendet und nie wieder angezeigt.

integrations-secrets-remove-line-fleet = Sie wird von jedem Rechner Ihrer Flotte entfernt. Darüber verknüpfte Projekte erhalten ihre Secrets erst wieder, wenn Sie sie erneut hinzufügen.

integrations-secrets-delete-line-fleet = Sein Wert wird von jedem Rechner Ihrer Flotte entfernt und lässt sich nicht wiederherstellen.

integrations-secrets-stored-shared = Mit Ihrer Flotte geteilt. Der Wert bleibt verborgen.

integrations-secrets-stored-only-here = Nur auf diesem Rechner. Der Wert bleibt verborgen.

integrations-secrets-only-here = Nur auf diesem Rechner

integrations-secrets-share-question = { $name } mit Ihrer Flotte teilen?

integrations-secrets-share-line = Ihre Flotte hat bereits einen Eintrag mit diesem Namen. Dieser Wert ersetzt ihn auf jedem Rechner.

integrations-secrets-share-ok = Teilen
