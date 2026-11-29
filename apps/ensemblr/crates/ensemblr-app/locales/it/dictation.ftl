## Dictation: what each trouble says, and the speech model's row in Settings, Integrations.

# Trouble: no microphone found. Says what to do.
dictation-trouble-no-microphone = Nessun microfono disponibile. Collegane uno o scegli un dispositivo di ingresso nelle impostazioni audio e riprova.

# Trouble on Linux: PipeWire can't be reached. Keep "PipeWire", the audio server's name.
dictation-trouble-audio-server = Impossibile connettersi a PipeWire. La dettatura registra tramite PipeWire. Verifica che sia in esecuzione nella tua sessione.

# Trouble: the recording ended on its own.
dictation-trouble-microphone-stopped = La registrazione si è interrotta. Verifica che il microfono sia ancora collegato e riprova.

# Trouble: the daemon didn't answer.
dictation-trouble-unreachable = Il demone di Ensemblr non ha risposto e la registrazione non è stata trascritta. Riprova.

# Problem: dictation can't run on this computer.
dictation-problem-unsupported = La dettatura non è disponibile su questo computer.

# Problem: the processor lacks AVX2, a CPU instruction set. Keep "AVX2".
dictation-problem-unsupported-processor = La dettatura richiede un processore con AVX2. Questo computer non lo supporta. Tutti i processori Intel Core e AMD Ryzen dal 2015 in poi lo supportano.

# Problem: the speech model isn't downloaded.
dictation-problem-model-missing = Il modello vocale non è ancora stato scaricato.

# Problem: the downloaded speech model can't be loaded.
dictation-problem-model-unreadable = Impossibile caricare il modello vocale. Scaricalo di nuovo per sostituirlo.

# Problem: the download failed. The row under it already says the download resumes.
dictation-problem-network = Impossibile scaricare il modello vocale. Controlla la connessione e riprova.

# Problem: the download arrived damaged and was deleted.
dictation-problem-damaged = Il modello vocale si è danneggiato durante il download ed è stato eliminato. Scaricalo di nuovo.

# Problem: the model couldn't be written to disk.
dictation-problem-storage = Impossibile scrivere il modello vocale nella cartella dati di Ensemblr. Verifica che ci sia spazio sul disco.

# Problem: transcription failed.
dictation-problem-transcription = Impossibile trascrivere la registrazione. Riprova.

# Problem: the recording held no speech.
dictation-problem-nothing-heard = Nessun suono rilevato. Verifica di aver scelto il microfono giusto e che sia attivo.

# Problem: the recording couldn't be read.
dictation-problem-bad-audio = Impossibile leggere la registrazione. Riprova.

# The speech model's row's label.
dictation-model = Modello vocale

# The row's line when the model isn't downloaded. { $size } is a size such as "78 MB". "Whisper" is the model's name.
dictation-model-missing = Whisper base, inglese, { $size }. Si scarica una volta e trascrive la voce su questo computer, dove resta anche l’audio.

# The row's line while a download stopped part way. { $progress } is such as "12 of 78 MB".
dictation-model-partial = Download parziale, { $progress }. Il download riprende da dove si è fermato.

# The row's line while it downloads. { $progress } is such as "12 of 78 MB".
dictation-model-downloading = Download in corso… { $progress }

# The row's line once the model is in place. { $size } is a size such as "78 MB".
dictation-model-ready = Scaricato, { $size }. La dettatura funziona offline su questo computer.

# The row's line while the daemon hasn't said.
dictation-checking = Verifica del modello vocale…

# Button: downloads the model.
dictation-download = Scarica

# Button: resumes a download that stopped.
dictation-resume = Riprendi

# Button: stops the download.
dictation-cancel = Annulla

# Button: deletes the model.
dictation-remove = Rimuovi

# Button: tries the download again.
dictation-try-again = Riprova

# The tooltip on Remove.
dictation-remove-tip = Elimina il modello vocale da questo computer

# The voice button's way out after the speech model came down damaged.
dictation-download-again = Scarica di nuovo
