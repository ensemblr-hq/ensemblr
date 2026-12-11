## Daemon notices: what went differently from what was asked, without failing. Each shows in a toast.

# A toast when the base branch wasn't refreshed first. $reason is one of the notices-refresh-skip messages.
notices-base-refresh-skipped = Der Basis-Branch wurde vorher nicht aktualisiert: { $reason }.
# A toast when a new Workspace started from the local base branch.
notices-forked-from-local-base = Gestartet vom lokalen Basis-Branch, der dem Upstream voraus ist.
# A toast when no base branch is known.
notices-no-base-branch = Kein Basis-Branch bekannt, daher sind noch keine Vergleiche möglich.
# A toast when archiving kept a branch the Workspace adopted.
notices-branch-kept-adopted = Der Branch bleibt erhalten: Der Workspace hat ihn übernommen.
# A toast when setup didn't run again.
notices-setup-skipped = Das Setup wurde übersprungen, weil seine Abhängigkeiten unverändert sind.
# A toast when the archive script failed. $status is its exit status.
notices-archive-script-failed = Das Archiv-Skript ist mit Status { $status } fehlgeschlagen.
# A toast when the archive script was cut short without a status.
notices-archive-script-unfinished = Das Archiv-Skript wurde nicht beendet.
# A toast when restoring couldn't put the archived changes back.
notices-archived-changes-not-applied = Der Branch hat sich seit der Archivierung geändert, daher wurden die archivierten Änderungen nicht zurückgespielt.
# A toast when a rename was refused and the Workspace kept its name.
notices-name-kept = Der Workspace behält seinen Namen.
# A toast when Continue started a branch from this one. $reason is one of the notices-forked-because messages.
notices-forked-from-head = Der neue Branch startet von diesem und behält die bisherige Basis: { $reason }.

# Why Continue kept the previous base; reads after a colon, lowercase.
notices-forked-because-base-unresolved = der Basis-Branch ließ sich nicht abrufen
notices-forked-because-diverged = der Branch enthält Commits, die der gemergte Pull- oder Merge-Request nicht enthält
notices-forked-because-replay-conflicted = die Commits nach dem Head des Requests kollidierten mit der neuen Basis

# Why the base branch wasn't refreshed; reads after a colon, lowercase.
notices-refresh-skip-offline = Sie sind offline
notices-refresh-skip-no-upstream = er hat keinen Upstream
notices-refresh-skip-diverged = er ist von seinem Upstream abgewichen
notices-refresh-skip-dirty = sein Checkout hat Änderungen
notices-refresh-skip-checked-out = er ist anderswo ausgecheckt
notices-refresh-skip-fetch-failed = der Abruf ist fehlgeschlagen
