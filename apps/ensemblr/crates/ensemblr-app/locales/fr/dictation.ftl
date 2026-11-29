## Dictation: what each trouble says, and the speech model's row in Settings, Integrations.

# Trouble: no microphone found. Says what to do.
dictation-trouble-no-microphone = Aucun microphone n'est disponible. Branchez-en un, ou choisissez un périphérique d'entrée dans les réglages son, puis réessayez.

# Trouble on Linux: PipeWire can't be reached. Keep "PipeWire", the audio server's name.
dictation-trouble-audio-server = Impossible de se connecter à PipeWire. La dictée enregistre via PipeWire ; vérifiez qu'il tourne dans votre session.

# Trouble: the recording ended on its own.
dictation-trouble-microphone-stopped = L'enregistrement s'est arrêté. Vérifiez que le microphone est toujours branché, puis réessayez.

# Trouble: the daemon didn't answer.
dictation-trouble-unreachable = Le daemon d'Ensemblr n'a pas répondu, l'enregistrement n'a donc pas été transcrit. Réessayez.

# Problem: dictation can't run on this computer.
dictation-problem-unsupported = La dictée n'est pas disponible sur cet ordinateur.

# Problem: the processor lacks AVX2, a CPU instruction set. Keep "AVX2".
dictation-problem-unsupported-processor = La dictée nécessite un processeur avec AVX2, ce qui n'est pas le cas de celui-ci. Tous les processeurs Intel Core et AMD Ryzen depuis 2015 en sont dotés.

# Problem: the speech model isn't downloaded.
dictation-problem-model-missing = Le modèle vocal n'est pas encore téléchargé.

# Problem: the downloaded speech model can't be loaded.
dictation-problem-model-unreadable = Impossible de charger le modèle vocal. Téléchargez-le à nouveau pour le remplacer.

# Problem: the download failed. The row under it already says the download resumes.
dictation-problem-network = Impossible de télécharger le modèle vocal. Vérifiez votre connexion et réessayez.

# Problem: the download arrived damaged and was deleted.
dictation-problem-damaged = Le modèle vocal téléchargé a été endommagé pendant le téléchargement, il a donc été supprimé. Relancez le téléchargement.

# Problem: the model couldn't be written to disk.
dictation-problem-storage = Impossible d'écrire le modèle vocal dans le dossier de données d'Ensemblr. Vérifiez qu'il reste de la place sur le disque.

# Problem: transcription failed.
dictation-problem-transcription = Impossible de transcrire l'enregistrement. Réessayez.

# Problem: the recording held no speech.
dictation-problem-nothing-heard = Rien n'a été entendu. Vérifiez que le bon microphone est sélectionné et qu'il n'est pas coupé.

# Problem: the recording couldn't be read.
dictation-problem-bad-audio = Impossible de lire l'enregistrement. Réessayez.

# The speech model's row's label.
dictation-model = Modèle vocal

# The row's line when the model isn't downloaded. { $size } is a size such as "78 MB". "Whisper" is the model's name.
dictation-model-missing = Whisper base, anglais, { $size }. Il se télécharge une fois et transforme la parole en texte sur cet ordinateur ; l'audio ne le quitte jamais.

# The row's line while a download stopped part way. { $progress } is such as "12 of 78 MB".
dictation-model-partial = Partiellement téléchargé, { $progress }. Le téléchargement reprend là où il s'est arrêté.

# The row's line while it downloads. { $progress } is such as "12 of 78 MB".
dictation-model-downloading = Téléchargement… { $progress }

# The row's line once the model is in place. { $size } is a size such as "78 MB".
dictation-model-ready = Téléchargé, { $size }. La dictée fonctionne hors ligne sur cet ordinateur.

# The row's line while the daemon hasn't said.
dictation-checking = Vérification du modèle vocal…

# Button: downloads the model.
dictation-download = Télécharger

# Button: resumes a download that stopped.
dictation-resume = Reprendre

# Button: stops the download.
dictation-cancel = Annuler

# Button: deletes the model.
dictation-remove = Supprimer

# Button: tries the download again.
dictation-try-again = Réessayer

# The tooltip on Remove.
dictation-remove-tip = Supprimer le modèle vocal de cet ordinateur

# The voice button's way out after the speech model came down damaged.
dictation-download-again = Télécharger à nouveau
