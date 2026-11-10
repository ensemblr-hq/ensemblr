# The GPUI core is gpui-fast, Longbridge's fork, not a plain Zed snapshot

ADR 0015 moved GPUI onto GPUI Kit's `gpui-pre-*` crates on crates.io, each release a snapshot of one Zed commit. Both apps draw a lot of text and many views at once, and ADR 0108's 50-agent scenario spends its frame time there. Upstream GPUI builds the element tree again from scratch on every frame, except for views a caller caches by hand.

Longbridge publishes a performance fork, `gpui-fast`, that keeps every view and its layout from one frame to the next and builds again only what changed. GPUI Kit 0.9.1 can run on it through a Cargo feature. This ADR records that both apps now do, what that changes in the trust ADR 0015 described, and how to keep it current.

## Decision

Both apps run on `gpui-fast` 0.1.14. `gpui-fast` is a fork of GPUI with retained views and retained layout: a view that read nothing that changed is not rendered, laid out, prepainted or painted again, and Taffy's layout nodes survive from frame to frame. It is on crates.io as `gpui-fast` with its platform crates (`gpui-fast-platform` and the `-linux`, `-macos`, `-apple`, `-wgpu`, `-web`, `-windows` and `-macros` crates), under Apache-2.0, from the repository `longbridge/gpui-fast`. It builds on the same `gpui-pre` support crates GPUI Kit uses.

We select it through `gpui-kit` 0.9.1's `gpui-fast` feature, on the workspace's one `gpui` dependency. We do not use the `compat/` directory in the `gpui-fast` repository, which works through a `[patch.crates-io]` entry pointing at git. That route would add a git source, so `deny.toml` keeps `allow-git` empty. We also leave the feature that composes native surfaces into the window off.

The crates.io source, the `=` pins on `gpui-kit` and `gpui-component`, the `gpui` rename and the empty `allow-git` from ADR 0015 all stand.

### What changes in ADR 0015's trust

ADR 0015 trusted GPUI Kit's maintainers to republish a Zed commit faithfully. That no longer describes what runs. We now run Longbridge's own changes to the core, which are not a republication of anything in Zed's tree. `Cargo.lock` still holds a checksum for every crate, so the code we reviewed is the code we build, but the review is of a fork. Retained mode can show a stale view where upstream would not. Running with `GPUI_VIEW_RETENTION=0` draws every view from scratch each frame, as upstream does, and tells a retention bug from any other.

### How the version is held

`gpui-kit` 0.9.1 asks for `gpui-fast ^0.1.14`. `Cargo.lock` holds `gpui-fast` and every `gpui-fast-*` crate at 0.1.14, the newest release published before `gpui-kit` 0.9.1, and so the one `gpui-kit` 0.9.1 was built with. Every recipe and the Nix builds read the lockfile, so nothing moves the version unless someone updates it. Never run a plain `cargo update`.

### Two cores in the dependency tree

Every GPUI Kit 0.9.1 layer (`gpui-kit`, `gpui-base`, `gpui-component`, `gpui-kit-assets`) depends on `gpui-pre =0.3.12` unconditionally. The `gpui-fast` feature adds `gpui-fast` beside it and switches each crate to it with `extern crate gpui_fast as gpui;` and cfg'd re-exports. So `gpui-pre` still compiles, and the linker receives both cores. Avoiding that would mean patching GPUI Kit's crates.

A linker map of a debug Concierge build shows what reaches the binary from `gpui-pre`: the two constructors that register its built-in `NoAction` and `Unbind` actions in its own action registry, which nothing reads, and the generic code they call. That is 148 text sections, against about 38,400 from `gpui-fast`. No window, platform or rendering code from `gpui-pre` is linked, so one GPUI core runs.

### What retained mode asks of our code

A view that reads anything GPUI does not track must be notified, as a cached view already had to be. The shared clock is an entity whose tick notifies the views that read the time (`crates/ensemblr-ui/src/clock.rs`). Writing a global does not schedule a frame, and an entity updated or notified while a window draws counts as changed on every frame. So a canvas in prepaint reads before it writes and writes only when the value differs, and nothing updates an entity or a global on every frame. `docs/gpui.md` has the details and the places we changed.

### The app's memory budget

Retained views and retained layout stay in memory between frames. Under ADR 0108's 50-session scenario the app peaks at about 510 MB resident on `gpui-fast`, against 355 MB on `gpui-pre` 0.3.12 with the same code, so the extra 150 MB or so is the fork's. Most of it comes with the bench's diff steps. ADR 0108's budget for the app moves from 400 MB to 600 MB. The daemon's 250 MB and the 5% growth limit over the soak stay as they were.

## Considered options

- Stay on stock `gpui-pre`. Nothing new to trust and nothing to change, but every frame keeps building the whole tree. It stays the fallback: dropping the `gpui-fast` feature returns to it.
- Use the `compat/` git patch from the `gpui-fast` repository. It needs a git source, which ADR 0015 ruled out, and it would take the fork's code from a commit instead of from a published, checksummed release.
- Pin `gpui-fast` with an exact `=` version in our own manifest. A direct dependency would have to sit in a crate that never names `gpui-fast`, so it would need an unused dependency there, and the lockfile already holds the version.

## Consequences

- A bump now has three parts. Edit the `=` pins on `gpui-kit` and `gpui-component` and run `cargo update -p gpui-kit -p gpui-component`, which moves only those two and what their pins force. Then find the newest `gpui-fast` release published before that `gpui-kit` release, on crates.io, and hold it with `cargo update -p gpui-fast --precise V`, and the same for each `gpui-fast-*` crate that moved. Check the result with `cargo tree -e normal -i gpui-fast`. Read Longbridge's changelog for changes to retained mode, then run the full test list.
- A view that shows the time, an `Rc<RefCell<..>>` or any other untracked state has to be notified. A missing notify shows as a view that stops updating, not as a failing test.
- The build compiles two GPUI cores, which costs build time. Only `gpui-pre`'s action registration reaches the binaries.
- We depend on Longbridge for fixes to the core. A fix that GPUI Kit has not yet adopted waits for a `gpui-kit` release that asks for it.
- GPUI Kit 0.9.1's tree no longer has `hexf-parse` (CC0-1.0) or `libbz2-rs-sys` (bzip2-1.0.6), so their licence exceptions are gone from `deny.toml`.
