## Dictation: what each trouble says, and the speech model's row in Settings, Integrations.
# Trouble: no microphone found. Says what to do.
dictation-trouble-no-microphone = Kein Mikrofon verfügbar. Schließen Sie eines an oder wählen Sie in den Toneinstellungen ein Eingabegerät und versuchen Sie es erneut.
# Trouble on Linux: PipeWire can't be reached. Keep "PipeWire", the audio server's name.
dictation-trouble-audio-server = Verbindung zu PipeWire nicht möglich. Das Diktat nimmt über PipeWire auf; prüfen Sie, ob es in Ihrer Anmeldesitzung läuft.
# Trouble: the recording ended on its own.
dictation-trouble-microphone-stopped = Die Aufnahme wurde beendet. Prüfen Sie, ob das Mikrofon noch angeschlossen ist, und versuchen Sie es erneut.
# Trouble: the daemon didn't answer.
dictation-trouble-unreachable = Der Daemon von Ensemblr hat nicht geantwortet, daher wurde die Aufnahme nicht transkribiert. Versuchen Sie es erneut.
# Problem: dictation can't run on this computer.
dictation-problem-unsupported = Das Diktat ist auf diesem Computer nicht verfügbar.
# Problem: the processor lacks AVX2, a CPU instruction set. Keep "AVX2".
dictation-problem-unsupported-processor = Das Diktat benötigt AVX2. Dieser Prozessor unterstützt AVX2 nicht. Intel Core und AMD Ryzen ab 2015 unterstützen es.
# Problem: the speech model isn't downloaded.
dictation-problem-model-missing = Das Sprachmodell ist noch nicht heruntergeladen.
# Problem: the downloaded speech model can't be loaded.
dictation-problem-model-unreadable = Das Sprachmodell ließ sich nicht laden. Laden Sie es erneut herunter, um es zu ersetzen.
# Problem: the download failed. The row under it already says the download resumes.
dictation-problem-network = Das Sprachmodell konnte nicht heruntergeladen werden. Prüfen Sie Ihre Verbindung und versuchen Sie es erneut.
# Problem: the download arrived damaged and was deleted.
dictation-problem-damaged = Das heruntergeladene Sprachmodell wurde unterwegs beschädigt und deshalb gelöscht. Laden Sie es erneut herunter.
# Problem: the model couldn't be written to disk.
dictation-problem-storage = Das Sprachmodell konnte nicht in den Datenordner von Ensemblr geschrieben werden. Prüfen Sie, ob genug Speicherplatz frei ist.
# Problem: transcription failed.
dictation-problem-transcription = Die Aufnahme konnte nicht transkribiert werden. Versuchen Sie es erneut.
# Problem: the recording held no speech.
dictation-problem-nothing-heard = Nichts gehört. Prüfen Sie, ob das richtige Mikrofon gewählt und nicht stummgeschaltet ist.
# Problem: the recording couldn't be read.
dictation-problem-bad-audio = Die Aufnahme ließ sich nicht lesen. Versuchen Sie es erneut.
# The speech model's row's label.
dictation-model = Sprachmodell
# The row's line when the model isn't downloaded. { $size } is a size such as "78 MB". "Whisper" is the model's name.
dictation-model-missing = Whisper base, Englisch, { $size }. Es wird einmal geladen und wandelt Sprache auf diesem Computer in Text um; Audio verlässt ihn nie.
# The row's line while a download stopped part way. { $progress } is such as "12 of 78 MB".
dictation-model-partial = Teilweise heruntergeladen, { $progress }. Der Download wird an dieser Stelle fortgesetzt.
# The row's line while it downloads. { $progress } is such as "12 of 78 MB".
dictation-model-downloading = Lädt herunter… { $progress }
# The row's line once the model is in place. { $size } is a size such as "78 MB".
dictation-model-ready = Heruntergeladen, { $size }. Das Diktat funktioniert auf diesem Computer offline.
# The row's line while the daemon hasn't said.
dictation-checking = Prüft das Sprachmodell…
# Button: downloads the model.
dictation-download = Herunterladen
# Button: resumes a download that stopped.
dictation-resume = Fortsetzen
# Button: stops the download.
dictation-cancel = Abbrechen
# Button: deletes the model.
dictation-remove = Entfernen
# Button: tries the download again.
dictation-try-again = Erneut versuchen
# The tooltip on Remove.
dictation-remove-tip = Sprachmodell von diesem Computer löschen
# The voice button's way out after the speech model came down damaged.
dictation-download-again = Erneut herunterladen
