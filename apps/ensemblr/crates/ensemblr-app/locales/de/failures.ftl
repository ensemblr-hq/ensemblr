## What each daemon failure code says to the user, in a toast or beside the
## control that failed. One message per code.
# What a code a group doesn't expect says; it never shows while the codes are sorted right.
failures-any = Der Daemon von Ensemblr hat das abgelehnt.
# Toast: the connection to Ensemblr's own daemon dropped.
failures-lost-daemon = Die Verbindung zum Daemon ist unterbrochen. Ensemblr verbindet sich erneut. Versuchen Sie es gleich noch einmal.
# Toast: a request to another computer could not be routed. "Its entry in the sidebar" is that computer's row.
failures-unroutable = Ensemblr konnte diesen Computer nicht erreichen. Sein Eintrag in der Seitenleiste nennt den Grund.
# Toast: the running daemon's version differs from the app's.
failures-incompatible = Der laufende Daemon hat eine andere Version. Beenden Sie Ensemblr und stoppen Sie den Daemon, damit der passende startet.
# Toast: an agent's process started Ensemblr, which turns it away from the daemon's socket.
failures-agent-process = Ein Agent hat Ensemblr gestartet. Agenten erreichen Ensemblr über seine Steuerungswerkzeuge, nicht über seinen Socket.
# Toast: the daemon could not be started.
failures-daemon-start = Ensemblr konnte seinen Daemon nicht starten. Sein Protokoll nennt den Grund.
# Toast: the Harness refused a request.
failures-refused = Der Harness hat die Anfrage abgelehnt.
failures-command-unavailable = Der Harness hat { $command } von Ensemblr in dieser Session nicht geladen, daher wurde die Nachricht nicht gesendet.
# Toast: a background run's output was cleaned up.
failures-background-run-gone = Die Ausgabe dieses Laufs ist nicht mehr verfügbar.
# Toast: clearing a Goal needs the turn to stop first, and it did not in time.
failures-goal-clear-timed-out = Der unterbrochene Turn wurde nicht rechtzeitig fertig, um das Ziel zu entfernen.
# Toast: why a read of a file on another computer was refused.
failures-blob-not-found = Diese Datei gibt es nicht mehr.
failures-blob-outside-reach = Ensemblr kann diese Datei nicht öffnen.
failures-blob-changed = Diese Datei hat sich beim Lesen geändert. Versuchen Sie es erneut.
failures-blob-too-large = Diese Datei ist zu groß, um sie hier zu öffnen.
# Toast: why an upload to another computer was refused. $max is the limit in megabytes.
failures-upload-too-large = Diese Datei ist größer als die { $max } MB, die ein Anhang fassen kann.
failures-upload-unknown = Dieser Upload existiert nicht mehr. Hängen Sie die Datei erneut an.
failures-upload-garbled = Die Datei kam nicht unversehrt an. Hängen Sie sie erneut an.
failures-upload-disk = Der andere Computer konnte die Datei nicht speichern.
# Toast: why a folder on another computer couldn't be listed.
failures-folder-not-found = Diesen Ordner gibt es nicht.
failures-folder-not-a-folder = Das ist kein Ordner.
failures-folder-denied = Ensemblr kann diesen Ordner nicht lesen.
# Why the one-time move from Ensemblr 0.2 was refused.
failures-cutover-wrong-channel = Das geht nur mit einer installierten Version von Ensemblr.
failures-cutover-legacy-running = Beenden Sie Ensemblr 0.2. Prüfen Sie dann erneut.
failures-cutover-stale-plan = Die Dateien von Ensemblr 0.2 haben sich seit der Prüfung geändert. Prüfen Sie sie vor dem Anwenden erneut.
failures-cutover-unsafe-source = Der Ordner von Ensemblr 0.2 hat einen unsicheren Pfad. Wählen Sie einen anderen Ordner.
failures-cutover-scan = Ensemblr konnte die 0.2-Installation nicht prüfen. Das Daemon-Protokoll nennt den Grund.
failures-cutover-apply = Ensemblr konnte das Hinzufügen nicht abschließen. Die Dateien von 0.2 bleiben an ihrem Platz. Weitere Informationen stehen im Daemon-Protokoll.
# Toast: a request the daemon couldn't take.
failures-request-invalid = Der Daemon von Ensemblr hat diese Anfrage nicht angenommen. Aktualisieren Sie App und Daemon gemeinsam.
failures-internal = Im Daemon ist etwas schiefgelaufen. Sein Protokoll sagt, was.
failures-unknown-project = Dieses Projekt gibt es nicht mehr.
failures-unknown-workspace = Diesen Workspace gibt es nicht mehr.
failures-workspace-busy = Dieser Workspace ist mit etwas anderem beschäftigt. Versuchen Sie es erneut, wenn er fertig ist.
failures-no-live-workspace = Dieser Workspace hat keinen Worktree.
failures-already-archived = Dieser Workspace ist schon archiviert.
failures-not-archived = Dieser Workspace ist nicht archiviert.
failures-not-merged = Der Pull- oder Merge-Request dieses Workspace ist nicht gemergt, daher gibt es nichts zum Fortsetzen.
# Toast: $files names up to three files, then how many more.
failures-uncommitted-overwrite = Fortfahren würde nicht committete Änderungen an { $files } überschreiben. Committen oder verwerfen Sie sie und fahren Sie dann erneut fort.
failures-capture-failed = Die Arbeit des Workspace konnte nicht gesichert werden, daher wurde nichts entfernt.
failures-project-has-locked-workspaces = Das Projekt enthält noch gesperrte archivierte Arbeitsbereiche ({ $count }).
failures-workspace-locked = Dieser archivierte Arbeitsbereich ist gesperrt.
failures-project-has-workspaces = { $count ->
    [one] Das Projekt hat noch { $count } aktiven Workspace.
   *[other] Das Projekt hat noch { $count } aktive Workspaces.
}
# Part of a sentence naming changed files, when none are known.
failures-files-none = einige Dateien
# Two or three files: $first is the comma-joined leading files, $last the final one.
failures-files-and = { $first } und { $last }
# More files than are named: $shown is the comma-joined files, $rest how many more.
failures-files-more = { $shown } und { $rest } weitere
# Toast: a place on disk that doesn't suit. $path is a path.
failures-not-a-repository = { $path } ist kein Git-Repository.
failures-not-repository-root = Öffnen Sie stattdessen das Stammverzeichnis des Checkouts: { $root }.
failures-path-exists = { $path } existiert schon.
failures-settings-unparseable = { $path } lässt sich nicht lesen.
failures-forbidden-place = { $path } gehört zu Ensemblr 0.2 oder Concierge.
# Toast: git, GitHub, branches and names.
# $forge is the forge whose CLI failed: github, gitlab or other.
failures-forge-cli-unavailable = { $forge ->
    [gitlab] Die GitLab-CLI glab ist nicht installiert oder nicht angemeldet.
   *[other] Die GitHub-CLI gh ist nicht installiert oder nicht angemeldet.
}
# $forge is the forge whose CLI failed: github, gitlab or other.
failures-forge-cli-failed = { $forge ->
    [gitlab] Die GitLab-CLI ist fehlgeschlagen. Führen Sie glab auth status aus, um den Grund zu sehen.
   *[other] Die GitHub-CLI ist fehlgeschlagen. Führen Sie gh auth status aus, um den Grund zu sehen.
}
# Toast: git, GitHub, branches and names.
failures-git-failed = git ist fehlgeschlagen. Das Protokoll des Daemons enthält seine Ausgabe.
failures-branch-not-found = Es gibt keinen Branch { $branch }.
failures-branch-checked-out-workspace = { $branch } ist in einem anderen Workspace ausgecheckt.
failures-branch-checked-out-root = { $branch } ist im eigenen Ordner des Projekts ausgecheckt. Wechseln Sie diesen Ordner auf einen anderen Branch oder starten Sie davon einen neuen Branch.
failures-branch-checked-out-elsewhere = { $branch } ist unter { $path } ausgecheckt. Wechseln Sie diesen Ordner auf einen anderen Branch oder entfernen Sie den Worktree, oder starten Sie davon einen neuen Branch.
failures-branch-exists = Ein Branch { $branch } existiert schon.
failures-branch-pinned = { $branch } wurde nicht von diesem Workspace angelegt, daher behält er seinen Namen.
failures-invalid-branch-name = { $branch } ist kein gültiger Branch-Name.
failures-base-branch-missing = Das Projekt hat keinen Basis-Branch zum Starten.
failures-pull-request-not-found = Es gibt keinen Pull- oder Merge-Request #{ $number }.
failures-fork-asks = Dieser Request stammt aus einem Repository, das dir nicht gehört. Ensemblr fragt nach, bevor sein Code ausgeführt wird.
failures-issue-not-found = Es gibt kein Issue #{ $number }.
failures-issue-not-open = Issue #{ $number } ist in diesem Repository nicht mehr offen und unzugewiesen.
failures-not-nameable = Agenten behalten den Namen bei, den Sie diesem Workspace gegeben haben.
# Toast: why a name was refused.
failures-name-empty = Ein Name darf nicht leer sein.
failures-name-too-long = Dieser Name ist zu lang: höchstens 64 Zeichen.
failures-name-leading-dot = Ein Name darf nicht mit einem Punkt beginnen.
failures-name-disallowed = Verwenden Sie in einem Namen Buchstaben, Ziffern, Leerzeichen, Punkte, Bindestriche und Unterstriche.
# Toast: agents and their chats.
failures-chat-closed = Dieser Chat ist geschlossen.
# $model is a model name.
failures-unknown-model = Kein Agent führt das Modell { $model } aus.
# $harness is a Harness's name.
failures-harness-unavailable = { $harness } ist nicht verfügbar.
failures-chat-not-running = Dieser Chat läuft nicht.
failures-model-on-other-harness = { $model } läuft auf { $harness }.
failures-branch-unsupported = { $harness } kann einen Chat nicht verzweigen.
failures-branch-point-missing = Dort gibt es keinen Prompt zum Verzweigen.
failures-harness-timed-out = { $harness } hat nicht rechtzeitig geantwortet. Versuchen Sie es erneut.
failures-no-reset-waiting = Für dieses Ratenlimit ist kein Zurücksetzen bekannt, auf das sich warten ließe.
failures-update-in-progress = Ensemblr installiert ein Update. Versuchen Sie gleich noch einmal, die Nachricht zu senden.
failures-turn-running = Warten Sie, bis der Agent seinen Turn beendet hat.
failures-unknown-prompt = Diese Frage wurde schon beantwortet.
failures-invalid-reply = Diese Antworten passen nicht zu den Fragen.
# The composer's strip when a Harness refused a change to a Session setting, with the value asked for.
failures-change-refused-value = { $harness } hat { $setting ->
    [model] das Modell
   *[thinking] die Denkstufe
} { $value } nicht übernommen.
# The same, when the value isn't known.
failures-change-refused = { $harness } hat diese Änderung { $setting ->
    [model] des Modells
   *[thinking] der Denkstufe
} nicht übernommen.

failures-move-moving = Dieser Workspace wird gerade verschoben.
failures-move-refused = Der Workspace konnte nicht verschoben werden.
failures-fleet-not-joined = Dieser Computer gehört zu keiner Fleet.
failures-fleet-keyring = Der Schlüsselbund dieses Computers kann den Fleet-Schlüssel nicht speichern.
failures-fleet-unknown-member = Diese Fleet hat kein solches Mitglied.
