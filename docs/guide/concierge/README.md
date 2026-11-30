# Concierge

Concierge gives Claude work outside code repositories: sorting invoices, planning a trip, summarizing documents, renaming a photo archive. You describe the job in plain language, Claude does it in the Folders you allow, and the files it makes or changes show up next to the conversation. This guide covers installing Concierge, setting it up, and finding your way around. The other pages cover each feature in detail.

Concierge is a background service plus an app. The service (the daemon) runs the agents, keeps your history and runs Automations, so work continues when no window is open. The app is the window you look at and type in. It also puts an icon in the tray on Linux and in the menu bar on macOS, and it provides the Quick panel for asking a question from anywhere.

Concierge doesn't hold Claude, Codex or Pi credentials. It drives the Claude Code, Codex or Pi program installed on your computer, so you need at least one of them installed and signed in.

## Install and sign in

Pick the page for your system and follow it:

- [Installing Concierge on Linux](../../linux-install.md): the Nix flake, with or without home-manager, or the AppImage for x86_64 distributions with glibc 2.39 or newer.
- Drag `Concierge.app` from the DMG into Applications, or run `brew install --cask ensemblr-hq/tap/concierge`. Concierge needs macOS 14 or later on Apple silicon or Intel. [Installing Concierge on macOS](../../macos-install.md)
