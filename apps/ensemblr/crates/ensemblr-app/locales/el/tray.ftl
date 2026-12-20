## The tray: its tooltip, the close-window and quit notices, the Stop all question and the needs-you notification.

# The tray's tooltip while Workspaces wait for the user. $count is how many.
tray-waiting = { $count ->
    [one] Ένας χώρος εργασίας σας χρειάζεται
   *[other] { $count } χώροι εργασίας σας χρειάζονται
}

# A notice's summary when the first closed window leaves the app running. $app is the app's name.
tray-still-running = Το { $app } εξακολουθεί να εκτελείται
# That notice's body when no agent runs.
tray-still-running-none = Μένει στο tray· ανοίξτε το από εκεί.
# That notice's body while agents run. $count is how many.
tray-still-running-agents = { $count ->
    [one] 1 πράκτορας συνεχίζει να δουλεύει. Ανοίξτε το ξανά από το tray.
   *[other] { $count } πράκτορες συνεχίζουν να δουλεύουν. Ανοίξτε το ξανά από το tray.
}

# A notice's summary after Quit while Sessions run. $app is the app's name.
tray-quit = Το { $app } έκλεισε
# That notice's body. $count is how many agents keep working.
tray-quit-agents = { $count ->
    [one] 1 πράκτορας συνεχίζει να δουλεύει. Το daemon τούς κρατά σε λειτουργία.
   *[other] { $count } πράκτορες συνεχίζουν να δουλεύουν. Το daemon τούς κρατά σε λειτουργία.
}

# What a notification says under a Workspace's name when an agent waits for approval.
tray-needs-you-approval = Ένας πράκτορας χρειάζεται την έγκρισή σας
# What a notification says when an agent has a question.
tray-needs-you-question = Ένας πράκτορας έχει μια ερώτηση για εσάς
# What a notification says when a script waits for a password.
tray-needs-you-password = Ένα σενάριο περιμένει έναν κωδικό πρόσβασης
# What a notification says when a plan is ready for review.
tray-needs-you-plan = Το σχέδιο ενός πράκτορα είναι έτοιμο για αξιολόγηση

# The question before Stop all agents and quit when only the daemon runs.
tray-stop-all-title-none = Διακοπή του daemon και έξοδος;
# The question before Stop all agents and quit. $count is how many Sessions run.
tray-stop-all-title = { $count ->
    [one] Διακοπή 1 συνεδρίας και έξοδος;
   *[other] Διακοπή { $count } συνεδριών και έξοδος;
}
# What that question says under its title.
tray-stop-all-body = Κάθε πράκτορας σε αυτό το μηχάνημα σταματά στη μέση της σειράς του, όπως και το daemon του. Οι πράκτορες σε άλλα μηχανήματα συνεχίζουν.
# The button that stops them; keep it short.
tray-stop-all-ok = Διακοπή και έξοδος

# What a notification on the lock screen says when an agent has an update; it names no Workspace or Session.
tray-agent-update = Ένας πράκτορας έχει νέα.
# A desktop notification's default action, as a server that shows actions labels it.
tray-notification-open = Άνοιγμα

# What a notification says when an agent left the user a message no Concierge could take.
tray-needs-you-notification = Ένας πράκτορας σάς άφησε ένα μήνυμα
