## Dictation: what each trouble says, and the speech model's row in Settings, Integrations.

# Trouble: no microphone found. Says what to do.
dictation-trouble-no-microphone = 使えるマイクがありません。マイクを接続するか、サウンド設定で入力デバイスを選んでから、もう一度お試しください。

# Trouble on Linux: PipeWire can't be reached. Keep "PipeWire", the audio server's name.
dictation-trouble-audio-server = PipeWire に接続できませんでした。音声入力は PipeWire で録音します。ログインセッションで動作しているか確認してください。

# Trouble: the recording ended on its own.
dictation-trouble-microphone-stopped = 録音が停止しました。マイクが接続されたままか確認して、もう一度お試しください。

# Trouble: the daemon didn't answer.
dictation-trouble-unreachable = Ensemblr のデーモンが応答しなかったため、録音を文字起こしできませんでした。もう一度お試しください。

# Problem: dictation can't run on this computer.
dictation-problem-unsupported = このコンピューターでは音声入力を利用できません。

# Problem: the processor lacks AVX2, a CPU instruction set. Keep "AVX2".
dictation-problem-unsupported-processor = 音声入力には AVX2 対応のプロセッサーが必要ですが、このプロセッサーは対応していません。2015 年以降の Intel Core と AMD Ryzen はすべて対応しています。

# Problem: the speech model isn't downloaded.
dictation-problem-model-missing = 音声認識モデルがまだダウンロードされていません。

# Problem: the downloaded speech model can't be loaded.
dictation-problem-model-unreadable = 音声認識モデルを読み込めませんでした。ダウンロードし直して置き換えてください。

# Problem: the download failed. The row under it already says the download resumes.
dictation-problem-network = 音声認識モデルをダウンロードできませんでした。接続を確認して、もう一度お試しください。

# Problem: the download arrived damaged and was deleted.
dictation-problem-damaged = ダウンロードした音声認識モデルが途中で破損したため、削除しました。もう一度ダウンロードしてください。

# Problem: the model couldn't be written to disk.
dictation-problem-storage = 音声認識モデルを Ensemblr のデータフォルダに書き込めませんでした。ディスクに空きがあるか確認してください。

# Problem: transcription failed.
dictation-problem-transcription = 録音を文字起こしできませんでした。もう一度お試しください。

# Problem: the recording held no speech.
dictation-problem-nothing-heard = 何も聞き取れませんでした。正しいマイクが選ばれていて、ミュートになっていないか確認してください。

# Problem: the recording couldn't be read.
dictation-problem-bad-audio = 録音を読み取れませんでした。もう一度お試しください。

# The speech model's row's label.
dictation-model = 音声認識モデル

# The row's line when the model isn't downloaded. { $size } is a size such as "78 MB". "Whisper" is the model's name.
dictation-model-missing = Whisper base（英語）、{ $size }。一度ダウンロードすると、このコンピューター上で音声をテキストに変換します。音声がコンピューターの外に出ることはありません。

# The row's line while a download stopped part way. { $progress } is such as "12 of 78 MB".
dictation-model-partial = 一部ダウンロード済み（{ $progress }）。ダウンロードは止まったところから再開します。

# The row's line while it downloads. { $progress } is such as "12 of 78 MB".
dictation-model-downloading = ダウンロード中… { $progress }

# The row's line once the model is in place. { $size } is a size such as "78 MB".
dictation-model-ready = ダウンロード済み（{ $size }）。音声入力はこのコンピューター上でオフラインで動作します。

# The row's line while the daemon hasn't said.
dictation-checking = 音声認識モデルを確認中…

# Button: downloads the model.
dictation-download = ダウンロード

# Button: resumes a download that stopped.
dictation-resume = 再開

# Button: stops the download.
dictation-cancel = キャンセル

# Button: deletes the model.
dictation-remove = 削除

# Button: tries the download again.
dictation-try-again = 再試行

# The tooltip on Remove.
dictation-remove-tip = 音声認識モデルをこのコンピューターから削除

# The voice button's way out after the speech model came down damaged.
dictation-download-again = 再ダウンロード
