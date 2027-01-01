## The timeline: durations, counts, the work line, an answer's actions, picture placeholders and shell lines.

# A call that waits for the user's answer, beside its diamond. Keep it short.
ui-timeline-waiting-for-you = Wartet auf Sie

# How long a call took, under a second: less than a tenth of a second. "s" is seconds. Keep it short.
ui-timeline-duration-under-a-tenth = <0,1 s

# How long a call took under ten seconds, one decimal: "0.4s". $secs is whole seconds, $tenth one digit. Keep it short.
ui-timeline-duration-tenths = { $secs },{ $tenth } s

# How long a call took under a minute: "12s". Keep it short.
ui-timeline-duration-seconds = { $secs } s

# How long a call took under an hour: "2m 11s" (minutes, seconds). Keep it short.
ui-timeline-duration-minutes = { $minutes } min { $secs } s

# How long a call took an hour or more: "1h 2m" (hours, minutes). Keep it short.
ui-timeline-duration-hours = { $hours } Std. { $minutes } min

# A turn's running clock under a minute: "12s". Keep it short.
ui-timeline-elapsed-seconds = { $secs } s

# A turn's running clock under an hour: "3m 05s". $secs is padded to two digits. Keep it short.
ui-timeline-elapsed-minutes = { $minutes } min { $secs } s

# A turn's running clock of an hour or more: "1h 02m". $minutes is padded to two digits. Keep it short.
ui-timeline-elapsed-hours = { $hours } Std. { $minutes } min

# A count of tool calls in a work line: "4 tool calls".
ui-timeline-tool-calls = { $count ->
    [one] { $count } Werkzeugaufruf
   *[other] { $count } Werkzeugaufrufe
}

# A count of a sub-agent's steps: "14 steps".
ui-timeline-steps = { $count ->
    [one] { $count } Schritt
   *[other] { $count } Schritte
}

# A diff summary's head over the changed files: "3 files changed".
ui-timeline-files-changed = { $count ->
    [one] { $count } Datei geändert
   *[other] { $count } Dateien geändert
}

# The control under a folded file grid. With exactly two files it says both.
ui-timeline-show-all-files = { $count ->
    [2] Beide Dateien zeigen
   *[other] Alle { $count } Dateien zeigen
}

# The chip that ends a folded diff summary's row, for the files left out: "9 more". No "+", which would read as an added-lines count. Keep it short.
ui-timeline-more-files = { $count } weitere

# The control under a file grid shown whole, which folds it again. Keep it short.
ui-timeline-show-fewer = Weniger zeigen

# The tooltip of a file grid's controls once it shows whole.
ui-timeline-fold-files = Nur erste Zeile zeigen

# A settled turn's work line: "Worked for 9s · 4 tool calls". $time is a stopwatch time, $calls the tool-call count.
ui-timeline-worked = Gearbeitet: { $time } · { $calls }

# What failed on the way, after the work line's headline: "1 failed". Keep it short.
ui-timeline-failed = { $count } fehlgeschlagen

# What an image read's placeholder says while its picture is found.
ui-timeline-loading = Lädt…

# A picture's size in pixels: "1920 × 1080".
# Same as English.
ui-timeline-pixels = { $width } × { $height }

# A thinking block's line once it is done and its length isn't known.
ui-timeline-thought = Nachgedacht

# A thinking block's line once it is done: "Thought for 12s". $time is a duration.
ui-timeline-thought-for = { $time } nachgedacht

# A sub-agent card's facts: "14 steps · 2m 11s". $steps is the step count, $time a stopwatch time.
# Same as English.
ui-timeline-sub-agent-facts = { $steps } · { $time }

# The tooltip of the Stop button on a running Subagent's row, which stops that one alone.
ui-timeline-stop-sub-agent = Diesen Subagent stoppen

# The button on the line of a shell command that holds the turn: the command goes on beside the conversation.
ui-timeline-move-to-background = In den Hintergrund verschieben
# The tooltip of that button: what a press does.
ui-timeline-move-to-background-tip = Der Befehl läuft weiter und der Agent fährt fort.

# The task list's line: "Tasks · 3 of 7 done".
ui-timeline-tasks = Aufgaben · { $done } von { $all } erledigt

# A test run's line when nothing failed: "612 passed".
ui-timeline-tests-passed = { $passed } bestanden

# A test run's line when some failed: "612 passed · 2 failed".
ui-timeline-tests-passed-failed = { $passed } bestanden · { $failed } fehlgeschlagen

# A rate limit's line while it counts down: "Resets in 1:42:10". $left is the countdown clock.
ui-timeline-resets-in = Zurückgesetzt in { $left }

# What an answer cut short by a stop ends with.
ui-timeline-stopped = Vor dem Ende gestoppt.

# What a prompt on its way says under it.
ui-timeline-sending = Wird gesendet…

# The label over a call's raw input in the plain preset. Keep it short.
# Same as English.
ui-timeline-details = Details

# The label over an opened call's input. Keep it short.
ui-timeline-input = Eingabe

# The label over an opened call's output. Keep it short.
ui-timeline-output = Ausgabe

# What a call cut to its start says under it.
ui-timeline-shown-first = Zeigt die ersten 2 KB.

# A long prompt's way to the rest. Keep it short.
ui-timeline-show-more = Mehr zeigen

# A long prompt's way back to its start. Keep it short.
ui-timeline-show-less = Weniger zeigen

# The final answer's copy button. Keep it short.
ui-timeline-copy = Kopieren

# The final answer's copy button once pressed. Keep it short.
ui-timeline-copied = Kopiert

# The final answer's menu row that copies it without Markdown.
ui-timeline-copy-plain = Als Klartext kopieren

# The tooltip of the final answer's menu of other ways to copy.
ui-timeline-more-copy = Weitere Kopierarten

# A checkpoint's action, which restores the chat to it. Keep it short.
ui-timeline-restore = Wiederherstellen

# The tooltip of Restore on a diff summary's head: what the press does to the files.
ui-timeline-restore-tip = Dateien auf den Stand vor diesem Turn zurücksetzen

# A branchable prompt's action. Keep it short.
ui-timeline-branch = Hier verzweigen

# The tooltip of a prompt's branch action: what the press makes.
ui-timeline-branch-tip = Hier verzweigen: ein neuer Sitzungs-Branch, der den Chat bis zu diesem Prompt behält

# The accessible description of a prompt's branch action.
ui-timeline-branch-description = Öffnet einen Sitzungs-Branch in einem neuen Tab und behält den Chat bis zu diesem Prompt

# Shown when a Session branch didn't open, before the reason.
ui-timeline-branch-failed = Verzweigen fehlgeschlagen

# Asks again for a Session branch that didn't open. Keep it short.
ui-timeline-try-again = Erneut versuchen

# The tooltip and accessible name of a control that focuses the chat tab called $title.
ui-timeline-focus-tab = Zu { $title }
ui-timeline-open-in-tab = In einem Tab öffnen
ui-timeline-open-file-in-tab = { $path } in einem Tab öffnen

# What a Question the user left unanswered says in an answered-questions panel.
ui-timeline-no-answer = Keine Antwort

# A picture placeholder's reason when the file is gone.
ui-timeline-picture-no-file = Diese Datei gibt es nicht.

# A picture placeholder's reason when the picture is past the size caps.
ui-timeline-picture-too-large = Zu groß für eine Vorschau.

# A picture placeholder's reason when the file doesn't decode.
ui-timeline-picture-unreadable = Konnte nicht als Bild gelesen werden.

# A picture placeholder's reason when what came back was a link, not a picture.
ui-timeline-picture-not-a-picture = Es ist kein Bild.

# A shell call's whole line while it runs: "Running git status". $target is the command's name.
ui-timeline-shell-running = Führt { $target } aus

# A shell call's whole line once done: "Ran git status". $target is the command's name.
ui-timeline-shell-ran = { $target } ausgeführt

# A shell call's whole line while it runs, when its command can't be summed up.
ui-timeline-shell-running-a-command = Führt einen Befehl aus

# A shell call's whole line once done, when its command can't be summed up.
ui-timeline-shell-ran-a-command = Befehl ausgeführt
## Timeline: how the Session's tool calls, file tiles and sub-agent cards draw.

# Hover tip on an opened image read's picture preview; says what a click does.
ui-timeline-draw-open-picture = In Ihrem Bildbetrachter öffnen

# Small label over a sub-agent card's result when the sub-agent's call was refused; also over a tool line's refused result. Keep it to one word.
ui-timeline-draw-refused = Abgelehnt

# Small label over a sub-agent card's result when the call succeeded. Keep it to one word.
ui-timeline-draw-result = Ergebnis

# Small label on a tool line whose call the user stopped. Keep it to one word.
ui-timeline-draw-stopped = Gestoppt

# Tooltip of the chevron button on a file card that folds the first lines of the file away.
ui-timeline-draw-hide-first-lines = Erste Zeilen ausblenden

# Tooltip of the chevron button on a file card that unfolds the first lines of the file.
ui-timeline-draw-show-first-lines = Erste Zeilen anzeigen

# Label of the quiet button on an opened Markdown file's card while the source shows; it switches to the formatted view. Keep it short.
ui-timeline-draw-formatted = Formatiert

# Tooltip of the "Formatted" button.
ui-timeline-draw-show-formatted = Formatiert anzeigen

# Label of the quiet button on an opened Markdown file's card while the formatted view shows; it switches to the source. Keep it short.
ui-timeline-draw-source = Quelltext

# Tooltip of the "Source" button.
ui-timeline-draw-show-source = Quelltext anzeigen

# Muted note under a file card's first lines, saying the card shows only the start of the file.
ui-timeline-draw-showing-start = Zeigt den Anfang. Öffnen Sie die Datei, um alles zu lesen.
## Dictation: the microphone button, its status line and the speech-model download. Model picker: the composer's model chooser.

# Composer status line, before the first speech-model download. { $size } is the model's size, such as "503 MB".
ui-dictation-download-question = Sprachmodell laden ({ $size })? Es bleibt auf diesem Rechner.

# The speech model's name in Settings. A product name; keep it as it is.
# Same as English.
ui-dictation-model-cohere = Cohere Transcribe 2 Nano

# The line under that name: every language the model hears.
ui-dictation-model-cohere-about = Arabisch, Chinesisch, Niederländisch, Englisch, Französisch, Deutsch, Griechisch, Italienisch, Japanisch, Koreanisch, Polnisch, Portugiesisch, Spanisch und Vietnamesisch.

# The other speech model's name in Settings. "Whisper" is a product name.
# Same as English.
ui-dictation-model-whisper = Whisper base

# The line under that name.
ui-dictation-model-whisper-about = Nur Englisch.

# Status line while a recording is transcribed.
ui-dictation-transcribing = Wird transkribiert…

# Status line while the microphone starts.
ui-dictation-starting = Mikrofon startet…

# Tooltip of the microphone button when another composer is dictating.
ui-dictation-tip-in-use = Das Diktat wird in einem anderen Eingabefeld genutzt

# Tooltip of the microphone button while recording. Enter is a key name.
ui-dictation-tip-finish = Diktat beenden (Eingabe)

# Tooltip of the microphone button while the microphone starts. Esc is a key name.
ui-dictation-tip-stop = Mikrofon stoppen (Esc)

# Tooltip of the microphone button when idle.
ui-dictation-tip-dictate = Diktieren

# Button in the status line that dismisses the download question; keep it short.
ui-dictation-not-now = Nicht jetzt

# Button in the status line that starts the speech-model download; keep it short.
ui-dictation-download = Laden

# Status line while this composer downloads the speech model.
ui-dictation-downloading = Sprachmodell wird geladen…

# Same, with progress. $progress is like "12 of 78 MB".
ui-dictation-downloading-progress = Sprachmodell wird geladen… { $progress }

# Status line while another composer downloads the speech model.
ui-dictation-downloading-elsewhere = Ein anderer Download des Sprachmodells läuft…

# Same, with progress. $progress is like "12 of 78 MB".
ui-dictation-downloading-elsewhere-progress = Ein anderer Download des Sprachmodells läuft… { $progress }

# Button that stops the speech-model download; keep it short.
ui-dictation-cancel = Abbrechen

# Status line while recording; the elapsed time follows it.
ui-dictation-listening = Hört zu

# Hint beside the recording time. Enter and Esc are key names.
ui-dictation-listening-keys = Eingabe beendet · Esc bricht ab

# Tooltip of the button that closes a dictation error.
ui-dictation-close = Schließen

# Download progress in megabytes. $downloaded and $total are whole numbers.
ui-dictation-progress = { $downloaded } von { $total } MB

# A size in megabytes. $megabytes is a whole number.
# Same as English.
ui-dictation-size = { $megabytes } MB

# Model picker: placeholder of the search field.
ui-model-picker-search = Modelle suchen

# Model picker: tooltip of the Favorites tab in the rail.
ui-model-picker-favorites = Favoriten

# Model picker: heading of the thinking-levels column.
ui-model-picker-thinking = Denken

# Model picker: tag on a model's default thinking level; keep it short.
ui-model-picker-default = Standard

# Model picker: title of the empty Favorites tab.
ui-model-picker-no-favorites = Noch keine Favoriten

# Model picker: the line under the empty Favorites title.
ui-model-picker-no-favorites-line = Markieren Sie ein Modell mit dem Stern, um es hier zu behalten.

# Model picker: shown in the levels column for a model without thinking levels.
ui-model-picker-no-levels = Dieses Modell hat keine Denkstufen.

# Model picker footer: the normal-speed segment; keep it short.
# Same as English.
ui-model-picker-standard = Standard

# Model picker footer: the fast-mode segment; keep it short.
ui-model-picker-fast = Schnell

# Model picker: tooltip of an unstarred model's star.
ui-model-picker-star = Zu Favoriten hinzufügen

# Model picker: tooltip of a starred model's star.
ui-model-picker-unstar = Aus Favoriten entfernen

# Model picker: a Harness tab with no models yet. $harness is the Harness name.
ui-model-picker-no-models = Die Modelle von { $harness } erscheinen nach dem Start

# Model picker: the list when the search matches nothing. $query is what the user typed.
ui-model-picker-no-match = Kein Modell passt zu „{ $query }“
## Shared parts: Markdown chrome (charts, pictures, tables, code), command boxes, dialogs, composer frame

# Under a chart block whose JSON could not be drawn.
ui-markdown-chart-undrawn = Dieses Diagramm konnte nicht gezeichnet werden.

# Chart toolbar button that switches to the numbers as a table; keep it short.
ui-markdown-chart-view-data = Daten ansehen

# Tooltip of the "View data" button.
ui-markdown-chart-view-data-tip = Die Zahlen als Tabelle zeigen

# Chart toolbar button, shown while the table is open, that goes back to the chart; keep it short.
ui-markdown-chart-view-chart = Diagramm ansehen

# Tooltip of the "View chart" button.
ui-markdown-chart-view-chart-tip = Das Diagramm wieder zeigen

# Tooltip of the chart's copy button: copies the chart's numbers.
ui-markdown-chart-copy-data = Daten kopieren

# Tooltip of the chart's copy button right after it copied.
ui-markdown-chart-copied = Kopiert

# Button on a picture placeholder that loads a picture from the web; keep it short.
ui-markdown-picture-load-image = Bild laden

# Placeholder text while a picture is on its way.
ui-markdown-picture-loading = Lädt…

# Tooltip of the play button over a video preview: opens the video in the user's player.
ui-markdown-picture-play = In Ihrem Videoplayer abspielen

# Tooltip of a picture preview: opens the file in the user's image viewer.
ui-markdown-picture-open = In Ihrem Bildbetrachter öffnen

# Placeholder reason when the app draws no pictures from the web or files.
ui-markdown-media-not-shown = Bilder werden hier noch nicht angezeigt.

# Tooltip of a table's copy button right after it copied.
ui-markdown-table-copied = Kopiert

# Tooltip of a table's copy button: copies the table as Markdown.
ui-markdown-table-copy = Tabelle kopieren

# Label and tooltip of a code block's copy button right after it copied; keep it short.
ui-markdown-code-copied = Kopiert

# Tooltip of a code block's copy button.
ui-markdown-code-copy = Code kopieren

# Tooltip of the copy icon inside a box that holds a terminal command.
ui-commands-copy-command = Befehl kopieren

# Tooltip of the copy icon inside a box that holds a short code, such as a one-time sign-in code.
ui-commands-copy-code = Code kopieren

# Italic note under a warning when a question was left without an answer.
ui-parts-no-answer = Keine Antwort

# Tooltip of a dialog's close button.
ui-dialog-close = Schließen

# Hint the composer frame shows while files are dragged over it.
ui-composer-drop = Zum Anhängen ablegen

# Text of a dialog's Cancel button. Keep it short.
ui-dialog-cancel = Abbrechen

# A Connector's setting: the agent uses it. Keep it short.
ui-setting-allowed = Erlaubt

# A Connector's setting: every call asks first. Keep it short.
ui-setting-ask-first = Erst fragen

# A Connector's setting: the agent doesn't get it. Keep it short.
ui-setting-off = Aus

# The Sandboxed Access level's name. Keep it short.
ui-access-sandboxed = Abgeschirmt

# The Folder access Access level's name. Keep it short.
ui-access-folder-access = Ordnerzugriff

# The Home access Access level's name. Keep it short.
ui-access-home-access = Home-Zugriff

# The Full access Access level's name. Keep it short.
ui-access-full-access = Vollzugriff

# The Browser control Grant's name. Keep it short.
ui-grant-browser-control = Browsersteuerung

# The Computer use Grant's name. Keep it short.
ui-grant-computer-use = Computersteuerung

# A thinking level's name: Low. Keep it short.
ui-thinking-low = Niedrig

# A thinking level's name: Medium. Keep it short.
ui-thinking-medium = Mittel

# A thinking level's name: High. Keep it short.
ui-thinking-high = Hoch

# A thinking level's name: Extra high. Keep it short.
ui-thinking-extra-high = Sehr hoch

# A thinking level's name: Max. Keep it short.
ui-thinking-max = Maximal

## About's trade mark row.

# The row's label in About. Keep it short.
ui-trade-mark-label = Marke

# The row's value. $number is the mark's number in the EU register, $owner its owner's name. Name the EU, and never use the ® symbol.
ui-trade-mark-notice = Ensemblr ist eine eingetragene Unionsmarke (Nr. { $number }) von { $owner }.

# Why signing in to Claude Code failed. `claude auth login` is a command: keep it as it is.
# Its program, $program, is in none of the $directories directories searched.
ui-claude-sign-in-not-found = { $directories ->
    [one] { $program } wurde in { $directories } Verzeichnis nicht gefunden.
   *[other] { $program } wurde in { $directories } Verzeichnissen nicht gefunden.
}
# Its program, the file $program, couldn't be started. $detail is the system's own message.
ui-claude-sign-in-not-launched = { $program } konnte nicht ausgeführt werden: { $detail }
# It ended with an exit code, having printed $said last.
ui-claude-sign-in-exited-saying = Die Anmeldung wurde nicht abgeschlossen. Versuchen Sie es erneut. (claude auth login, Exit-Code { $code }: { $said })
# It ended with an exit code and printed nothing.
ui-claude-sign-in-exited = Die Anmeldung wurde nicht abgeschlossen. Versuchen Sie es erneut. (claude auth login, Exit-Code { $code })
# It was stopped, having printed $said last.
ui-claude-sign-in-stopped-saying = Die Anmeldung wurde nicht abgeschlossen. Versuchen Sie es erneut. (claude auth login wurde beendet: { $said })
# It was stopped and had printed nothing.
ui-claude-sign-in-stopped = Die Anmeldung wurde nicht abgeschlossen. Versuchen Sie es erneut. (claude auth login wurde beendet)
# Nobody finished in the browser in time.
ui-claude-sign-in-timed-out = { $minutes ->
    [one] Die Anmeldung wurde nicht innerhalb von { $minutes } Minute abgeschlossen und wartet nicht länger.
   *[other] Die Anmeldung wurde nicht innerhalb von { $minutes } Minuten abgeschlossen und wartet nicht länger.
}
# Ensemblr can't tell how it ended. $detail is the system's own message.
ui-claude-sign-in-lost-track = Der Stand der Anmeldung ist nicht mehr bekannt: { $detail }
