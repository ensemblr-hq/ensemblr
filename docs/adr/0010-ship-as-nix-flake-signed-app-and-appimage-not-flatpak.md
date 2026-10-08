# Ship as a Nix flake, a signed .app and an AppImage, not a Flatpak

On Linux, Concierge ships as a Nix flake with a home-manager module that runs the daemon as a systemd user unit and starts the UI at login, plus an AppImage for everyone not on Nix. The AppImage installs its own systemd user unit the first time it runs. On macOS it ships as a `.app` signed with a Developer ID and notarized, which carries the launchd agent for the daemon.

Flatpak would be the obvious Linux choice, but we don't use it. Its sandbox gets in the way of what Concierge does: starting the user's own `claude` from their `PATH`, running bubblewrap sandboxes of its own (ADR 0004), and giving Tasks Home or Full access.

On the Mac we pay for a Developer ID instead of signing ad hoc. macOS ties Screen Recording, Accessibility and Microphone permissions to the code signature, so with an ad-hoc signature every rebuild would reset the grants that Computer use and voice input depend on.
