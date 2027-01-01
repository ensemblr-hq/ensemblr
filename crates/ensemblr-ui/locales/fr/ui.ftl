## The timeline: durations, counts, the work line, an answer's actions, picture placeholders and shell lines.

# A call that waits for the user's answer, beside its diamond. Keep it short.
ui-timeline-waiting-for-you = En attente de votre réponse

# How long a call took, under a second: less than a tenth of a second. "s" is seconds. Keep it short.
ui-timeline-duration-under-a-tenth = <0,1 s

# How long a call took under ten seconds, one decimal: "0.4s". $secs is whole seconds, $tenth one digit. Keep it short.
ui-timeline-duration-tenths = { $secs },{ $tenth } s

# How long a call took under a minute: "12s". Keep it short.
ui-timeline-duration-seconds = { $secs } s

# How long a call took under an hour: "2m 11s" (minutes, seconds). Keep it short.
ui-timeline-duration-minutes = { $minutes } min { $secs } s

# How long a call took an hour or more: "1h 2m" (hours, minutes). Keep it short.
ui-timeline-duration-hours = { $hours } h { $minutes } min

# A turn's running clock under a minute: "12s". Keep it short.
ui-timeline-elapsed-seconds = { $secs } s

# A turn's running clock under an hour: "3m 05s". $secs is padded to two digits. Keep it short.
ui-timeline-elapsed-minutes = { $minutes } min { $secs } s

# A turn's running clock of an hour or more: "1h 02m". $minutes is padded to two digits. Keep it short.
ui-timeline-elapsed-hours = { $hours } h { $minutes } min

# A count of tool calls in a work line: "4 tool calls".
ui-timeline-tool-calls = { $count ->
    [one] { $count } appel d’outil
   *[other] { $count } appels d’outils
}

# A count of a sub-agent's steps: "14 steps".
ui-timeline-steps = { $count ->
    [one] { $count } étape
   *[other] { $count } étapes
}

# A diff summary's head over the changed files: "3 files changed".
ui-timeline-files-changed = { $count ->
    [one] { $count } fichier modifié
   *[other] { $count } fichiers modifiés
}

# The control under a folded file grid. With exactly two files it says both.
ui-timeline-show-all-files = { $count ->
    [2] Afficher les deux fichiers
   *[other] Afficher les { $count } fichiers
}

# The chip that ends a folded diff summary's row, for the files left out: "9 more". No "+", which would read as an added-lines count. Keep it short.
ui-timeline-more-files = { $count } de plus

# The control under a file grid shown whole, which folds it again. Keep it short.
ui-timeline-show-fewer = Afficher moins

# The tooltip of a file grid's controls once it shows whole.
ui-timeline-fold-files = Replier à la première ligne

# A settled turn's work line: "Worked for 9s · 4 tool calls". $time is a stopwatch time, $calls the tool-call count.
ui-timeline-worked = Temps de travail : { $time } · { $calls }

# What failed on the way, after the work line's headline: "1 failed". Keep it short.
ui-timeline-failed = { $count } en échec

# What an image read's placeholder says while its picture is found.
ui-timeline-loading = Chargement…

# A picture's size in pixels: "1920 × 1080".
# Same as English.
ui-timeline-pixels = { $width } × { $height }

# A thinking block's line once it is done and its length isn't known.
ui-timeline-thought = Réflexion terminée

# A thinking block's line once it is done: "Thought for 12s". $time is a duration.
ui-timeline-thought-for = Réflexion de { $time }

# A sub-agent card's facts: "14 steps · 2m 11s". $steps is the step count, $time a stopwatch time.
ui-timeline-sub-agent-facts = { $steps } · { $time }

# The tooltip of the Stop button on a running Subagent's row, which stops that one alone.
ui-timeline-stop-sub-agent = Arrêter ce sous-agent

# The button on the line of a shell command that holds the turn: the command goes on beside the conversation.
ui-timeline-move-to-background = Passer en arrière-plan
# The tooltip of that button: what a press does.
ui-timeline-move-to-background-tip = La commande continue de s'exécuter et l'agent poursuit son travail.

# The task list's line: "Tasks · 3 of 7 done".
ui-timeline-tasks = Tâches · { $done } sur { $all } terminées

# A test run's line when nothing failed: "612 passed".
ui-timeline-tests-passed = { $passed } réussis

# A test run's line when some failed: "612 passed · 2 failed".
ui-timeline-tests-passed-failed = { $passed } réussis · { $failed } en échec

# A rate limit's line while it counts down: "Resets in 1:42:10". $left is the countdown clock.
ui-timeline-resets-in = Réinitialisation dans { $left }

# What an answer cut short by a stop ends with.
ui-timeline-stopped = Arrêté avant la fin.

# What a prompt on its way says under it.
ui-timeline-sending = Envoi…

# The label over a call's raw input in the plain preset. Keep it short.
ui-timeline-details = Détails

# The label over an opened call's input. Keep it short.
ui-timeline-input = Entrée

# The label over an opened call's output. Keep it short.
ui-timeline-output = Résultat

# What a call cut to its start says under it.
ui-timeline-shown-first = Affichage des 2 premiers Ko.

# A long prompt's way to the rest. Keep it short.
ui-timeline-show-more = Afficher plus

# A long prompt's way back to its start. Keep it short.
ui-timeline-show-less = Afficher moins

# The final answer's copy button. Keep it short.
ui-timeline-copy = Copier

# The final answer's copy button once pressed. Keep it short.
ui-timeline-copied = Copié

# The final answer's menu row that copies it without Markdown.
ui-timeline-copy-plain = Copier en texte brut

# The tooltip of the final answer's menu of other ways to copy.
ui-timeline-more-copy = Autres façons de copier

# A checkpoint's action, which restores the chat to it. Keep it short.
ui-timeline-restore = Restaurer

# The tooltip of Restore on a diff summary's head: what the press does to the files.
ui-timeline-restore-tip = Remettre les fichiers dans leur état d'avant ce tour

# A branchable prompt's action. Keep it short.
ui-timeline-branch = Créer une branche ici

# The tooltip of a prompt's branch action: what the press makes.
ui-timeline-branch-tip = Créer une branche ici : une nouvelle branche de session qui garde la discussion jusqu’à ce message

# The accessible description of a prompt's branch action.
ui-timeline-branch-description = Ouvre une branche de session dans un nouvel onglet, en gardant la discussion jusqu’à ce message

# Shown when a Session branch didn't open, before the reason.
ui-timeline-branch-failed = Impossible de créer une branche ici

# Asks again for a Session branch that didn't open. Keep it short.
ui-timeline-try-again = Réessayer

# The tooltip and accessible name of a control that focuses the chat tab called $title.
ui-timeline-focus-tab = Aller à { $title }
ui-timeline-open-in-tab = Ouvrir dans un onglet
ui-timeline-open-file-in-tab = Ouvrir { $path } dans un onglet

# What a Question the user left unanswered says in an answered-questions panel.
ui-timeline-no-answer = Pas de réponse

# A picture placeholder's reason when the file is gone.
ui-timeline-picture-no-file = Ce fichier n’existe pas.

# A picture placeholder's reason when the picture is past the size caps.
ui-timeline-picture-too-large = Elle est trop grande pour un aperçu.

# A picture placeholder's reason when the file doesn't decode.
ui-timeline-picture-unreadable = Impossible de la lire comme une image.

# A picture placeholder's reason when what came back was a link, not a picture.
ui-timeline-picture-not-a-picture = Ce n’est pas une image.

# A shell call's whole line while it runs: "Running git status". $target is the command's name.
ui-timeline-shell-running = Exécution de { $target }

# A shell call's whole line once done: "Ran git status". $target is the command's name.
ui-timeline-shell-ran = Exécuté : { $target }

# A shell call's whole line while it runs, when its command can't be summed up.
ui-timeline-shell-running-a-command = Exécution d’une commande

# A shell call's whole line once done, when its command can't be summed up.
ui-timeline-shell-ran-a-command = Commande exécutée
## Timeline: how the Session's tool calls, file tiles and sub-agent cards draw.

# Hover tip on an opened image read's picture preview; says what a click does.
ui-timeline-draw-open-picture = Ouvrir dans votre visionneuse d’images

# Small label over a sub-agent card's result when the sub-agent's call was refused; also over a tool line's refused result. Keep it to one word.
ui-timeline-draw-refused = Refusé

# Small label over a sub-agent card's result when the call succeeded. Keep it to one word.
ui-timeline-draw-result = Résultat

# Small label on a tool line whose call the user stopped. Keep it to one word.
ui-timeline-draw-stopped = Arrêté

# Tooltip of the chevron button on a file card that folds the first lines of the file away.
ui-timeline-draw-hide-first-lines = Masquer les premières lignes

# Tooltip of the chevron button on a file card that unfolds the first lines of the file.
ui-timeline-draw-show-first-lines = Afficher les premières lignes

# Label of the quiet button on an opened Markdown file's card while the source shows; it switches to the formatted view. Keep it short.
ui-timeline-draw-formatted = Mis en forme

# Tooltip of the "Formatted" button.
ui-timeline-draw-show-formatted = L’afficher mis en forme

# Label of the quiet button on an opened Markdown file's card while the formatted view shows; it switches to the source. Keep it short.
# Same as English.
ui-timeline-draw-source = Source

# Tooltip of the "Source" button.
ui-timeline-draw-show-source = Afficher sa source

# Muted note under a file card's first lines, saying the card shows only the start of the file.
ui-timeline-draw-showing-start = Début affiché. Ouvrez le fichier pour le lire en entier.
## Dictation: the microphone button, its status line and the speech-model download. Model picker: the composer's model chooser.

# Composer status line, before the first speech-model download. { $size } is the model's size, such as "503 MB".
ui-dictation-download-question = Télécharger le modèle vocal de { $size } ? Il reste sur cette machine.

# The speech model's name in Settings. A product name; keep it as it is.
# Same as English.
ui-dictation-model-cohere = Cohere Transcribe 2 Nano

# The line under that name: every language the model hears.
ui-dictation-model-cohere-about = Arabe, chinois, néerlandais, anglais, français, allemand, grec, italien, japonais, coréen, polonais, portugais, espagnol et vietnamien.

# The other speech model's name in Settings. "Whisper" is a product name.
# Same as English.
ui-dictation-model-whisper = Whisper base

# The line under that name.
ui-dictation-model-whisper-about = Anglais uniquement.

# Status line while a recording is transcribed.
ui-dictation-transcribing = Transcription…

# Status line while the microphone starts.
ui-dictation-starting = Démarrage du microphone…

# Tooltip of the microphone button when another composer is dictating.
ui-dictation-tip-in-use = La dictée est utilisée dans une autre zone de saisie

# Tooltip of the microphone button while recording. Enter is a key name.
ui-dictation-tip-finish = Terminer la dictée (Entrée)

# Tooltip of the microphone button while the microphone starts. Esc is a key name.
ui-dictation-tip-stop = Arrêter le microphone (Échap)

# Tooltip of the microphone button when idle.
ui-dictation-tip-dictate = Dicter

# Button in the status line that dismisses the download question; keep it short.
ui-dictation-not-now = Pas maintenant

# Button in the status line that starts the speech-model download; keep it short.
ui-dictation-download = Télécharger

# Status line while this composer downloads the speech model.
ui-dictation-downloading = Téléchargement du modèle vocal…

# Same, with progress. $progress is like "12 of 78 MB".
ui-dictation-downloading-progress = Téléchargement du modèle vocal… { $progress }

# Status line while another composer downloads the speech model.
ui-dictation-downloading-elsewhere = Un autre téléchargement du modèle vocal est en cours…

# Same, with progress. $progress is like "12 of 78 MB".
ui-dictation-downloading-elsewhere-progress = Un autre téléchargement du modèle vocal est en cours… { $progress }

# Button that stops the speech-model download; keep it short.
ui-dictation-cancel = Annuler

# Status line while recording; the elapsed time follows it.
ui-dictation-listening = Écoute

# Hint beside the recording time. Enter and Esc are key names.
ui-dictation-listening-keys = Entrée termine · Échap annule

# Tooltip of the button that closes a dictation error.
ui-dictation-close = Fermer

# Download progress in megabytes. $downloaded and $total are whole numbers.
ui-dictation-progress = { $downloaded } sur { $total } Mo

# A size in megabytes. $megabytes is a whole number.
ui-dictation-size = { $megabytes } Mo

# Model picker: placeholder of the search field.
ui-model-picker-search = Rechercher des modèles

# Model picker: tooltip of the Favorites tab in the rail.
ui-model-picker-favorites = Favoris

# Model picker: heading of the thinking-levels column.
ui-model-picker-thinking = Réflexion

# Model picker: tag on a model's default thinking level; keep it short.
ui-model-picker-default = Par défaut

# Model picker: title of the empty Favorites tab.
ui-model-picker-no-favorites = Pas encore de favoris

# Model picker: the line under the empty Favorites title.
ui-model-picker-no-favorites-line = Marquez un modèle d’une étoile pour le garder ici.

# Model picker: shown in the levels column for a model without thinking levels.
ui-model-picker-no-levels = Ce modèle n’a pas de niveaux de réflexion.

# Model picker footer: the normal-speed segment; keep it short.
# Same as English.
ui-model-picker-standard = Standard

# Model picker footer: the fast-mode segment; keep it short.
ui-model-picker-fast = Rapide

# Model picker: tooltip of an unstarred model's star.
ui-model-picker-star = Ajouter aux favoris

# Model picker: tooltip of a starred model's star.
ui-model-picker-unstar = Retirer des favoris

# Model picker: a Harness tab with no models yet. $harness is the Harness name.
ui-model-picker-no-models = Les modèles de { $harness } apparaissent dès son démarrage

# Model picker: the list when the search matches nothing. $query is what the user typed.
ui-model-picker-no-match = Aucun modèle ne correspond à « { $query } »
## Shared parts: Markdown chrome (charts, pictures, tables, code), command boxes, dialogs, composer frame

# Under a chart block whose JSON could not be drawn.
ui-markdown-chart-undrawn = Impossible de dessiner ce graphique.

# Chart toolbar button that switches to the numbers as a table; keep it short.
ui-markdown-chart-view-data = Voir les données

# Tooltip of the "View data" button.
ui-markdown-chart-view-data-tip = Afficher les chiffres sous forme de tableau

# Chart toolbar button, shown while the table is open, that goes back to the chart; keep it short.
ui-markdown-chart-view-chart = Voir le graphique

# Tooltip of the "View chart" button.
ui-markdown-chart-view-chart-tip = Réafficher le graphique

# Tooltip of the chart's copy button: copies the chart's numbers.
ui-markdown-chart-copy-data = Copier les données

# Tooltip of the chart's copy button right after it copied.
ui-markdown-chart-copied = Copié

# Button on a picture placeholder that loads a picture from the web; keep it short.
ui-markdown-picture-load-image = Charger l’image

# Placeholder text while a picture is on its way.
ui-markdown-picture-loading = Chargement…

# Tooltip of the play button over a video preview: opens the video in the user's player.
ui-markdown-picture-play = Lire dans votre lecteur vidéo

# Tooltip of a picture preview: opens the file in the user's image viewer.
ui-markdown-picture-open = Ouvrir dans votre visionneuse d’images

# Placeholder reason when the app draws no pictures from the web or files.
ui-markdown-media-not-shown = Les images ne s’affichent pas encore ici.

# Tooltip of a table's copy button right after it copied.
ui-markdown-table-copied = Copié

# Tooltip of a table's copy button: copies the table as Markdown.
ui-markdown-table-copy = Copier le tableau

# Label and tooltip of a code block's copy button right after it copied; keep it short.
ui-markdown-code-copied = Copié

# Tooltip of a code block's copy button.
ui-markdown-code-copy = Copier le code

# Tooltip of the copy icon inside a box that holds a terminal command.
ui-commands-copy-command = Copier la commande

# Tooltip of the copy icon inside a box that holds a short code, such as a one-time sign-in code.
ui-commands-copy-code = Copier le code

# Italic note under a warning when a question was left without an answer.
ui-parts-no-answer = Pas de réponse

# Tooltip of a dialog's close button.
ui-dialog-close = Fermer

# Hint the composer frame shows while files are dragged over it.
ui-composer-drop = Déposez les fichiers ici pour les joindre

# Text of a dialog's Cancel button. Keep it short.
ui-dialog-cancel = Annuler

# A Connector's setting: the agent uses it. Keep it short.
ui-setting-allowed = Autorisé

# A Connector's setting: every call asks first. Keep it short.
ui-setting-ask-first = Demander d'abord

# A Connector's setting: the agent doesn't get it. Keep it short.
ui-setting-off = Désactivé

# The Sandboxed Access level's name. Keep it short.
ui-access-sandboxed = En bac à sable

# The Folder access Access level's name. Keep it short.
ui-access-folder-access = Accès au dossier

# The Home access Access level's name. Keep it short.
ui-access-home-access = Accès au dossier personnel

# The Full access Access level's name. Keep it short.
ui-access-full-access = Accès complet

# The Browser control Grant's name. Keep it short.
ui-grant-browser-control = Contrôle du navigateur

# The Computer use Grant's name. Keep it short.
ui-grant-computer-use = Utilisation de l'ordinateur

# A thinking level's name: Low. Keep it short.
ui-thinking-low = Faible

# A thinking level's name: Medium. Keep it short.
ui-thinking-medium = Moyen

# A thinking level's name: High. Keep it short.
ui-thinking-high = Élevé

# A thinking level's name: Extra high. Keep it short.
ui-thinking-extra-high = Très élevé

# A thinking level's name: Max. Keep it short.
# Same as English.
ui-thinking-max = Max

## About's trade mark row.

# The row's label in About. Keep it short.
ui-trade-mark-label = Marque

# The row's value. $number is the mark's number in the EU register, $owner its owner's name. Name the EU, and never use the ® symbol.
ui-trade-mark-notice = Ensemblr est une marque de l’Union européenne (n° { $number }) enregistrée au nom de { $owner }.

# Why signing in to Claude Code failed. `claude auth login` is a command: keep it as it is.
# Its program, $program, is in none of the $directories directories searched.
ui-claude-sign-in-not-found = { $directories ->
    [one] { $program } est introuvable dans { $directories } répertoire.
   *[other] { $program } est introuvable dans { $directories } répertoires.
}
# Its program, the file $program, couldn't be started. $detail is the system's own message.
ui-claude-sign-in-not-launched = Impossible d'exécuter { $program } : { $detail }
# It ended with an exit code, having printed $said last.
ui-claude-sign-in-exited-saying = La connexion n'a pas abouti. Réessayez. (claude auth login, code de sortie { $code } : { $said })
# It ended with an exit code and printed nothing.
ui-claude-sign-in-exited = La connexion n'a pas abouti. Réessayez. (claude auth login, code de sortie { $code })
# It was stopped, having printed $said last.
ui-claude-sign-in-stopped-saying = La connexion n'a pas abouti. Réessayez. (claude auth login a été arrêté : { $said })
# It was stopped and had printed nothing.
ui-claude-sign-in-stopped = La connexion n'a pas abouti. Réessayez. (claude auth login a été arrêté)
# Nobody finished in the browser in time.
ui-claude-sign-in-timed-out = { $minutes ->
    [one] Personne n'a terminé la connexion en { $minutes } minute, l'attente a donc pris fin.
   *[other] Personne n'a terminé la connexion en { $minutes } minutes, l'attente a donc pris fin.
}
# Ensemblr can't tell how it ended. $detail is the system's own message.
ui-claude-sign-in-lost-track = L'état de la connexion n'est plus connu : { $detail }
