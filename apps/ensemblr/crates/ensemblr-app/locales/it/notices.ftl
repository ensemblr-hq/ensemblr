## Daemon notices: what went differently from what was asked, without failing. Each shows in a toast.

# A toast when the base branch wasn't refreshed first. $reason is one of the notices-refresh-skip messages.
notices-base-refresh-skipped = Il branch di base non è stato aggiornato prima ({ $reason }).
# A toast when a new Workspace started from the local base branch.
notices-forked-from-local-base = Avviato dal branch di base locale, che è avanti rispetto al suo upstream.
# A toast when no base branch is known.
notices-no-base-branch = Branch di base sconosciuto. Il confronto delle modifiche non è ancora disponibile.
# A toast when archiving kept a branch the Workspace adopted.
notices-branch-kept-adopted = Il branch rimane perché lo spazio di lavoro lo ha adottato.
# A toast when setup didn't run again.
notices-setup-skipped = Lo script di configurazione non è stato rieseguito perché le sue dipendenze sono rimaste invariate.
# A toast when the archive script failed. $status is its exit status.
notices-archive-script-failed = Lo script di archiviazione non è riuscito (stato { $status }).
# A toast when the archive script was cut short without a status.
notices-archive-script-unfinished = Lo script di archiviazione non è terminato.
# A toast when restoring couldn't put the archived changes back.
notices-archived-changes-not-applied = Il branch è cambiato dopo l’archiviazione. Le modifiche archiviate non sono state ripristinate.
# A toast when a rename was refused and the Workspace kept its name.
notices-name-kept = Lo spazio di lavoro ha mantenuto il nome.
# A toast when Continue started a branch from this one. $reason is one of the notices-forked-because messages.
notices-forked-from-head = Il nuovo branch parte da questo e mantiene la base precedente ({ $reason }).

# Why Continue kept the previous base; reads after a colon, lowercase.
notices-forked-because-base-unresolved = impossibile recuperare il branch di base
notices-forked-because-diverged = il branch contiene commit che mancano nella pull request o richiesta di merge già unita
notices-forked-because-replay-conflicted = i commit successivi all’ultimo commit della richiesta sono in conflitto con la nuova base

# Why the base branch wasn't refreshed; reads after a colon, lowercase.
notices-refresh-skip-offline = sei offline
notices-refresh-skip-no-upstream = non ha un upstream
notices-refresh-skip-diverged = è divergente dal suo upstream
notices-refresh-skip-dirty = il checkout contiene modifiche
notices-refresh-skip-checked-out = è in checkout altrove
notices-refresh-skip-fetch-failed = il fetch non è riuscito
