# Dictation runs in the Linux UI, with whisper.cpp on the device

Amended by ADR 0289: transcribe.cpp replaces whisper.cpp, Cohere Transcribe 2 Nano is the default model and Whisper base.en stays as a choice.

Partly superseded by ADR 0142 for Ensemblr. Ensemblr dictates on Linux and macOS: its app records, through PipeWire or Core Audio, and its daemon keeps this model and transcribes. `ensemblr-dictation` now records on macOS too. Concierge still dictates in its Linux UI as below, and leaves macOS to the system. The text below is kept as the record of the earlier decision.

The Linux composer gets a microphone button: press it, speak, and the words land in the text field. The user chose local Whisper, so speech is transcribed by whisper.cpp on the user's own machine and works offline once the model is downloaded. This ADR says where the code lives, how it records and how the model gets there.

## Decision

**Dictation is an input method, so it runs in the UI process.** It turns speech into text in a text field the same way the XDG file chooser turns a click into a path, and the daemon never sees anything but the finished message. macOS gets the system's own dictation in every text field, so the two UIs don't share this behaviour and ADR 0002 and 0003 don't pull it into the daemon. Audio stays in the UI's memory and is dropped after transcription. Nothing is written to disk and nothing leaves the machine. The one network request is the model's download.

**It has its own crate, `concierge-dictation`.** The crate links whisper.cpp and libpipewire, and only the Linux UI should carry them, not the daemon or the CLI. Its API is blocking and needs no async runtime; the UI calls it from a background thread. `Dictation` owns the model: whether it's on disk, the download and the whisper.cpp context, which loads once and is reused for every recording. `Recording` is one take, with a live input level for the button, the time recorded and `finish`, which transcribes. The crate builds on macOS with the same API, and every call there returns `Unsupported`.

**A dictation belongs to the composer that started it.** The Main window builds a new composer each time the user opens a Task, so a dictation can outlast the composer that began it. Only the composer that started a dictation can finish or cancel it; any other shows the button disabled. Closing that composer, which switching Task does, stops a recording or a microphone still starting and closes the download question. A download already under way finishes but doesn't start the microphone, unless a composer presses the button while it runs and so takes it over.

**It records through PipeWire's own API**, with the `pipewire` crate Computer use already links (ADR 0022). The other options all reach the same PipeWire server through a compatibility layer, and some of those layers are optional:

- `cpal` speaks ALSA, which reaches PipeWire only through the `pipewire-alsa` plugin. NixOS installs it only with `services.pipewire.alsa.enable`; without it, ALSA opens the hardware directly or finds nothing.
- The PulseAudio API needs `pipewire-pulse`, which most distributions install but some minimal setups don't.
- The native API works whichever layers are installed. It adds no native dependency: the binaries already link libpipewire, and the AppImage already takes it from the host.

The stream asks for mono 32-bit float at 16 kHz, the format Whisper reads, so PipeWire's adapter converts and resamples on the server. The crate still mixes down and resamples itself if a server ever negotiates something else. A stream that doesn't start within three seconds means there is no microphone to link to, and the user is told so. A recording keeps at most five minutes of audio, about 19 MB, and the UI is told when it reaches that.

**The model is `ggml-base.en-q8_0.bin`** from `huggingface.co/ggerganov/whisper.cpp`: Whisper base, English only, quantised to 8 bits, 81,781,811 bytes. It is about half the size of the full-precision base model and nearly as accurate, and it transcribes a minute of speech in a few seconds on a laptop CPU. The code pins it to a fixed revision of the repository and to its SHA-256. It downloads on first use into `$XDG_DATA_HOME/concierge/models`, beside the daemon's data. The UI asks before it starts the download. The download writes `<model>.part`, locks that file so two downloads can't interleave, resumes it with an HTTP range request after a failure, and renames it into place only when the size and checksum match. A checksum mismatch deletes the part. Downloading uses ureq with rustls over ring and Mozilla's roots compiled in, so it behaves the same on every distribution and in the AppImage.

**whisper.cpp is built from source** by `whisper-rs-sys`, with CMake, a C++ compiler and bindgen. It runs on the CPU only, with no GPU features and no OpenMP. Left alone, GGML builds for the build machine's own processor (`-march=native`), and a release built on a new machine would crash on an older one. `.cargo/config.toml` turns that off and targets AVX2, FMA and F16C, which x86-64 laptops and desktops have had since about 2015. On a processor without them, `Dictation::check_support` says so before anything downloads, and the UI hides the button there instead of crashing on the first transcription.

## Considered options

- **Dictation in the daemon.** The daemon would capture audio, hold the model and stream text to the UI. That puts a microphone and a model in a headless process that can run with no session at all, for a feature that only the Linux UI needs. It also means a protocol change for something the Mac app will never call.
- **A cloud speech API.** It needs no model download and runs well on any CPU. The user chose to keep audio on the machine, and a cloud API would also mean another account and another credential to store.
- **Shipping the model in the package.** The download would go away, but every install, the AppImage included, would grow by 78 MiB for a feature many users never touch.
- **A larger model (small.en, 181 MiB or more).** It is more accurate, but slower to download and about three times slower to transcribe on a CPU. Base is the better default for short dictation. The model is one constant, so changing it later only changes the URL, size and checksum in the code.
- **A GGML build for each CPU level, picked at run time.** GGML supports this, but only as shared libraries loaded at run time, which the static build in `whisper-rs-sys` doesn't do. If too many users have processors without AVX2, this is the way to support them.

## Consequences

- The Linux UI links whisper.cpp and libstdc++. The Nix package, the dev shell and `packaging/appimage/build-deps.sh` need CMake; the package sets `dontUseCmakeConfigure` so CMake's setup hook leaves the Cargo build alone.
- The AppImage now also needs a processor with AVX2 to dictate. Everything else in the app runs as before on processors without it.
- A desktop that runs PulseAudio alone, without PipeWire, can't dictate; the error names PipeWire. Ubuntu 24.04, the oldest system the AppImage supports (ADR 0024), uses PipeWire by default.
- whisper.cpp's own logging is switched off. When it fails, the error says what failed, not why.
- `just test` needs neither a microphone nor the network. `just test-live-dictation` downloads the model, records five seconds and prints the transcript; CI never runs it.
- Other languages need a multilingual model and a language setting. Nothing in the API stops that, but it is out of scope here.

Update (ADR 0063): The macOS UI is now the GPUI app. Its composer shows no microphone button, and dictation there is macOS's own in every text field.
