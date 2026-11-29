## Dictation: what each trouble says, and the speech model's row in Settings, Integrations.

# Trouble: no microphone found. Says what to do.
dictation-trouble-no-microphone = No hay ningún micrófono disponible. Conecta uno o elige un dispositivo de entrada en la configuración de sonido y vuelve a intentarlo.

# Trouble on Linux: PipeWire can't be reached. Keep "PipeWire", the audio server's name.
dictation-trouble-audio-server = No se pudo establecer conexión con PipeWire. El dictado usa PipeWire para grabar. Comprueba que esté en ejecución en tu sesión.

# Trouble: the recording ended on its own.
dictation-trouble-microphone-stopped = La grabación se detuvo. Comprueba que el micrófono siga conectado y vuelve a intentarlo.

# Trouble: the daemon didn't answer.
dictation-trouble-unreachable = El servicio en segundo plano de Ensemblr no respondió y no se transcribió la grabación. Vuelve a intentarlo.

# Problem: dictation can't run on this computer.
dictation-problem-unsupported = El dictado no está disponible en este equipo.

# Problem: the processor lacks AVX2, a CPU instruction set. Keep "AVX2".
dictation-problem-unsupported-processor = El dictado requiere un procesador con AVX2. Este procesador no lo admite. Todos los procesadores Intel Core y AMD Ryzen de 2015 en adelante lo admiten.

# Problem: the speech model isn't downloaded.
dictation-problem-model-missing = Aún no se ha descargado el modelo de voz.

# Problem: the downloaded speech model can't be loaded.
dictation-problem-model-unreadable = No se pudo cargar el modelo de voz. Descárgalo de nuevo para reemplazarlo.

# Problem: the download failed. The row under it already says the download resumes.
dictation-problem-network = No se pudo descargar el modelo de voz. Comprueba tu conexión y vuelve a intentarlo.

# Problem: the download arrived damaged and was deleted.
dictation-problem-damaged = Se eliminó el modelo de voz porque se dañó durante la descarga. Vuelve a descargarlo.

# Problem: the model couldn't be written to disk.
dictation-problem-storage = No se pudo guardar el modelo de voz en la carpeta de datos de Ensemblr. Comprueba que haya espacio en el disco.

# Problem: transcription failed.
dictation-problem-transcription = No se pudo transcribir la grabación. Vuelve a intentarlo.

# Problem: the recording held no speech.
dictation-problem-nothing-heard = No se detectó audio. Comprueba que esté seleccionado el micrófono correcto y que no esté silenciado.

# Problem: the recording couldn't be read.
dictation-problem-bad-audio = No se pudo leer la grabación. Vuelve a intentarlo.

# The speech model's row's label.
dictation-model = Modelo de voz

# The row's line when the model isn't downloaded. { $size } is a size such as "78 MB". "Whisper" is the model's name.
dictation-model-missing = Whisper base, inglés, { $size }. Se descarga una vez y convierte la voz en texto en este equipo. El audio permanece aquí.

# The row's line while a download stopped part way. { $progress } is such as "12 of 78 MB".
dictation-model-partial = Descarga parcial, { $progress }. La descarga se reanuda donde se detuvo.

# The row's line while it downloads. { $progress } is such as "12 of 78 MB".
dictation-model-downloading = Descargando… { $progress }

# The row's line once the model is in place. { $size } is a size such as "78 MB".
dictation-model-ready = Descargado, { $size }. El dictado funciona sin conexión en este equipo.

# The row's line while the daemon hasn't said.
dictation-checking = Comprobando el modelo de voz…

# Button: downloads the model.
dictation-download = Descargar

# Button: resumes a download that stopped.
dictation-resume = Reanudar

# Button: stops the download.
dictation-cancel = Cancelar

# Button: deletes the model.
dictation-remove = Quitar

# Button: tries the download again.
dictation-try-again = Reintentar

# The tooltip on Remove.
dictation-remove-tip = Eliminar el modelo de voz de este equipo

# The voice button's way out after the speech model came down damaged.
dictation-download-again = Volver a descargar
