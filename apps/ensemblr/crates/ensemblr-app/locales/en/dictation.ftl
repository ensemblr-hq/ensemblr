## Dictation: what each trouble says, and the speech model's row in Settings, Integrations.

# Trouble: no microphone found. Says what to do.
dictation-trouble-no-microphone = No microphone is available. Connect one, or pick an input device in your sound settings, and try again.

# Trouble on Linux: PipeWire can't be reached. Keep "PipeWire", the audio server's name.
dictation-trouble-audio-server = Couldn't connect to PipeWire. Dictation records through PipeWire; check that it's running in your login session.

# Trouble: the recording ended on its own.
dictation-trouble-microphone-stopped = The recording stopped. Check that the microphone is still connected, and try again.

# Trouble: the daemon didn't answer.
dictation-trouble-unreachable = Ensemblr's daemon didn't answer, so the recording wasn't transcribed. Try again.

# Problem: dictation can't run on this computer.
dictation-problem-unsupported = Dictation isn't available on this computer.

# Problem: the processor lacks AVX2, a CPU instruction set. Keep "AVX2".
dictation-problem-unsupported-processor = Dictation needs a processor with AVX2, which this one doesn't have. Every Intel Core and AMD Ryzen processor from 2015 on has it.

# Problem: the speech model isn't downloaded.
dictation-problem-model-missing = The speech model isn't downloaded yet.

# Problem: the downloaded speech model can't be loaded.
dictation-problem-model-unreadable = The speech model couldn't be loaded. Download it again to replace it.

# Problem: the download failed. The row under it already says the download resumes.
dictation-problem-network = Couldn't download the speech model. Check your connection and try again.

# Problem: the download arrived damaged and was deleted.
dictation-problem-damaged = The downloaded speech model was damaged on the way, so it was deleted. Try the download again.

# Problem: the model couldn't be written to disk.
dictation-problem-storage = Couldn't write the speech model to Ensemblr's data folder. Check that the disk has room.

# Problem: transcription failed.
dictation-problem-transcription = Couldn't transcribe the recording. Try again.

# Problem: the recording held no speech.
dictation-problem-nothing-heard = Didn't hear anything. Check that the right microphone is selected and isn't muted.

# Problem: the recording couldn't be read.
dictation-problem-bad-audio = The recording couldn't be read. Try again.

# The speech model's row's label.
dictation-model = Speech model

# The row's line when the model isn't downloaded. { $size } is a size such as "78 MB". "Whisper" is the model's name.
dictation-model-missing = Whisper base, English, { $size }. It downloads once and turns speech into text on this computer; audio never leaves it.

# The row's line while a download stopped part way. { $progress } is such as "12 of 78 MB".
dictation-model-partial = Partly downloaded, { $progress }. The download resumes where it stopped.

# The row's line while it downloads. { $progress } is such as "12 of 78 MB".
dictation-model-downloading = Downloading… { $progress }

# The row's line once the model is in place. { $size } is a size such as "78 MB".
dictation-model-ready = Downloaded, { $size }. Dictation works offline on this computer.

# The row's line while the daemon hasn't said.
dictation-checking = Checking the speech model…

# Button: downloads the model.
dictation-download = Download

# Button: resumes a download that stopped.
dictation-resume = Resume

# Button: stops the download.
dictation-cancel = Cancel

# Button: deletes the model.
dictation-remove = Remove

# Button: tries the download again.
dictation-try-again = Try again

# The tooltip on Remove.
dictation-remove-tip = Delete the speech model from this computer

# The voice button's way out after the speech model came down damaged.
dictation-download-again = Download again
