## Dictation: what each trouble says, and the speech model's row in Settings, Integrations.

# Trouble: no microphone found. Says what to do.
dictation-trouble-no-microphone = 找不到可用的麥克風。請連接麥克風，或在聲音設定中選擇輸入裝置，再試一次。

# Trouble on Linux: PipeWire can't be reached. Keep "PipeWire", the audio server's name.
dictation-trouble-audio-server = 無法連線至 PipeWire。聽寫透過 PipeWire 錄音，請確認它在你的登入階段中執行。

# Trouble: the recording ended on its own.
dictation-trouble-microphone-stopped = 錄音已停止。請確認麥克風仍已連接，再試一次。

# Trouble: the daemon didn't answer.
dictation-trouble-unreachable = Ensemblr 背景服務程式未回應，未能轉錄錄音。請重試。

# Problem: dictation can't run on this computer.
dictation-problem-unsupported = 此電腦無法使用聽寫。

# Problem: the processor lacks AVX2, a CPU instruction set. Keep "AVX2".
dictation-problem-unsupported-processor = 聽寫需要支援 AVX2 的處理器，但此處理器不支援。2015 年起推出的 Intel Core 和 AMD Ryzen 處理器均支援 AVX2。

# Problem: the speech model isn't downloaded.
dictation-problem-model-missing = 尚未下載語音模型。

# Problem: the downloaded speech model can't be loaded.
dictation-problem-model-unreadable = 無法載入語音模型。請重新下載以取代它。

# Problem: the download failed. The row under it already says the download resumes.
dictation-problem-network = 無法下載語音模型。請檢查連線後重試。

# Problem: the download arrived damaged and was deleted.
dictation-problem-damaged = 語音模型在下載時損毀，已刪除。請重新下載。

# Problem: the model couldn't be written to disk.
dictation-problem-storage = 無法將語音模型寫入 Ensemblr 資料夾。請確認磁碟有足夠空間。

# Problem: transcription failed.
dictation-problem-transcription = 無法轉錄錄音。請重試。

# Problem: the recording held no speech.
dictation-problem-nothing-heard = 未偵測到聲音。請確認已選取正確的麥克風，並解除靜音。

# Problem: the recording couldn't be read.
dictation-problem-bad-audio = 無法讀取錄音。請重試。

# The speech model's row's label.
dictation-model = 語音模型

# The row's line when the model isn't downloaded. { $size } is a size such as "78 MB". "Whisper" is the model's name.
dictation-model-missing = Whisper base，英文，{ $size }。只需下載一次，即可在本機將語音轉為文字，音訊不會離開此電腦。

# The row's line while a download stopped part way. { $progress } is such as "12 of 78 MB".
dictation-model-partial = 已下載部分內容，{ $progress }。會從上次停止的位置繼續下載。

# The row's line while it downloads. { $progress } is such as "12 of 78 MB".
dictation-model-downloading = 正在下載…{ $progress }

# The row's line once the model is in place. { $size } is a size such as "78 MB".
dictation-model-ready = 已下載，{ $size }。此電腦可離線使用聽寫。

# The row's line while the daemon hasn't said.
dictation-checking = 正在檢查語音模型…

# Button: downloads the model.
dictation-download = 下載

# Button: resumes a download that stopped.
dictation-resume = 繼續

# Button: stops the download.
dictation-cancel = 取消

# Button: deletes the model.
dictation-remove = 移除

# Button: tries the download again.
dictation-try-again = 重試

# The tooltip on Remove.
dictation-remove-tip = 從這部電腦刪除語音模型

# The voice button's way out after the speech model came down damaged.
dictation-download-again = 重新下載
