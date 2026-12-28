## The app shell: the tray icon, and the notices the app raises when a request fails.

# The tray menu's first item: brings the Main window forward.
app-tray-open = Άνοιγμα του Concierge
# The tray menu's item that opens the Quick panel.
app-tray-quick-panel = Γρήγορο πάνελ
# The tray menu's item that starts a new Chat.
app-tray-new-chat = Νέα συνομιλία
# The tray menu's item that opens Settings.
app-tray-settings = Ρυθμίσεις…
# The tray menu's last item: the only way to end the app (it keeps running with its windows closed).
app-tray-quit = Έξοδος
# The tray icon's tooltip while Tasks wait for the user to allow something or answer.
app-tray-waiting = { $count ->
    [one] Μια εργασία σας χρειάζεται
   *[other] { $count } εργασίες σας χρειάζονται
}

# The error notice or empty-state line when a request has no daemon to go to.
app-cant-reach-concierge-in-the-background = Δεν είναι δυνατή η σύνδεση με το Concierge στο παρασκήνιο.

# The notice when a Task is started while another is still being started.
app-concierge-is-already-starting-a-task = Το Concierge ξεκινά ήδη μια εργασία.

# The start of a failure notice: starting a new Chat failed. A reason follows it.
app-couldnt-start-a-chat = Δεν ήταν δυνατή η έναρξη συνομιλίας

# The start of a failure notice: starting a Cowork task failed. A reason follows it.
app-couldnt-start-a-cowork-task = Δεν ήταν δυνατή η έναρξη εργασίας Cowork

# The start of a failure notice: starting a Task in a Project failed. A reason follows it.
app-couldnt-start-a-task = Δεν ήταν δυνατή η έναρξη εργασίας

# A failure notice: what failed (a sentence without its full stop, one of the "Couldn't ..." messages), then the reason from the daemon.
app-failed-try-again = { $failure }. Δοκιμάστε ξανά. ({ $error })

# The start of a failure notice: saving an Automation failed. A reason follows it.
app-couldnt-save-the-automation = Δεν ήταν δυνατή η αποθήκευση του αυτοματισμού

# The start of a failure notice: turning an Automation on failed. A reason follows it.
app-couldnt-enable-the-automation = Δεν ήταν δυνατή η ενεργοποίηση του αυτοματισμού

# The start of a failure notice: turning an Automation off failed. A reason follows it.
app-couldnt-disable-the-automation = Δεν ήταν δυνατή η απενεργοποίηση του αυτοματισμού

# The start of a failure notice: renaming an Automation failed. A reason follows it.
app-couldnt-rename-the-automation = Δεν ήταν δυνατή η μετονομασία του αυτοματισμού

# The start of a failure notice: moving an Automation failed. A reason follows it.
app-couldnt-move-the-automation = Δεν ήταν δυνατή η μετακίνηση του αυτοματισμού

# The start of a failure notice: deleting an Automation failed. A reason follows it.
app-couldnt-delete-the-automation = Δεν ήταν δυνατή η διαγραφή του αυτοματισμού

# The start of a failure notice: starting a Run of an Automation failed. A reason follows it.
app-couldnt-start-a-run = Δεν ήταν δυνατή η έναρξη εκτέλεσης

# The start of a failure notice: making a new secret for an Automation's trigger failed. A reason follows it.
app-couldnt-make-a-new-secret = Δεν ήταν δυνατή η δημιουργία νέου μυστικού

# The notice when the Task's Project is gone from the daemon, so its folder can't be opened.
app-this-task-isnt-in-a-project-any = Αυτή η εργασία δεν ανήκει πλέον σε έργο.

# The start of a failure notice: opening a folder in the file manager failed. A reason follows it.
app-couldnt-open-the-file-manager = Δεν ήταν δυνατό το άνοιγμα του διαχειριστή αρχείων

# The start of a failure notice: opening a file failed. A reason follows it.
app-couldnt-open-the-file = Δεν ήταν δυνατό το άνοιγμα του αρχείου

# The start of a failure notice: showing a file in its folder failed. A reason follows it.
app-couldnt-show-the-file-in-its-folder = Δεν ήταν δυνατή η εμφάνιση του αρχείου στον φάκελό του

# The notice when a file the user asked to open is gone. `name` is its file name.
app-file-gone = Το { $name } δεν υπάρχει πια στον δίσκο. Ίσως μετακινήθηκε ή διαγράφηκε.

# What the picker says about a Share for a Task the daemon doesn't have. `task` is its id.
app-no-such-task = Το Concierge δεν έχει εργασία { $task }· επιλέξτε άλλη.

# The reason shown when Settings can't open the global shortcuts' settings because the shortcut service isn't running. Lowercase: it follows a lead-in.
app-global-shortcuts-not-running = οι καθολικές συντομεύσεις δεν εκτελούνται

# The start of a failure notice: restarting the daemon's service failed. A reason follows it.
app-couldnt-restart-the-service = Δεν ήταν δυνατή η επανεκκίνηση της υπηρεσίας

# The notice when a file chosen as a Skill couldn't be added. `name` is its file name, `reason` why.
app-couldnt-add-skill = Δεν ήταν δυνατή η προσθήκη του { $name } στις δεξιότητες. ({ $reason })

# Why a chosen file isn't added as a Skill. Lowercase: it follows a lead-in.
app-skill-too-big = είναι πολύ μεγάλο για να γίνει δεξιότητα

# The start of a failure notice: renaming a Task failed. A reason follows it.
app-couldnt-rename-the-task = Δεν ήταν δυνατή η μετονομασία της εργασίας

# The start of a failure notice: pinning a Task failed. A reason follows it.
app-couldnt-pin-the-task = Δεν ήταν δυνατό το καρφίτσωμα της εργασίας

# The start of a failure notice: unpinning a Task failed. A reason follows it.
app-couldnt-unpin-the-task = Δεν ήταν δυνατό το ξεκαρφίτσωμα της εργασίας

# The start of a failure notice: moving a Task failed. A reason follows it.
app-couldnt-move-the-task = Δεν ήταν δυνατή η μετακίνηση της εργασίας

# The start of a failure notice: deleting a Task failed. A reason follows it.
app-couldnt-delete-the-task = Δεν ήταν δυνατή η διαγραφή της εργασίας

# The start of a failure notice: creating a Project failed. A reason follows it.
app-couldnt-create-the-project = Δεν ήταν δυνατή η δημιουργία του έργου

# The start of a failure notice: renaming a Project failed. A reason follows it.
app-couldnt-rename-the-project = Δεν ήταν δυνατή η μετονομασία του έργου

# The start of a failure notice: deleting a Project failed. A reason follows it.
app-couldnt-delete-the-project = Δεν ήταν δυνατή η διαγραφή του έργου

# The start of a failure notice: moving a Project failed. A reason follows it.
app-couldnt-move-the-project = Δεν ήταν δυνατή η μετακίνηση του έργου

# The start of a failure notice: attaching a Folder to a Project failed. A reason follows it.
app-couldnt-attach-the-folder = Δεν ήταν δυνατή η σύνδεση του φακέλου

# The start of a failure notice: detaching a Folder from a Project failed. A reason follows it.
app-couldnt-detach-the-folder = Δεν ήταν δυνατή η αποσύνδεση του φακέλου

# The start of a failure notice: mapping a Folder to a place on this computer failed. A reason follows it.
app-couldnt-map-the-folder = Δεν ήταν δυνατή η αντιστοίχιση του φακέλου

# The start of a failure notice: forgetting where a Folder is on this computer failed. A reason follows it.
app-couldnt-forget-where-the-folder-is = Δεν ήταν δυνατή η διαγραφή της θέσης του φακέλου

# The start of a failure notice: opening a Project's Instructions failed. A reason follows it.
app-couldnt-open-the-instructions = Δεν ήταν δυνατό το άνοιγμα των οδηγιών

# The notice when something is asked of Concierge before its setup is finished.
app-concierge-isnt-set-up-yet-finish-on = Το Concierge δεν έχει ρυθμιστεί ακόμα. Ολοκληρώστε πρώτα την οθόνη εγκατάστασης.

# The start of a failure notice: starting the install of Claude Code failed. A reason follows it.
app-couldnt-start-installing = Δεν ήταν δυνατή η έναρξη της εγκατάστασης

# The start of a failure notice: stopping the install of Claude Code failed. A reason follows it.
app-couldnt-stop-installing = Δεν ήταν δυνατή η διακοπή της εγκατάστασης

# The start of a failure notice: starting Claude's sign-in failed. A reason follows it.
app-couldnt-start-signing-in = Δεν ήταν δυνατή η έναρξη της σύνδεσης

# The start of a failure notice: cancelling Claude's sign-in failed. A reason follows it.
app-couldnt-cancel-signing-in = Δεν ήταν δυνατή η ακύρωση της σύνδεσης

# The name of the global shortcut that opens or closes the Quick panel, in the desktop's own shortcut settings.
app-open-or-close-the-concierge-quick-panel = Άνοιγμα ή κλείσιμο του Γρήγορου πάνελ του Concierge

# The name of the global shortcut that sends the copied text to Concierge (macOS), in the desktop's shortcut settings.
app-send-copied-text-to-concierge = Αποστολή αντιγραμμένου κειμένου στο Concierge

# The name of the global shortcut that sends the selected text to Concierge (Linux), in the desktop's shortcut settings.
app-send-selection-to-concierge = Αποστολή επιλογής στο Concierge

# Why the daemon can't start: the app's code signature was refused. Shown in Settings after a lead-in.
app-bad-signature = το macOS δεν δέχεται την υπογραφή αυτού του αντιγράφου· εγκαταστήστε ξανά το Concierge

# A refusal from macOS's background-service manager. `said` is the system's description, `code` its error code to look up.
app-service-error = { $said } (σφάλμα SMAppService { $code })

# Why the daemon can't start from an app without its launch agent. Shown in Settings after a lead-in.
app-missing-part = σε αυτό το αντίγραφο του Concierge λείπει ένα τμήμα· εγκαταστήστε το ξανά

# Why the daemon doesn't start while the user has its launch agent turned off. `where` names the macOS settings page.
app-agent-turned-off = το Concierge δεν επιτρέπεται να εκτελείται στο παρασκήνιο· ενεργοποιήστε το στο { $where }

# Shown when a pasted picture can't be kept (Linux). The two names are environment variables and stay as written.
app-nowhere-for-pictures-linux = Δεν έχουν οριστεί ούτε το XDG_CACHE_HOME ούτε το HOME, οπότε δεν υπάρχει θέση για να κρατηθεί μια εικόνα που επικολλήθηκε.

# Shown when a pasted picture can't be kept (macOS). HOME is an environment variable and stays as written.
app-nowhere-for-pictures-macos = Δεν έχει οριστεί το HOME, οπότε δεν υπάρχει θέση για να κρατηθεί μια εικόνα που επικολλήθηκε.

# Shown when a picture can't be copied because the desktop has no clipboard Concierge can reach.
app-no-clipboard = Δεν υπάρχει πρόχειρο όπου να αντιγραφεί η εικόνα: η επιφάνεια εργασίας δεν προσφέρει ούτε Wayland data control ούτε X11.

# What the Automation form says once a save went through.
app-saved = Αποθηκεύτηκε.

# What the Automation form says once Run now started a Run on this computer.
app-started-a-run-it-shows-under-runs = Ξεκίνησε μια εκτέλεση. Εμφανίζεται στις Εκτελέσεις.

# What the Automation form says once its trigger's secret was replaced.
app-made-a-new-secret-the-old-one = Δημιουργήθηκε νέο μυστικό. Το παλιό δεν λειτουργεί πια.

# What the Automation editor says when there is nowhere to write the prompt file.
app-concierge-cant-find-your-cache-directory-so = Το Concierge δεν βρίσκει τον φάκελο cache σας, οπότε δεν μπορεί να ανοίξει το prompt στον επεξεργαστή σας.

# The start of a failure notice: opening an Automation's prompt in the user's editor failed. A reason follows it.
app-couldnt-open-the-prompt-in-your-editor = Δεν ήταν δυνατό το άνοιγμα του prompt στον επεξεργαστή σας

# What the Automation editor says once it took in a save from the user's editor.
app-took-in-the-prompt-you-saved-in = Φορτώθηκε το prompt από τον επεξεργαστή σας. Επιλέξτε «Αποθήκευση» για να το κρατήσετε.

app-couldnt-read-the-prompt-you-saved = Δεν ήταν δυνατή η ανάγνωση του prompt που αποθηκεύσατε στον επεξεργαστή σας

# The notice when the composer's @ file search failed. `error` says why.
app-couldnt-look-for-files = Δεν ήταν δυνατή η αναζήτηση αρχείων. ({ $error })

# The start of a failure notice: sending the user's answer to a Computer use request failed. A reason follows it.
app-couldnt-send-your-answer = Δεν ήταν δυνατή η αποστολή της απάντησής σας

# The start of a failure notice: stopping a Computer use session failed. A reason follows it.
app-couldnt-stop-computer-use = Δεν ήταν δυνατή η διακοπή της Χρήσης υπολογιστή

# The start of a failure notice: starting a Computer use session failed. A reason follows it.
app-couldnt-start-computer-use = Δεν ήταν δυνατή η έναρξη της Χρήσης υπολογιστή

# What "Couldn't change ..." names when several Connectors were changed at once. Lowercase: it sits inside a sentence.
app-the-connectors = τα Connectors

# The notice when saving a Connector's setting failed. `subject` is the Connector's name, or "the Connectors"; `error` says why.
app-couldnt-change-connectors = Δεν ήταν δυνατή η αλλαγή: { $subject }. Δοκιμάστε ξανά. ({ $error })

# The notice when reading Ensemblr's Projects failed. `what` is the sentence saying it, `error` why.
app-links-read-failed = { $what }. ({ $error })

# The folder chooser's confirm button (it attaches the chosen Folder).
app-attach = Σύνδεση

# What the UI says when the folder chooser can't open on Linux. The portal package names stay as written.
app-no-file-chooser-linux = Το Concierge δεν μπόρεσε να ανοίξει επιλογέα αρχείων. Εγκαταστήστε ένα XDG desktop portal που έχει, όπως το xdg-desktop-portal-gtk ή το xdg-desktop-portal-kde.

# What the UI says when the folder chooser can't open on macOS.
app-no-file-chooser-macos = Το Concierge δεν μπόρεσε να ανοίξει επιλογέα αρχείων.

# What a picture's placeholder says when the daemon couldn't be asked about it.
app-couldnt-ask-for-it-it-shows-once = Δεν ήταν δυνατό το αίτημα. Εμφανίζεται μόλις επανέλθει το Concierge.

# Why a picture isn't shown: it is outside the Task's Folders.
app-picture-its-outside-this-tasks-folders = Βρίσκεται εκτός των φακέλων αυτής της εργασίας.

# Why a picture isn't shown: loading pictures from the web is off.
app-picture-pictures-from-the-web-are-off-in = Οι εικόνες από τον ιστό είναι απενεργοποιημένες στις Ρυθμίσεις.

# Why a picture isn't shown: its web address isn't https.
app-picture-its-address-isnt-secure-so-it-wasnt = Η διεύθυνσή της δεν είναι ασφαλής, οπότε δεν φορτώθηκε.

# Why a picture isn't shown: the Task's Access level can't reach the web.
app-picture-this-tasks-access-level-doesnt-reach-the = Το επίπεδο πρόσβασης αυτής της εργασίας δεν φτάνει στον ιστό.

# Why a picture isn't shown: the file doesn't exist.
app-picture-theres-no-such-file = Δεν υπάρχει τέτοιο αρχείο.

# Why a picture isn't shown: the file is over the size limit.
app-picture-its-larger-than-10-mb = Είναι μεγαλύτερη από 10 MB.

# Why a picture isn't shown: the file isn't an image.
app-picture-it-isnt-a-picture = Δεν είναι εικόνα.

# Why a picture isn't shown: the address didn't answer.
app-picture-couldnt-reach-it = Δεν ήταν δυνατή η πρόσβαση σε αυτήν.

# Why a picture isn't shown: its address is on the local network, which answers can't reach.
app-picture-local-address = Βρίσκεται στο δίκτυο αυτού του υπολογιστή, στο οποίο δεν φτάνουν οι απαντήσεις.

# What the dialog says when the Accounts pane was busy at its last step.
app-another-request-about-the-accounts-is-running = Εκτελείται άλλο αίτημα για τους λογαριασμούς. Δοκιμάστε ξανά σε λίγο.

# The notice when deleting a Memory file failed. `name` is the file's name, `error` why.
app-couldnt-delete-memory-file = Δεν ήταν δυνατή η διαγραφή του { $name }. Δοκιμάστε ξανά. ({ $error })

# The start of a failure notice: changing the Task's model failed. A reason follows it.
app-couldnt-change-the-model = Δεν ήταν δυνατή η αλλαγή του μοντέλου

# The start of a failure notice: changing the Task's thinking level failed. A reason follows it.
app-couldnt-change-the-thinking-level = Δεν ήταν δυνατή η αλλαγή του επιπέδου σκέψης

# The start of a failure notice: changing the Task's agent (Harness) failed. A reason follows it.
app-couldnt-change-the-agent-for-this-task = Δεν ήταν δυνατή η αλλαγή του πράκτορα για αυτήν την εργασία

# The start of a failure notice: changing which Account a Task syncs to failed. A reason follows it.
app-couldnt-change-where-this-task-syncs = Δεν ήταν δυνατή η αλλαγή του προορισμού συγχρονισμού αυτής της εργασίας

# The start of a failure notice: changing the Task's Access level; `access` is the level's name failed. A reason follows it.
app-couldnt-change-access = Δεν ήταν δυνατή η αλλαγή του επιπέδου πρόσβασης σε { $access }

# The start of a failure notice: turning a Grant on for a Task failed. A reason follows it.
app-couldnt-switch-grant-on = Δεν ήταν δυνατή η ενεργοποίηση: { $grant }

# The start of a failure notice: turning a Grant off for a Task failed. A reason follows it.
app-couldnt-switch-grant-off = Δεν ήταν δυνατή η απενεργοποίηση: { $grant }

# The open panel's button when Open with… asks which app to use.
app-open = Άνοιγμα

# What the Share picker says when there is nothing to send.
app-theres-nothing-to-share = Δεν υπάρχει τίποτα για κοινοποίηση.

# What the Share picker says when the shortcut found no selected text and the clipboard is empty.
app-no-text-is-selected-and-the-clipboard = Δεν έχει επιλεγεί κείμενο και το πρόχειρο δεν περιέχει κανένα.

# Notice when the AppImage couldn't install itself as the app started. { $reason } is the system's own error, in English.
app-couldnt-set-up-start-at-login = Το Concierge δεν μπόρεσε να ρυθμιστεί ώστε να ανοίγει κατά τη σύνδεση. Για να δοκιμάσετε ξανά, εκτελέστε το AppImage με --install σε τερματικό. ({ $reason })
