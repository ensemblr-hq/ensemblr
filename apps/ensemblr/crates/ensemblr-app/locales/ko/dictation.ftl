## Dictation: what each trouble says, and the speech model's row in Settings, Integrations.

# Trouble: no microphone found. Says what to do.
dictation-trouble-no-microphone = 사용할 수 있는 마이크가 없어요. 마이크를 연결하거나 소리 설정에서 입력 기기를 선택한 뒤 다시 시도해 주세요.

# Trouble on Linux: PipeWire can't be reached. Keep "PipeWire", the audio server's name.
dictation-trouble-audio-server = PipeWire에 연결하지 못했어요. 받아쓰기는 PipeWire로 녹음해요. 로그인 세션에서 PipeWire가 실행 중인지 확인해 주세요.

# Trouble: the recording ended on its own.
dictation-trouble-microphone-stopped = 녹음이 중지됐어요. 마이크 연결을 확인한 뒤 다시 시도해 주세요.

# Trouble: the daemon didn't answer.
dictation-trouble-unreachable = Ensemblr 데몬이 응답하지 않아 녹음을 텍스트로 변환하지 못했어요. 다시 시도해 주세요.

# Problem: dictation can't run on this computer.
dictation-problem-unsupported = 이 기기에서는 받아쓰기를 사용할 수 없어요.

# Problem: the processor lacks AVX2, a CPU instruction set. Keep "AVX2".
dictation-problem-unsupported-processor = 받아쓰기에 필요한 AVX2를 이 프로세서가 지원하지 않아요. 2015년 이후의 모든 Intel Core 및 AMD Ryzen 프로세서는 AVX2를 지원해요.

# Problem: the speech model isn't downloaded.
dictation-problem-model-missing = 아직 음성 모델을 다운로드하지 않았어요.

# Problem: the downloaded speech model can't be loaded.
dictation-problem-model-unreadable = 음성 모델을 불러오지 못했어요. 다시 다운로드해서 교체해 주세요.

# Problem: the download failed. The row under it already says the download resumes.
dictation-problem-network = 음성 모델을 다운로드하지 못했어요. 연결을 확인하고 다시 시도해 주세요.

# Problem: the download arrived damaged and was deleted.
dictation-problem-damaged = 다운로드 중 손상된 음성 모델을 삭제했어요. 다시 다운로드해 주세요.

# Problem: the model couldn't be written to disk.
dictation-problem-storage = Ensemblr의 데이터 폴더에 음성 모델을 저장하지 못했어요. 디스크에 공간이 있는지 확인해 주세요.

# Problem: transcription failed.
dictation-problem-transcription = 녹음을 텍스트로 변환하지 못했어요. 다시 시도해 주세요.

# Problem: the recording held no speech.
dictation-problem-nothing-heard = 음성이 감지되지 않았어요. 올바른 마이크가 선택되어 있고 음소거가 꺼져 있는지 확인해 주세요.

# Problem: the recording couldn't be read.
dictation-problem-bad-audio = 녹음을 읽지 못했어요. 다시 시도해 주세요.

# The speech model's row's label.
dictation-model = 음성 모델

# The row's line when the model isn't downloaded. { $size } is a size such as "78 MB". "Whisper" is the model's name.
dictation-model-missing = Whisper base, 영어, { $size }. 한 번 다운로드하면 이 기기에서 음성을 텍스트로 바꿀 수 있어요. 오디오는 기기 밖으로 전송하지 않아요.

# The row's line while a download stopped part way. { $progress } is such as "12 of 78 MB".
dictation-model-partial = 일부 다운로드됨 ({ $progress }). 중단된 지점부터 이어서 다운로드해요.

# The row's line while it downloads. { $progress } is such as "12 of 78 MB".
dictation-model-downloading = 다운로드 중… { $progress }

# The row's line once the model is in place. { $size } is a size such as "78 MB".
dictation-model-ready = 다운로드 완료 ({ $size }). 이 기기에서 오프라인으로 받아쓸 수 있어요.

# The row's line while the daemon hasn't said.
dictation-checking = 음성 모델 확인 중…

# Button: downloads the model.
dictation-download = 다운로드

# Button: resumes a download that stopped.
dictation-resume = 재개

# Button: stops the download.
dictation-cancel = 취소

# Button: deletes the model.
dictation-remove = 제거

# Button: tries the download again.
dictation-try-again = 다시 시도

# The tooltip on Remove.
dictation-remove-tip = 이 기기에서 음성 모델 삭제

# The voice button's way out after the speech model came down damaged.
dictation-download-again = 다시 다운로드
