## Dictation: what each trouble says, and the speech model's row in Settings, Integrations.

# Trouble: no microphone found. Says what to do.
dictation-trouble-no-microphone = 找不到麦克风。请连接麦克风，或在声音设置中选择输入设备，再重试。

# Trouble on Linux: PipeWire can't be reached. Keep "PipeWire", the audio server's name.
dictation-trouble-audio-server = 无法连接 PipeWire。听写通过 PipeWire 录音，请确认它正在当前登录会话中运行。

# Trouble: the recording ended on its own.
dictation-trouble-microphone-stopped = 录音已停止。请检查麦克风是否仍已连接，再重试。

# Trouble: the daemon didn't answer.
dictation-trouble-unreachable = Ensemblr 守护进程未响应，未能转写录音。请重试。

# Problem: dictation can't run on this computer.
dictation-problem-unsupported = 此计算机不支持听写。

# Problem: the processor lacks AVX2, a CPU instruction set. Keep "AVX2".
dictation-problem-unsupported-processor = 听写需要支持 AVX2 的处理器，此计算机的处理器不支持。2015 年及以后推出的 Intel Core 和 AMD Ryzen 处理器均支持此功能。

# Problem: the speech model isn't downloaded.
dictation-problem-model-missing = 尚未下载语音模型。

# Problem: the downloaded speech model can't be loaded.
dictation-problem-model-unreadable = 无法加载语音模型。请重新下载以替换现有模型。

# Problem: the download failed. The row under it already says the download resumes.
dictation-problem-network = 无法下载语音模型。请检查网络连接，再重试。

# Problem: the download arrived damaged and was deleted.
dictation-problem-damaged = 语音模型在下载过程中损坏，已删除。请重新下载。

# Problem: the model couldn't be written to disk.
dictation-problem-storage = 无法将语音模型写入 Ensemblr 的数据文件夹。请检查磁盘剩余空间。

# Problem: transcription failed.
dictation-problem-transcription = 无法转写录音。请重试。

# Problem: the recording held no speech.
dictation-problem-nothing-heard = 未检测到声音。请确认已选择正确的麦克风，且麦克风未静音。

# Problem: the recording couldn't be read.
dictation-problem-bad-audio = 无法读取录音。请重试。

# The speech model's row's label.
dictation-model = 语音模型

# The row's line when the model isn't downloaded. { $size } is a size such as "78 MB". "Whisper" is the model's name.
dictation-model-missing = Whisper base，英语，{ $size }。只需下载一次，即可在此计算机上将语音转为文字，音频不会离开本机。

# The row's line while a download stopped part way. { $progress } is such as "12 of 78 MB".
dictation-model-partial = 已下载一部分，{ $progress }。继续时会从中断处下载。

# The row's line while it downloads. { $progress } is such as "12 of 78 MB".
dictation-model-downloading = 正在下载… { $progress }

# The row's line once the model is in place. { $size } is a size such as "78 MB".
dictation-model-ready = 已下载，{ $size }。可以在此计算机上离线听写。

# The row's line while the daemon hasn't said.
dictation-checking = 正在检查语音模型…

# Button: downloads the model.
dictation-download = 下载

# Button: resumes a download that stopped.
dictation-resume = 继续

# Button: stops the download.
dictation-cancel = 取消

# Button: deletes the model.
dictation-remove = 移除

# Button: tries the download again.
dictation-try-again = 重试

# The tooltip on Remove.
dictation-remove-tip = 从此计算机删除语音模型

# The voice button's way out after the speech model came down damaged.
dictation-download-again = 重新下载
