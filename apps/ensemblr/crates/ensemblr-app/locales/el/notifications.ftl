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
