## Daemon notices: what went differently from what was asked, without failing. Each shows in a toast.

# A toast when the base branch wasn't refreshed first. $reason is one of the notices-refresh-skip messages.
notices-base-refresh-skipped = No se actualizó primero la rama base: { $reason }.
# A toast when a new Workspace started from the local base branch.
notices-forked-from-local-base = Se partió de tu rama base local, que va por delante de su rama de seguimiento.
# A toast when no base branch is known.
notices-no-base-branch = Aún no se conoce la rama base, así que todavía no se pueden comparar los cambios.
# A toast when archiving kept a branch the Workspace adopted.
notices-branch-kept-adopted = Se conserva la rama porque el espacio de trabajo la adoptó.
# A toast when setup didn't run again.
notices-setup-skipped = El script de configuración no se volvió a ejecutar porque sus dependencias siguen iguales.
# A toast when the archive script failed. $status is its exit status.
notices-archive-script-failed = El script de archivado falló con el estado { $status }.
# A toast when the archive script was cut short without a status.
notices-archive-script-unfinished = El script de archivado no terminó.
# A toast when restoring couldn't put the archived changes back.
notices-archived-changes-not-applied = La rama cambió después de archivarse. Los cambios archivados no se restauraron.
# A toast when a rename was refused and the Workspace kept its name.
notices-name-kept = El espacio de trabajo conservó su nombre.
# A toast when Continue started a branch from this one. $reason is one of the notices-forked-because messages.
notices-forked-from-head = La rama nueva parte de esta y conserva la base anterior: { $reason }.

# Why Continue kept the previous base; reads after a colon, lowercase.
notices-forked-because-base-unresolved = no se pudo obtener la rama base
notices-forked-because-diverged = la rama contiene commits que faltan en la pull request o solicitud de fusión ya fusionada
notices-forked-because-replay-conflicted = los commits posteriores al último commit de la solicitud entraron en conflicto con la nueva base

# Why the base branch wasn't refreshed; reads after a colon, lowercase.
notices-refresh-skip-offline = no tienes conexión
notices-refresh-skip-no-upstream = no tiene rama de seguimiento
notices-refresh-skip-diverged = ha divergido de su rama de seguimiento
notices-refresh-skip-dirty = su árbol de trabajo tiene cambios
notices-refresh-skip-checked-out = está activa en otro árbol de trabajo
notices-refresh-skip-fetch-failed = falló la descarga de cambios
