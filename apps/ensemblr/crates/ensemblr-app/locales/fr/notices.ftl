## Daemon notices: what went differently from what was asked, without failing. Each shows in a toast.

# A toast when the base branch wasn't refreshed first. $reason is one of the notices-refresh-skip messages.
notices-base-refresh-skipped = La branche de base n'a pas été actualisée au préalable : { $reason }.
# A toast when a new Workspace started from the local base branch.
notices-forked-from-local-base = Départ de votre branche de base locale, qui est en avance sur son amont.
# A toast when no base branch is known.
notices-no-base-branch = Aucune branche de base n'est connue : les changements ne peuvent pas encore être comparés.
# A toast when archiving kept a branch the Workspace adopted.
notices-branch-kept-adopted = La branche est conservée : l'espace de travail l'avait adoptée.
# A toast when setup didn't run again.
notices-setup-skipped = L'installation n'a pas été relancée : rien dont elle dépend n'a changé.
# A toast when the archive script failed. $status is its exit status.
notices-archive-script-failed = Le script d'archivage a échoué avec le statut { $status }.
# A toast when the archive script was cut short without a status.
notices-archive-script-unfinished = Le script d'archivage ne s'est pas terminé.
# A toast when restoring couldn't put the archived changes back.
notices-archived-changes-not-applied = La branche a bougé depuis son archivage : les changements archivés n'ont pas été remis en place.
# A toast when a rename was refused and the Workspace kept its name.
notices-name-kept = L'espace de travail a gardé son nom.
# A toast when Continue started a branch from this one. $reason is one of the notices-forked-because messages.
notices-forked-from-head = La nouvelle branche part de celle-ci et garde la base précédente : { $reason }.

# Why Continue kept the previous base; reads after a colon, lowercase.
notices-forked-because-base-unresolved = la branche de base n'a pas pu être récupérée
notices-forked-because-diverged = la branche contient des commits que la pull request ou demande de fusion fusionnée n'a pas
notices-forked-because-replay-conflicted = les commits faits après la tête de la demande sont en conflit avec la nouvelle base

# Why the base branch wasn't refreshed; reads after a colon, lowercase.
notices-refresh-skip-offline = vous êtes hors ligne
notices-refresh-skip-no-upstream = elle n'a pas d'amont
notices-refresh-skip-diverged = elle a divergé de son amont
notices-refresh-skip-dirty = sa copie de travail contient des modifications
notices-refresh-skip-checked-out = elle est extraite ailleurs
notices-refresh-skip-fetch-failed = la récupération a échoué
