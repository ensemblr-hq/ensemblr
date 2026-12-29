## Messages agents left for the user when no Concierge could take them: the sidebar's bell and its list.

# The list's heading, and the bell's name for assistive tools.
notifications-title = Μηνύματα από πράκτορες

# The bell's tooltip. $count is how many messages are unread.
notifications-unread = { $count ->
    [one] 1 μη αναγνωσμένο μήνυμα από πράκτορα
   *[other] { $count } μη αναγνωσμένα μηνύματα από πράκτορες
}

# What a message shows when its Workspace was removed since it arrived.
notifications-workspace-gone = Ένας χώρος εργασίας που δεν υπάρχει πια

# A row's tooltip: opening it shows the sender's Workspace and clears the message.
notifications-open = Άνοιγμα του χώρου εργασίας και διαγραφή αυτού του μηνύματος

# What the list says when a message was opened but the daemon couldn't clear it; it stays listed.
notifications-offline = Το μήνυμα δεν μπόρεσε να διαγραφεί επειδή ο daemon δεν είναι προσβάσιμος. Παραμένει στη λίστα.

# Why a message was written: the agent needs the user to decide.
notifications-reason-need-decision = Χρειάζεται την απόφασή σας

# Why a message was written: the agent can't go on.
notifications-reason-blocked = Μπλοκαρισμένο

# Why a message was written: the agent thinks its instructions are wrong.
notifications-reason-brief-wrong = Η εντολή φαίνεται λανθασμένη

# Why a message was written: a progress update.
notifications-reason-progress = Ενημέρωση προόδου

# Why a message was written: the agent finished.
notifications-reason-done = Ολοκληρώθηκε

# The title when an automation can't run. $automation is its name, $repository the repository's.
notifications-automation-cant-run = Το { $automation } δεν μπορεί να εκτελεστεί στο { $repository }

# The title when an automation starts to fail.
notifications-automation-failing = Το { $automation } αποτυγχάνει στο { $repository }

# Under that title.
notifications-automation-failing-body = Η τελευταία εκτέλεση απέτυχε.

# The body when git couldn't fetch, so nothing of a repository runs.
notifications-automation-fetch-failed-body = Δεν ήταν δυνατή η λήψη των τελευταίων ρυθμίσεων από το git remote. Μέχρι να πετύχει, δεν ξεκινά τίποτα νέο.

# The title when a merged automation can be turned on.
notifications-automation-ready = Το { $automation } είναι έτοιμο να ενεργοποιηθεί στο { $repository }

# Under that title.
notifications-automation-ready-body = Έγινε merge ο κλάδος του.

# The title when several automations can't run for one reason.
notifications-automation-cant-run-many = { $count ->
    [one] 1 αυτοματισμός δεν μπορεί να εκτελεστεί
   *[other] { $count } αυτοματισμοί δεν μπορούν να εκτελεστούν
}

# The title when several automations of one repository start to fail.
notifications-automation-failing-many = { $count ->
    [one] 1 αυτοματισμός αποτυγχάνει στο { $repository }
   *[other] { $count } αυτοματισμοί αποτυγχάνουν στο { $repository }
}

# Under that title.
notifications-automation-failing-many-body = Οι τελευταίες εκτελέσεις τους απέτυχαν.

# The title when several automations of one repository can be turned on.
notifications-automation-ready-many = { $count ->
    [one] 1 αυτοματισμός είναι έτοιμος να ενεργοποιηθεί στο { $repository }
   *[other] { $count } αυτοματισμοί είναι έτοιμοι να ενεργοποιηθούν στο { $repository }
}

# Under that title.
notifications-automation-ready-many-body = Έγινε merge ο κλάδος τους.

# On a lock screen, with no names.
notifications-automation-cant-run-private = Ένας αυτοματισμός δεν μπορεί να εκτελεστεί

# On a lock screen, with no names.
notifications-automation-failing-private = Ένας αυτοματισμός αποτυγχάνει

# On a lock screen, with no names.
notifications-automation-ready-private = Ένας αυτοματισμός είναι έτοιμος να ενεργοποιηθεί

# The button on the toast, which opens the repository's automations.
notifications-automation-review = Έλεγχος
