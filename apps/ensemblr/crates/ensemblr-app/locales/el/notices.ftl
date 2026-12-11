## Daemon notices: what went differently from what was asked, without failing. Each shows in a toast.

# A toast when the base branch wasn't refreshed first. $reason is one of the notices-refresh-skip messages.
notices-base-refresh-skipped = Ο βασικός κλάδος δεν ανανεώθηκε πρώτα: { $reason }.
# A toast when a new Workspace started from the local base branch.
notices-forked-from-local-base = Ξεκίνησε από τον τοπικό βασικό κλάδο σας, που είναι μπροστά από το upstream.
# A toast when no base branch is known.
notices-no-base-branch = Δεν είναι γνωστός βασικός κλάδος, οπότε οι αλλαγές δεν μπορούν να συγκριθούν ακόμη.
# A toast when archiving kept a branch the Workspace adopted.
notices-branch-kept-adopted = Ο κλάδος παραμένει: ο χώρος εργασίας τον υιοθέτησε.
# A toast when setup didn't run again.
notices-setup-skipped = Η εγκατάσταση δεν εκτελέστηκε ξανά: δεν άλλαξε τίποτα από όσα εξαρτάται.
# A toast when the archive script failed. $status is its exit status.
notices-archive-script-failed = Το σενάριο αρχειοθέτησης απέτυχε με κατάσταση { $status }.
# A toast when the archive script was cut short without a status.
notices-archive-script-unfinished = Το σενάριο αρχειοθέτησης δεν ολοκληρώθηκε.
# A toast when restoring couldn't put the archived changes back.
notices-archived-changes-not-applied = Ο κλάδος άλλαξε μετά την αρχειοθέτηση, γι' αυτό οι αρχειοθετημένες αλλαγές δεν επαναφέρθηκαν.
# A toast when a rename was refused and the Workspace kept its name.
notices-name-kept = Ο χώρος εργασίας κράτησε το όνομά του.
# A toast when Continue started a branch from this one. $reason is one of the notices-forked-because messages.
notices-forked-from-head = Ο νέος κλάδος ξεκινά από αυτόν και κρατά την προηγούμενη βάση: { $reason }.

# Why Continue kept the previous base; reads after a colon, lowercase.
notices-forked-because-base-unresolved = ο βασικός κλάδος δεν ήταν δυνατό να ληφθεί
notices-forked-because-diverged = ο κλάδος έχει commits που δεν περιέχει το συγχωνευμένο pull request ή αίτημα συγχώνευσης
notices-forked-because-replay-conflicted = τα commits μετά την κορυφή του αιτήματος συγκρούστηκαν με τη νέα βάση

# Why the base branch wasn't refreshed; reads after a colon, lowercase.
notices-refresh-skip-offline = είστε εκτός σύνδεσης
notices-refresh-skip-no-upstream = δεν έχει upstream
notices-refresh-skip-diverged = έχει αποκλίνει από το upstream του
notices-refresh-skip-dirty = το checkout του έχει αλλαγές
notices-refresh-skip-checked-out = είναι checked out αλλού
notices-refresh-skip-fetch-failed = η λήψη απέτυχε
