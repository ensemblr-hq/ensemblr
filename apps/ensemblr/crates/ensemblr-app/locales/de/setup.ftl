## Setup: each check's name, its pill and problem, its fix buttons, the footer's rollup, and the wizard's two project dialogs (Clone GitHub repo, Create Project).

# A setup check's name, in Setup, Diagnostics and the wizard.
# Same as English.
setup-name-config = config.json
setup-name-store = Speicher von Ensemblr
setup-name-root = Stammordner
setup-name-shell = Login-Shell
setup-name-keyring = Schlüsselbund
# Same as English.
setup-name-git = Git
# Same as English.
setup-name-forge-installed = { $forge ->
    [gitlab] GitLab CLI
   *[other] GitHub CLI
}
setup-name-forge-signed-in = { $forge ->
    [gitlab] GitLab-Anmeldung
   *[other] GitHub-Anmeldung
}
# Same as English.
setup-name-linear = Linear

# The name of Ensemblr's built-in test agent, shown where a Harness is named.
setup-harness-fake = Testagent

# A check's state, as its pill says it. Keep each pill short.
setup-state-pending = Nicht geprüft
setup-state-running = Prüft
setup-state-passed = Bereit
setup-state-failed = Behebung nötig

# A check's problem in a pill's few words, the same in Setup, Diagnostics and the wizard. Keep each short.
setup-word-config-unparseable = Nicht lesbar
setup-word-root = Unbrauchbar
setup-word-root-shared = Ordner belegt
setup-word-shell-fallback = Standard-PATH
setup-word-low-disk = Wenig Platz
setup-word-keyring-unavailable = Antwortet nicht
setup-word-keyring-fallback = In einer Datei
setup-word-not-installed = Nicht installiert
setup-word-git-old = Zu alt für Worktrees
setup-word-too-old = Zu alt
setup-word-not-signed-in = Nicht angemeldet
setup-word-not-connected = Nicht verbunden
setup-word-linear-reconnect = Neuanmeldung nötig
setup-word-timed-out = Antwortete nicht
setup-word-exited = Fehlgeschlagen

# A Harness check's problem in a pill's few words. Keep each short.
setup-word-harness-not-executable = Nicht ausführbar
setup-word-harness-version-unreadable = Version unbekannt
setup-word-harness-no-models = Keine Modelle

# A Harness that runs on a version older than any Ensemblr was tested with: muted, the same words in Setup, Diagnostics and Settings › Harnesses.
setup-untested = Funktioniert · ungetestete Version

# The tooltip of the small mark beside a Harness whose version is newer than any Ensemblr was tested with. Reassuring: the Harness is Ready.
setup-newer = Diese Version ist neuer als die mit Ensemblr getesteten. Sie sollte normal funktionieren, aber Ensemblr unterstützt einige neue Funktionen möglicherweise nicht vollständig.

# A Harness that answered but whose models couldn't be read, under its name in Setup and on the onboarding card.
setup-models-unreadable = Er antwortete, aber Ensemblr konnte seine Modelle nicht lesen.
# The pill of that Harness: quiet, as the footer says it. Keep it short.
setup-models-unreadable-state = Modelle unlesbar
# What Check again does for it, the line after that sentence.
setup-models-unreadable-next = „Erneut prüfen“ fragt ihn noch einmal nach seinen Modellen.

# The line over a sign-in command for a Workspace on another Environment, whose daemon this computer's Sign in can't reach. $environment is the Environment's name.
setup-run-on = Führen Sie dies auf { $environment } aus:

# What a check that passed found, when it says nothing else.
setup-passed-config = Ohne Probleme gelesen.
setup-passed-store = Offen.
setup-passed-root = Ensemblr kann hier Klone und Workspaces ablegen.
setup-passed-shell = Alle Agenten erhalten den PATH Ihrer Login-Shell.
setup-passed-keyring = Secrets liegen im Systemschlüsselbund.
setup-passed-installed = Installiert.
# $forge is the forge the CLI is for: github, gitlab or other.
setup-passed-forge-signed-in = { $forge ->
    [gitlab] Bei GitLab angemeldet.
   *[other] Bei github.com angemeldet.
}
setup-passed-harness = Installiert und angemeldet.
setup-passed-linear = Verbunden.

# What a pending check waits for.
setup-pending-later = Kommt in einer späteren Version.
setup-pending-not-checked = Noch nicht geprüft.

# What a check that warns or fails found. $line and $column say where config.json stopped reading.
setup-problem-config-unparseable = config.json ist ab Zeile { $line }, Spalte { $column } nicht lesbar. Ensemblr nutzt die letzte gültige Kopie, bis der Fehler behoben ist.
# $dirs names the managed folders, such as "repos/ and workspaces/"; $count is how many there are.
setup-problem-root-shared = { $dirs } { $count ->
    [one] enthält
   *[other] enthalten
} bereits Inhalte: Eine andere Kopie von Ensemblr nutzt diesen Ordner womöglich.
setup-problem-shell-fallback = Der PATH Ihrer Login-Shell war nicht lesbar, daher bekommen Agenten den eigenen von Ensemblr.
# $free is a size such as "1.5 GB".
setup-problem-low-disk = Nur { $free } frei, wo Ensemblr seinen Speicher ablegt.
setup-problem-keyring-unavailable = Der Systemschlüsselbund antwortet nicht.
setup-problem-keyring-fallback = Secrets liegen in der eigenen Datei von Ensemblr, wie von Ihnen gewählt.
# $version is the installed Git version; $major and $minor the oldest one that works.
setup-problem-git-old = Git { $version } ist älter als { $major }.{ $minor }, daher kann ein Unter-Worktree nicht zurückgeführt werden.
setup-problem-git-missing = Git ist nicht installiert. Ensemblr braucht es für Workspaces.
# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-missing = { $forge ->
    [gitlab] Die GitLab-CLI glab ist nicht installiert. Ohne sie funktionieren keine Merge-Requests.
   *[other] Die GitHub-CLI gh ist nicht installiert. Ohne sie funktionieren keine Pull Requests.
}
# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-signed-out = { $forge ->
    [gitlab] Die GitLab-CLI ist nicht angemeldet. Merge-Requests funktionieren erst danach.
   *[other] Die GitHub CLI ist nicht angemeldet. Pull Requests funktionieren erst danach.
}
# $hosts lists the GitLab hosts a Project needs glab to be signed in to, such as "gitlab.com, git.acme.dev".
setup-problem-glab-signed-out-hosts = Die GitLab-CLI ist bei { $hosts } nicht angemeldet. Merge-Requests dort funktionieren erst danach.
# $minimum is the oldest glab version that works, such as 1.122.0.
setup-problem-glab-old = glab ist älter als { $minimum }, die erste Version, mit der Ensemblr lesen kann, wer angemeldet ist. Aktualisieren Sie es mit Homebrew oder über die Installationsseite von GitLab.
setup-problem-linear-not-connected = Kein Linear-Konto verbunden.
setup-problem-linear-reconnect = { $count ->
    [one] { $count } Linear-Konto muss sich neu verbinden.
   *[other] { $count } Linear-Konten müssen sich neu verbinden.
}
setup-problem-timed-out = Keine Antwort innerhalb von 10 Sekunden.
# $status is the exit status of the check's command.
setup-problem-exited = Der Befehl der Prüfung ist mit Status { $status } fehlgeschlagen.
setup-problem-exited-unknown = Die Prüfung konnte nicht laufen.

# A Harness check's problem, as a sentence.
setup-harness-problem-not-installed = Nicht installiert.
# $path is where Ensemblr looked for the program.
setup-harness-problem-not-executable = { $path } lässt sich nicht ausführen.
setup-harness-problem-version-unreadable = Er lief, nannte aber keine Version.
setup-harness-problem-not-signed-in = Nicht angemeldet.
setup-harness-problem-no-models = Er bietet kein Modell, das Ensemblr ausführen darf.
setup-harness-problem-probe-timed-out = Er antwortete nicht rechtzeitig.
setup-harness-problem-untested = Version { $version } wurde noch nicht mit Ensemblr getestet.

# A Harness older than Ensemblr can run, under its name. version: the oldest that works.
setup-harness-problem-too-old = Ensemblr braucht Version { $version } oder neuer.

# The managed folders, named, when there are none.
setup-managed-none = Der Ordner
# The managed folders, named, when there are two or more. $rest is the earlier names joined by commas, $last the final name.
setup-managed-list = { $rest } und { $last }

# A fix's button: runs a command the user copies. Keep it short.
setup-fix-run-in-terminal = Im Terminal ausführen
# Says where a sign-in's terminal opened. $workspace is the Workspace's name.
setup-fix-terminal-started = Öffnen Sie das Dock in „{ $workspace }“, um die Anmeldung abzuschließen.
# A fix's button: opens a page of instructions. Keep it short.
setup-fix-open-instructions = Anleitung öffnen
# A fix's button; $pane is a Settings pane's name. Keep it short.
setup-fix-open-pane = { $pane } öffnen
# A fix's button: opens config.json in the editor. Keep it short.
setup-fix-open-config = config.json öffnen
# A fix's button: picks a program from disk. Keep it short.
setup-fix-choose-program = Programm wählen
# A fix's button: picks another root folder. Keep it short.
setup-fix-choose-root = Anderen Ordner wählen

# The toast after a fix's command was copied.
setup-copied = Kopiert. Führen Sie ihn im Terminal aus und prüfen Sie dann erneut.
# Runs one check again. Keep it short.
setup-retry = Erneut prüfen
# Diagnostics' one button that runs every check again. Keep it short.
setup-check-all = Alle erneut prüfen
# Under a command a fix offers.
setup-run-then-check = Führen Sie dies im Terminal aus und wählen Sie dann „Erneut prüfen“:

# A fact under a check: a version. $version is the version number.
# Same as English.
setup-fact-version = Version { $version }
# A fact under a check: the account a tool is signed in as.
setup-fact-account = Angemeldet als { $account }
# One GitLab account in a signed-in row. $user is the login, $host the host such as gitlab.com.
setup-fact-host-account = { $user } auf { $host }
# A GitLab host glab is signed in to when it didn't say the user. $host is the host.
setup-fact-host = { $host }
# A GitLab host whose token comes from the environment. $host is the host, $variable the variable's name, such as GITLAB_TOKEN.
setup-fact-host-environment = { $host }, aus { $variable }
# The same with the login. $user is the login.
setup-fact-host-account-environment = { $user } auf { $host }, aus { $variable }

# A size in bytes; $value is a whole number.
setup-bytes-plain = { $value } Bytes
# A size in a larger unit; $value is a number such as 15 or 1.5, $unit is KB, MB, GB or TB.
# Same as English.
setup-bytes-unit = { $value } { $unit }

# The footer popover's setup line while checks run.
setup-summary-checking = Einrichtung wird geprüft…
# The footer popover's setup line when everything is fine.
setup-summary-ready = Eingerichtet und bereit
# The footer popover's setup line when something deserves a look.
setup-summary-looking = { $count ->
    [one] Bereit. { $count } Hinweis
   *[other] Bereit. { $count } Hinweise
}
# The footer popover's setup line when no agent works.
setup-summary-not-ready = Noch kein Agent bereit

# The popover's heading over the checks.
setup-heading = Einrichtung
# Opens Settings → Diagnostics.
setup-open-diagnostics = Diagnose öffnen
# Opens Settings.
setup-settings = Einstellungen

# The toast after the diagnostics bundle was copied. $path is where it was saved.
setup-bundle-copied = Diagnosepaket kopiert. Gespeichert unter { $path }.
# Shows the saved bundle in its folder.
setup-show-in-folder = Im Ordner zeigen

## The wizard's project dialogs (phase 15 §1.6).

# Its Location row.
setup-location = Speicherort
# Where a clone or a new project goes when no folder was chosen and the root isn't known yet.
setup-default-folder = Repo-Ordner von Ensemblr
# Picks another folder. Keep it short.
setup-browse = Durchsuchen
# The clone dialog's confirm button. Keep it short.
setup-clone = Repo klonen
# Its confirm button while the clone runs. Keep it short.
setup-cloning = Klont…
# The clone dialog closed while its clone runs.
setup-clone-goes-on = Klont noch. Der erste Workspace öffnet sich, sobald der Klon fertig ist.
# Create project closed while the Project is made.
setup-create-goes-on = Das Projekt wird noch erstellt. Der erste Workspace öffnet sich, sobald es bereit ist.
# Recent repos while the daemon is away.
setup-recent-offline = Ihre Repositories erscheinen hier, sobald Ensemblr wieder verbunden ist.
# The row that clones what was typed. $repository is the text typed.
setup-clone-typed = { $repository } klonen
# The pill of a private repository. Keep it short.
setup-private = Privat

# Quick start's title.
setup-quick-start-title = Projekt erstellen
# Quick start's one line.
setup-quick-start-note = Einen lokalen Ordner anlegen und ein neues Git-Repository initialisieren.
# Its name field's label.
setup-name = Projektname
# The name field's placeholder.
setup-name-placeholder = mein-neues-projekt
# Its parent folder row.
setup-parent = Übergeordneter Ordner
# The Environment picker's tooltip in the flows that add a Project.
setup-environment-tip = Computer wählen, auf dem das Projekt liegt
# Quick start's line when asking `gh` for the owners failed. $why is the reason `gh` gave.
setup-kept-local = Bleibt auf diesem Computer: { $why }
# Its confirm button. Keep it short.
setup-create = Erstellen
# The Create button while the repository is made. Keep it short.
setup-creating = Erstellt…
# Why an organization can't take a new repository: no access. Keep it short.
setup-blocked-no-access = Kein Zugriff
# Why an organization can't take a new repository: only owners may. Keep it short.
setup-blocked-owners-only = Nur Eigentümer
# A GitHub account the user owns, among the owners. $login is the account.
setup-owner-you = { $login } (Sie)

# A fact under a forge CLI's check: its git protocol, https or ssh. $protocol is it in capitals.
setup-fact-git-protocol = Git-Protokoll { $protocol }

# Same as English.
setup-name-kaneo = Kaneo
setup-passed-kaneo = Verbunden
setup-word-kaneo-reconnect = Erneute Verbindung erforderlich
setup-word-kaneo-spec-refused = Spezifikation abgelehnt
setup-word-kaneo-unreachable = Nicht erreichbar
setup-word-kaneo-key-ambiguous = Schlüssel mehrdeutig
setup-problem-kaneo-not-connected = Kaneo ist optional. Konto unter Einstellungen › Integrationen verbinden.
setup-problem-kaneo-reconnect = Kaneo-Konto unter Einstellungen › Integrationen erneut verbinden.
setup-problem-kaneo-spec-refused = Dieser Kaneo-Instanz fehlen API-Operationen. Unterstützt seit v2.29.3.
setup-problem-kaneo-unreachable = Kaneo ist nicht erreichbar. Adresse prüfen und erneut versuchen.
setup-problem-kaneo-key-ambiguous = Mehrere Kaneo-Projekte haben den Schlüssel { $key }. Wählen Sie das gemeinte unter Einstellungen › { settings-rows-repository } › { settings-pane-issues }.
