# Dictation uses Cohere Transcribe by default, and keeps Whisper

Applies to both apps. Amends ADR 0027 and ADR 0142.

Dictation had one model, Whisper base for English, run by whisper.cpp. Cohere Transcribe 2 Nano hears fourteen languages and makes fewer mistakes in English: transcribe.cpp publishes a word error rate of 1.59% for it and 4.16% for Whisper base.en on LibriSpeech test-clean. whisper.cpp can't run it.

## Decision

**Both models stay, and Cohere is the default for everybody who never chose.** Someone who only has Whisper on disk is asked to download Cohere the next time they dictate, or picks Whisper in Settings, where it is still downloaded.

**transcribe.cpp runs both**, through the `transcribe-cpp` crate (MIT), built from source on the CPU only. It reads the whisper.cpp file we already pinned, so nobody downloads Whisper again. Cohere's file is the 8-bit GGUF from `handy-computer/cohere-transcribe-2.0-nano-gguf` (Apache-2.0), pinned by revision, size and SHA-256 like Whisper's. Cohere detects the language itself and drops "um", "uh" and false starts. Whisper is still told English.

**A dictation keeps the model it started with**, in both apps: changing the choice while it downloads, records or transcribes takes effect at the next one.

`whisper-rs` has left the workspace. It and `transcribe-cpp` each link a static copy of GGML, at different versions, and the linker keeps one of them without saying so.

The x86-64 instruction set stays the one of ADR 0027, pinned in `.cargo/config.toml`, now through `TRANSCRIBE_CMAKE_ARGS`. Without it the build would target the build machine's processor on Linux.

A `Dictation` is one model: its file, its download and its loaded copy. `SpeechModelId` in `ensemblr-base` names the two.

## Considered options

- **Keep both engines**, whisper.cpp for Whisper and another for Cohere. Rejected: the two GGML copies can't share a binary.
- **Run Cohere through another runtime**, such as llama.cpp or ONNX Runtime. Rejected: transcribe.cpp is the one we tried that runs both models and reads the Whisper file as it is, so one engine does the work.
- **Keep Whisper as the default** and offer Cohere in Settings. Rejected by the owner: the better model should be what people get without looking for it.

## Consequences

- The first download is 503 MB instead of 78 MB.
- Neither model covers Russian, although both apps speak it. Cohere writes nonsense for it and Whisper here is English only.
- People who already dictate are asked to download once more, unless they choose Whisper.
- A model is hashed before each load, which takes longer for the larger file. Dev builds optimise `sha2` so it doesn't take seconds.
- GPU backends stay off. On an M4 Pro's CPU, 11 seconds of speech took 139 ms with Cohere.
