# Ensemblr's dictation runs on the Machine, with the model in its daemon

Amended by ADR 0288: transcribe.cpp replaces whisper.cpp, Cohere Transcribe 2 Nano is the default model and Whisper base.en stays as a choice.

Partly supersedes ADR 0107 and ADR 0027. Ensemblr 0.2 dictated through an OpenAI-compatible transcription endpoint: `config.json` held `app.dictation.baseUrl`, `app.dictation.model` and `app.dictation.language`, and an API key was to live in the keychain. The new Ensemblr copied the keys (ADR 0107) and had no microphone yet. The owner wants what Concierge does instead: a local Whisper model, so speech never leaves the Machine and there is no account or key to keep. Concierge records and transcribes in its Linux UI (ADR 0027) and leaves macOS to the system's dictation. Ensemblr runs on both, and its daemon owns behaviour (ADR 0105).

## Decision

**Ensemblr dictates with whisper.cpp on the Machine, on Linux and macOS.** It uses Concierge's model, `ggml-base.en-q8_0.bin`, pinned by revision and SHA-256, and the same download: asked for before it starts, resumed after a failure, checked before it takes the model's place. Audio goes nowhere but the daemon on the same Machine and is dropped after transcription. The one network request is the model's download.

**The app records; the daemon keeps the model and transcribes.** The microphone stays in the app because macOS asks the app, by its bundle, for permission to record; a launch agent can't show that prompt. `ensemblr-dictation` gains a public `Capture`, one take into memory, and `Dictation::transcribe`, which takes the audio. The daemon keeps the model in `<data>/models` under its own places (ADR 0106), downloads it when asked, and answers `Request::Dictation`: `status`, `download`, `cancel_download`, `remove`, `prepare` and `transcribe`. A recording rides the socket as 16-bit PCM at 16 kHz in base64, so five minutes stay under the 16 MB frame limit. Failures are codes (`DictationProblem`, ADR 0115) and the app words them. The app asks for the status every 250 ms while a download runs, so neither the composer nor Settings needs a subscription.

**macOS records through Core Audio, with `cpal`.** Linux keeps PipeWire's own API (ADR 0027). `cpal` delivers the device's own rate, usually 48 kHz, which the crate mixes to mono and resamples as it does on Linux. The bundle's `Info.plist` says why it asks for the microphone, and the app is signed with `com.apple.security.device.audio-input`, which the hardened runtime needs before it lets audio in. whisper.cpp builds on macOS with Xcode's compiler and the dev shell's CMake, CPU only, as on Linux.

**Both apps draw the same composer controls.** The microphone button, its ring, and the status line that asks, shows the download, the time recorded and what went wrong move from Concierge into `ensemblr_ui::dictation`; each app hands it its state. Ensemblr's Settings › Integrations › Dictation keeps the `enabled` switch and adds the speech model's row: its size, the download's progress with Cancel, Remove once it's there, and the failure with Try again.

**`app.dictation.enabled` stays and now defaults to on.** It defaulted to off because 0.2's endpoint needed a key. With nothing to set up, the microphone shows, and its first press asks before downloading, as Concierge's does.

**The endpoint's keys are retired.** `baseUrl`, `model` and `language` leave the schema and the Settings window. A file that still has them loads without a diagnostic, keeps them through a rewrite, and nothing reads them. The schema still closes `app.dictation`, so an editor that validates against it flags the old keys, which do nothing.

**Concierge doesn't change.** It still records in its Linux UI and has no microphone on macOS (ADR 0063), though the crate now records there.

## Considered options

- **Keep the OpenAI endpoint.** It needs no download and no fast CPU, and it sends the user's speech to a third party with a key to store. The owner chose to keep audio on the Machine.
- **Record in the daemon too.** The app would only press the button. On macOS the daemon runs as a launch agent with no bundle of its own to ask for the microphone, and on Linux it can run with no session to record in.
- **Everything in the app, as Concierge.** It needs no protocol change, and it puts the model's download and whisper.cpp in the UI process, against ADR 0105.
- **Capture on macOS through AVAudioEngine with `objc2`.** It adds no crate, and it needs more bindings than `cpal`, which already wraps Core Audio and is in wide use.

## Consequences

- `ensemblr-daemon` and `ensemblr-app` depend on `ensemblr-dictation`. Both link whisper.cpp and the platform's audio library, as `concierge-app` already did on Linux.
- The protocol is version 12.
- `cpal` is a new dependency on macOS only.
- On macOS, dictation needs microphone permission. A recording made without it is silent and ends in "Didn't hear anything".
- The x86-64 build still targets AVX2, FMA and F16C, Intel Macs included, and `check_support` refuses a processor without them.
- `just test-live-dictation` stays Linux only.
