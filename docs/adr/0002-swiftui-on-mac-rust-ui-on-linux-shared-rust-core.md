# SwiftUI on macOS, a custom Rust UI on Linux, one shared Rust core

Amended by ADR 0219.

Superseded by ADR 0063. macOS runs the same GPUI app as Linux, with no Liquid Glass and no vibrancy, so there is no SwiftUI app. The shared Rust core and the line between core and UI still stand. The text below is kept as the record of the earlier decision.

Concierge has two UIs on purpose. On macOS the interface is SwiftUI/AppKit, so every surface and control gets Apple's real Liquid Glass, morphing and interactive lensing included. On Linux it's a custom-drawn Rust UI that doesn't touch GTK or Qt, so it looks the same on every desktop. It must run natively on Wayland. Both UIs sit on one Rust core that owns everything that isn't pixels: Tasks, the Claude Code protocol, Automations and their Triggers, and storage.

We chose this over a single Rust UI that draws on top of a system glass backdrop. That option meant less code, but its controls would only have looked like glass, and real Liquid Glass on the Mac was the requirement. We accepted building and maintaining two UIs, so the line between core and UI has to stay strict. Any behaviour that isn't presentation goes in the core, or the two platforms will drift apart.

The Mac app supports macOS 15 and later. On 26 and later it uses Liquid Glass. On 15 it falls back to the older vibrancy materials, and APIs that are new in 27, such as interactive glass and the changed tint compositing, sit behind `#available` checks. That leaves us maintaining two visual paths on the Mac.

The Linux UI is built first (ADR 0005), and the SwiftUI app comes after it on top of the same daemon.
