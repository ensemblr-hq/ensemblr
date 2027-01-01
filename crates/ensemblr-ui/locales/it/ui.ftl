## The timeline: durations, counts, the work line, an answer's actions, picture placeholders and shell lines.

# A call that waits for the user's answer, beside its diamond. Keep it short.
ui-timeline-waiting-for-you = In attesa di te

# How long a call took, under a second: less than a tenth of a second. "s" is seconds. Keep it short.
ui-timeline-duration-under-a-tenth = <0,1 s

# How long a call took under ten seconds, one decimal: "0.4s". $secs is whole seconds, $tenth one digit. Keep it short.
ui-timeline-duration-tenths = { $secs },{ $tenth } s

# How long a call took under a minute: "12s". Keep it short.
ui-timeline-duration-seconds = { $secs } s

# How long a call took under an hour: "2m 11s" (minutes, seconds). Keep it short.
ui-timeline-duration-minutes = { $minutes } min { $secs } s

# How long a call took an hour or more: "1h 2m" (hours, minutes). Keep it short.
ui-timeline-duration-hours = { $hours } h { $minutes } min

# A turn's running clock under a minute: "12s". Keep it short.
ui-timeline-elapsed-seconds = { $secs } s

# A turn's running clock under an hour: "3m 05s". $secs is padded to two digits. Keep it short.
ui-timeline-elapsed-minutes = { $minutes } min { $secs } s

# A turn's running clock of an hour or more: "1h 02m". $minutes is padded to two digits. Keep it short.
ui-timeline-elapsed-hours = { $hours } h { $minutes } min

# A count of tool calls in a work line: "4 tool calls".
ui-timeline-tool-calls = { $count ->
    [one] { $count } chiamata a uno strumento
   *[other] { $count } chiamate a strumenti
}

# A count of a sub-agent's steps: "14 steps".
ui-timeline-steps = { $count ->
    [one] { $count } passaggio
   *[other] { $count } passaggi
}

# A diff summary's head over the changed files: "3 files changed".
ui-timeline-files-changed = { $count ->
    [one] { $count } file modificato
   *[other] { $count } file modificati
}

# The control under a folded file grid. With exactly two files it says both.
ui-timeline-show-all-files = { $count ->
    [2] Mostra entrambi i file
   *[other] Mostra tutti i { $count } file
}

# The chip that ends a folded diff summary's row, for the files left out: "9 more". No "+", which would read as an added-lines count. Keep it short.
ui-timeline-more-files = { $count } in più

# The control under a file grid shown whole, which folds it again. Keep it short.
ui-timeline-show-fewer = Mostra meno

# The tooltip of a file grid's controls once it shows whole.
ui-timeline-fold-files = Comprimi alla prima riga

# A settled turn's work line: "Worked for 9s · 4 tool calls". $time is a stopwatch time, $calls the tool-call count.
ui-timeline-worked = Ha lavorato per { $time } · { $calls }

# What failed on the way, after the work line's headline: "1 failed". Keep it short.
ui-timeline-failed = { $count } con errori

# What an image read's placeholder says while its picture is found.
ui-timeline-loading = Caricamento…

# A picture's size in pixels: "1920 × 1080".
# Same as English.
ui-timeline-pixels = { $width } × { $height }

# A thinking block's line once it is done and its length isn't known.
ui-timeline-thought = Ragionamento

# A thinking block's line once it is done: "Thought for 12s". $time is a duration.
ui-timeline-thought-for = Ha ragionato per { $time }

# A sub-agent card's facts: "14 steps · 2m 11s". $steps is the step count, $time a stopwatch time.
# Same as English.
ui-timeline-sub-agent-facts = { $steps } · { $time }

# The tooltip of the Stop button on a running Subagent's row, which stops that one alone.
ui-timeline-stop-sub-agent = Interrompi questo sottoagente

# The button on the line of a shell command that holds the turn: the command goes on beside the conversation.
ui-timeline-move-to-background = Sposta in background
# The tooltip of that button: what a press does.
ui-timeline-move-to-background-tip = Il comando resta in esecuzione e l’agente prosegue.

# The task list's line: "Tasks · 3 of 7 done".
ui-timeline-tasks = Attività · { $done } di { $all } completate

# A test run's line when nothing failed: "612 passed".
ui-timeline-tests-passed = { $passed } riusciti

# A test run's line when some failed: "612 passed · 2 failed".
ui-timeline-tests-passed-failed = { $passed } riusciti · { $failed } non riusciti

# A rate limit's line while it counts down: "Resets in 1:42:10". $left is the countdown clock.
ui-timeline-resets-in = Si azzera tra { $left }

# What an answer cut short by a stop ends with.
ui-timeline-stopped = Interrotto prima del completamento.

# What a prompt on its way says under it.
ui-timeline-sending = Invio…

# The label over a call's raw input in the plain preset. Keep it short.
ui-timeline-details = Dettagli

# The label over an opened call's input. Keep it short.
# Same as English.
ui-timeline-input = Input

# The label over an opened call's output. Keep it short.
# Same as English.
ui-timeline-output = Output

# What a call cut to its start says under it.
ui-timeline-shown-first = Visualizzazione dei primi 2 KB.

# A long prompt's way to the rest. Keep it short.
ui-timeline-show-more = Mostra di più

# A long prompt's way back to its start. Keep it short.
ui-timeline-show-less = Mostra di meno

# The final answer's copy button. Keep it short.
ui-timeline-copy = Copia

# The final answer's copy button once pressed. Keep it short.
ui-timeline-copied = Copiato

# The final answer's menu row that copies it without Markdown.
ui-timeline-copy-plain = Copia come testo semplice

# The tooltip of the final answer's menu of other ways to copy.
ui-timeline-more-copy = Altre opzioni di copia

# A checkpoint's action, which restores the chat to it. Keep it short.
ui-timeline-restore = Ripristina

# The tooltip of Restore on a diff summary's head: what the press does to the files.
ui-timeline-restore-tip = Riporta i file a com'erano prima del turno

# A branchable prompt's action. Keep it short.
ui-timeline-branch = Crea branch da qui

# The tooltip of a prompt's branch action: what the press makes.
ui-timeline-branch-tip = Crea branch da qui: un nuovo branch della sessione che conserva la chat fino a questo prompt

# The accessible description of a prompt's branch action.
ui-timeline-branch-description = Apre un branch della sessione in una nuova scheda e conserva la chat fino a questo prompt

# Shown when a Session branch didn't open, before the reason.
ui-timeline-branch-failed = Impossibile creare un branch da qui

# Asks again for a Session branch that didn't open. Keep it short.
ui-timeline-try-again = Riprova

# The tooltip and accessible name of a control that focuses the chat tab called $title.
ui-timeline-focus-tab = Vai a { $title }
ui-timeline-open-in-tab = Apri in una scheda
ui-timeline-open-file-in-tab = Apri { $path } in una scheda

# What a Question the user left unanswered says in an answered-questions panel.
ui-timeline-no-answer = Nessuna risposta

# A picture placeholder's reason when the file is gone.
ui-timeline-picture-no-file = Il file non esiste.

# A picture placeholder's reason when the picture is past the size caps.
ui-timeline-picture-too-large = Il file è troppo grande per l’anteprima.

# A picture placeholder's reason when the file doesn't decode.
ui-timeline-picture-unreadable = Impossibile leggere il file come immagine.

# A picture placeholder's reason when what came back was a link, not a picture.
ui-timeline-picture-not-a-picture = Il file non è un’immagine.

# A shell call's whole line while it runs: "Running git status". $target is the command's name.
ui-timeline-shell-running = Esecuzione di { $target }

# A shell call's whole line once done: "Ran git status". $target is the command's name.
ui-timeline-shell-ran = Eseguito { $target }

# A shell call's whole line while it runs, when its command can't be summed up.
ui-timeline-shell-running-a-command = Esecuzione di un comando

# A shell call's whole line once done, when its command can't be summed up.
ui-timeline-shell-ran-a-command = Comando eseguito
## Timeline: how the Session's tool calls, file tiles and sub-agent cards draw.

# Hover tip on an opened image read's picture preview; says what a click does.
ui-timeline-draw-open-picture = Apri nel visualizzatore di immagini

# Small label over a sub-agent card's result when the sub-agent's call was refused; also over a tool line's refused result. Keep it to one word.
ui-timeline-draw-refused = Rifiutato

# Small label over a sub-agent card's result when the call succeeded. Keep it to one word.
ui-timeline-draw-result = Risultato

# Small label on a tool line whose call the user stopped. Keep it to one word.
ui-timeline-draw-stopped = Interrotto

# Tooltip of the chevron button on a file card that folds the first lines of the file away.
ui-timeline-draw-hide-first-lines = Nascondi le prime righe

# Tooltip of the chevron button on a file card that unfolds the first lines of the file.
ui-timeline-draw-show-first-lines = Mostra le prime righe

# Label of the quiet button on an opened Markdown file's card while the source shows; it switches to the formatted view. Keep it short.
ui-timeline-draw-formatted = Formattato

# Tooltip of the "Formatted" button.
ui-timeline-draw-show-formatted = Mostra il contenuto formattato

# Label of the quiet button on an opened Markdown file's card while the formatted view shows; it switches to the source. Keep it short.
ui-timeline-draw-source = Sorgente

# Tooltip of the "Source" button.
ui-timeline-draw-show-source = Mostra il sorgente

# Muted note under a file card's first lines, saying the card shows only the start of the file.
ui-timeline-draw-showing-start = L’anteprima mostra l’inizio. Apri il file per leggerlo tutto.
## Dictation: the microphone button, its status line and the speech-model download. Model picker: the composer's model chooser.

# Composer status line, before the first speech-model download. { $size } is the model's size, such as "503 MB".
ui-dictation-download-question = Scaricare il modello vocale da { $size }? Rimane su questa macchina.

# The speech model's name in Settings. A product name; keep it as it is.
# Same as English.
ui-dictation-model-cohere = Cohere Transcribe 2 Nano

# The line under that name: every language the model hears.
ui-dictation-model-cohere-about = Arabo, cinese, olandese, inglese, francese, tedesco, greco, italiano, giapponese, coreano, polacco, portoghese, spagnolo e vietnamita.

# The other speech model's name in Settings. "Whisper" is a product name.
# Same as English.
ui-dictation-model-whisper = Whisper base

# The line under that name.
ui-dictation-model-whisper-about = Solo inglese.

# Status line while a recording is transcribed.
ui-dictation-transcribing = Trascrizione…

# Status line while the microphone starts.
ui-dictation-starting = Avvio del microfono…

# Tooltip of the microphone button when another composer is dictating.
ui-dictation-tip-in-use = La dettatura è in uso in un altro campo di composizione

# Tooltip of the microphone button while recording. Enter is a key name.
ui-dictation-tip-finish = Termina la dettatura (Invio)

# Tooltip of the microphone button while the microphone starts. Esc is a key name.
ui-dictation-tip-stop = Spegni il microfono (Esc)

# Tooltip of the microphone button when idle.
ui-dictation-tip-dictate = Detta

# Button in the status line that dismisses the download question; keep it short.
ui-dictation-not-now = Ora no

# Button in the status line that starts the speech-model download; keep it short.
ui-dictation-download = Scarica

# Status line while this composer downloads the speech model.
ui-dictation-downloading = Download del modello vocale…

# Same, with progress. $progress is like "12 of 78 MB".
ui-dictation-downloading-progress = Download del modello vocale… { $progress }

# Status line while another composer downloads the speech model.
ui-dictation-downloading-elsewhere = È già in corso un download del modello vocale…

# Same, with progress. $progress is like "12 of 78 MB".
ui-dictation-downloading-elsewhere-progress = È già in corso un download del modello vocale… { $progress }

# Button that stops the speech-model download; keep it short.
ui-dictation-cancel = Annulla

# Status line while recording; the elapsed time follows it.
ui-dictation-listening = In ascolto

# Hint beside the recording time. Enter and Esc are key names.
ui-dictation-listening-keys = Invio per terminare · Esc per annullare

# Tooltip of the button that closes a dictation error.
ui-dictation-close = Chiudi

# Download progress in megabytes. $downloaded and $total are whole numbers.
ui-dictation-progress = { $downloaded } di { $total } MB

# A size in megabytes. $megabytes is a whole number.
# Same as English.
ui-dictation-size = { $megabytes } MB

# Model picker: placeholder of the search field.
ui-model-picker-search = Cerca modelli

# Model picker: tooltip of the Favorites tab in the rail.
ui-model-picker-favorites = Preferiti

# Model picker: heading of the thinking-levels column.
ui-model-picker-thinking = Ragionamento

# Model picker: tag on a model's default thinking level; keep it short.
ui-model-picker-default = Predefinito

# Model picker: title of the empty Favorites tab.
ui-model-picker-no-favorites = Nessun preferito

# Model picker: the line under the empty Favorites title.
ui-model-picker-no-favorites-line = Aggiungi un modello ai preferiti per vederlo qui.

# Model picker: shown in the levels column for a model without thinking levels.
ui-model-picker-no-levels = Questo modello non ha livelli di ragionamento.

# Model picker footer: the normal-speed segment; keep it short.
# Same as English.
ui-model-picker-standard = Standard

# Model picker footer: the fast-mode segment; keep it short.
ui-model-picker-fast = Veloce

# Model picker: tooltip of an unstarred model's star.
ui-model-picker-star = Aggiungi ai preferiti

# Model picker: tooltip of a starred model's star.
ui-model-picker-unstar = Rimuovi dai preferiti

# Model picker: a Harness tab with no models yet. $harness is the Harness name.
ui-model-picker-no-models = I modelli di { $harness } compaiono dopo l’avvio

# Model picker: the list when the search matches nothing. $query is what the user typed.
ui-model-picker-no-match = Nessun modello corrisponde a «{ $query }»
## Shared parts: Markdown chrome (charts, pictures, tables, code), command boxes, dialogs, composer frame

# Under a chart block whose JSON could not be drawn.
ui-markdown-chart-undrawn = Impossibile visualizzare il grafico.

# Chart toolbar button that switches to the numbers as a table; keep it short.
ui-markdown-chart-view-data = Mostra dati

# Tooltip of the "View data" button.
ui-markdown-chart-view-data-tip = Mostra i valori in una tabella

# Chart toolbar button, shown while the table is open, that goes back to the chart; keep it short.
ui-markdown-chart-view-chart = Mostra grafico

# Tooltip of the "View chart" button.
ui-markdown-chart-view-chart-tip = Mostra di nuovo il grafico

# Tooltip of the chart's copy button: copies the chart's numbers.
ui-markdown-chart-copy-data = Copia i dati

# Tooltip of the chart's copy button right after it copied.
ui-markdown-chart-copied = Copiato

# Button on a picture placeholder that loads a picture from the web; keep it short.
ui-markdown-picture-load-image = Carica immagine

# Placeholder text while a picture is on its way.
ui-markdown-picture-loading = Caricamento…

# Tooltip of the play button over a video preview: opens the video in the user's player.
ui-markdown-picture-play = Riproduci nel lettore video

# Tooltip of a picture preview: opens the file in the user's image viewer.
ui-markdown-picture-open = Apri nel visualizzatore di immagini

# Placeholder reason when the app draws no pictures from the web or files.
ui-markdown-media-not-shown = Qui le immagini non sono ancora visibili.

# Tooltip of a table's copy button right after it copied.
ui-markdown-table-copied = Copiato

# Tooltip of a table's copy button: copies the table as Markdown.
ui-markdown-table-copy = Copia tabella

# Label and tooltip of a code block's copy button right after it copied; keep it short.
ui-markdown-code-copied = Copiato

# Tooltip of a code block's copy button.
ui-markdown-code-copy = Copia codice

# Tooltip of the copy icon inside a box that holds a terminal command.
ui-commands-copy-command = Copia comando

# Tooltip of the copy icon inside a box that holds a short code, such as a one-time sign-in code.
ui-commands-copy-code = Copia codice

# Italic note under a warning when a question was left without an answer.
ui-parts-no-answer = Nessuna risposta

# Tooltip of a dialog's close button.
ui-dialog-close = Chiudi

# Hint the composer frame shows while files are dragged over it.
ui-composer-drop = Rilascia per allegare

# Text of a dialog's Cancel button. Keep it short.
ui-dialog-cancel = Annulla

# A Connector's setting: the agent uses it. Keep it short.
ui-setting-allowed = Consentito

# A Connector's setting: every call asks first. Keep it short.
ui-setting-ask-first = Chiedi prima

# A Connector's setting: the agent doesn't get it. Keep it short.
ui-setting-off = Disattivato

# The Sandboxed Access level's name. Keep it short.
ui-access-sandboxed = In sandbox

# The Folder access Access level's name. Keep it short.
ui-access-folder-access = Accesso alla cartella

# The Home access Access level's name. Keep it short.
ui-access-home-access = Accesso alla cartella personale

# The Full access Access level's name. Keep it short.
ui-access-full-access = Accesso completo

# The Browser control Grant's name. Keep it short.
ui-grant-browser-control = Controllo del browser

# The Computer use Grant's name. Keep it short.
ui-grant-computer-use = Uso del computer

# A thinking level's name: Low. Keep it short.
ui-thinking-low = Basso

# A thinking level's name: Medium. Keep it short.
ui-thinking-medium = Medio

# A thinking level's name: High. Keep it short.
ui-thinking-high = Alto

# A thinking level's name: Extra high. Keep it short.
ui-thinking-extra-high = Molto alto

# A thinking level's name: Max. Keep it short.
# Same as English.
ui-thinking-max = Max

## About's trade mark row.

# The row's label in About. Keep it short.
ui-trade-mark-label = Marchio

# The row's value. $number is the mark's number in the EU register, $owner its owner's name. Name the EU, and never use the ® symbol.
ui-trade-mark-notice = Ensemblr è un marchio dell’Unione europea (n. { $number }) registrato a nome di { $owner }.

# Why signing in to Claude Code failed. `claude auth login` is a command: keep it as it is.
# Its program, $program, is in none of the $directories directories searched.
ui-claude-sign-in-not-found = { $directories ->
    [one] { $program } non è stato trovato in { $directories } directory.
   *[other] { $program } non è stato trovato in { $directories } directory.
}
# Its program, the file $program, couldn't be started. $detail is the system's own message.
ui-claude-sign-in-not-launched = Impossibile eseguire { $program }: { $detail }
# It ended with an exit code, having printed $said last.
ui-claude-sign-in-exited-saying = L'accesso non è stato completato. Riprova. (claude auth login, codice di uscita { $code }: { $said })
# It ended with an exit code and printed nothing.
ui-claude-sign-in-exited = L'accesso non è stato completato. Riprova. (claude auth login, codice di uscita { $code })
# It was stopped, having printed $said last.
ui-claude-sign-in-stopped-saying = L'accesso non è stato completato. Riprova. (claude auth login è stato interrotto: { $said })
# It was stopped and had printed nothing.
ui-claude-sign-in-stopped = L'accesso non è stato completato. Riprova. (claude auth login è stato interrotto)
# Nobody finished in the browser in time.
ui-claude-sign-in-timed-out = { $minutes ->
    [one] Nessuno ha completato l'accesso entro { $minutes } minuto, quindi l'attesa è terminata.
   *[other] Nessuno ha completato l'accesso entro { $minutes } minuti, quindi l'attesa è terminata.
}
# Ensemblr can't tell how it ended. $detail is the system's own message.
ui-claude-sign-in-lost-track = Lo stato dell'accesso non è più noto: { $detail }
