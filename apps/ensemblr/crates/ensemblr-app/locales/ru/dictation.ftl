## Dictation: what each trouble says, and the speech model's row in Settings, Integrations.

# Trouble: no microphone found. Says what to do.
dictation-trouble-no-microphone = Микрофон недоступен. Подключите его или выберите устройство ввода в настройках звука и повторите.

# Trouble on Linux: PipeWire can't be reached. Keep "PipeWire", the audio server's name.
dictation-trouble-audio-server = Не удалось подключиться к PipeWire. Диктовка записывает звук через PipeWire; проверьте, что он запущен в вашей сессии входа.

# Trouble: the recording ended on its own.
dictation-trouble-microphone-stopped = Запись остановилась. Проверьте, что микрофон по-прежнему подключён, и повторите.

# Trouble: the daemon didn't answer.
dictation-trouble-unreachable = Демон Ensemblr не ответил, поэтому запись не была расшифрована. Повторите попытку.

# Problem: dictation can't run on this computer.
dictation-problem-unsupported = Диктовка недоступна на этом компьютере.

# Problem: the processor lacks AVX2, a CPU instruction set. Keep "AVX2".
dictation-problem-unsupported-processor = Для диктовки нужен процессор с AVX2, а у этого его нет. Он есть у всех процессоров Intel Core и AMD Ryzen с 2015 года.

# Problem: the speech model isn't downloaded.
dictation-problem-model-missing = Модель распознавания речи ещё не загружена.

# Problem: the downloaded speech model can't be loaded.
dictation-problem-model-unreadable = Не удалось загрузить модель распознавания речи. Скачайте её снова, чтобы заменить.

# Problem: the download failed. The row under it already says the download resumes.
dictation-problem-network = Не удалось скачать модель распознавания речи. Проверьте подключение и повторите.

# Problem: the download arrived damaged and was deleted.
dictation-problem-damaged = Скачанная модель распознавания речи оказалась повреждена и была удалена. Скачайте её ещё раз.

# Problem: the model couldn't be written to disk.
dictation-problem-storage = Не удалось записать модель распознавания речи в папку данных Ensemblr. Проверьте, что на диске есть место.

# Problem: transcription failed.
dictation-problem-transcription = Не удалось расшифровать запись. Повторите попытку.

# Problem: the recording held no speech.
dictation-problem-nothing-heard = Ничего не слышно. Проверьте, что выбран нужный микрофон и он не отключён.

# Problem: the recording couldn't be read.
dictation-problem-bad-audio = Не удалось прочитать запись. Повторите попытку.

# The speech model's row's label.
dictation-model = Модель распознавания речи

# The row's line when the model isn't downloaded. { $size } is a size such as "78 MB". "Whisper" is the model's name.
dictation-model-missing = Whisper base, английский, { $size }. Скачивается один раз и превращает речь в текст на этом компьютере; звук не покидает его.

# The row's line while a download stopped part way. { $progress } is such as "12 of 78 MB".
dictation-model-partial = Скачано частично, { $progress }. Загрузка продолжится с места остановки.

# The row's line while it downloads. { $progress } is such as "12 of 78 MB".
dictation-model-downloading = Загрузка… { $progress }

# The row's line once the model is in place. { $size } is a size such as "78 MB".
dictation-model-ready = Скачано, { $size }. Диктовка работает на этом компьютере без интернета.

# The row's line while the daemon hasn't said.
dictation-checking = Проверка модели распознавания речи…

# Button: downloads the model.
dictation-download = Скачать

# Button: resumes a download that stopped.
dictation-resume = Продолжить

# Button: stops the download.
dictation-cancel = Отмена

# Button: deletes the model.
dictation-remove = Удалить

# Button: tries the download again.
dictation-try-again = Повторить

# The tooltip on Remove.
dictation-remove-tip = Удалить модель распознавания речи с этого компьютера

# The voice button's way out after the speech model came down damaged.
dictation-download-again = Скачать снова
