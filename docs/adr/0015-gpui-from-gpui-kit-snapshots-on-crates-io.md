# GPUI comes from GPUI Kit's crates.io snapshots, not a Zed git commit

Partly superseded by ADR 0151. We no longer trust GPUI Kit to republish a Zed commit faithfully, and GPUI no longer sits on one Zed commit: both apps run on Longbridge's `gpui-fast` fork of the core, selected through `gpui-kit`'s `gpui-fast` feature. The crates.io source, the `=` pins on `gpui-kit` and `gpui-component`, the `gpui` rename and the empty `allow-git` still stand. The text below is kept as the record of the earlier decision.

ADR 0005 picked GPUI with `gpui-component` and planned to depend on a pinned Zed git commit, because the `gpui` crate on crates.io has been stuck at 0.2.2 since October 2025. By the time phase 7 started (October 2026), `gpui-component` no longer builds against Zed's repository. Its maintainers publish GPUI as a family of `gpui-pre-*` crates on crates.io, each release a snapshot of one Zed commit (0.3.8 is `zed@279fe07`), and every `gpui-component` release requires one snapshot exactly. `gpui-kit` is the umbrella crate that depends on the matching set.

So the Linux UI depends on `gpui-kit` and `gpui-component`, both pinned with `=`, and `gpui-kit` pins the `gpui-pre` snapshot with `=` in turn. GPUI and its widgets still sit on one Zed commit and still move only when we bump them on purpose, which was the point of ADR 0005. The workspace calls `gpui-kit` by the name `gpui`, as GPUI Kit recommends, so GPUI's macros resolve through it. The UI and the widget choice in ADR 0005 stand; only where the crates come from changes.

## Considered options

- **Zed's repository at the commit a snapshot was cut from, with `[patch]` over the `gpui-pre-*` crates.** The snapshots rename every internal crate and carry their own version numbers, so a patch either fails to apply or quietly leaves a second GPUI in the build. It would also mean maintaining the mapping by hand on every bump.
- **An older `gpui-component` that still built against Zed git.** That pins the UI to a year-old GPUI and widget set to keep a dependency mechanism nobody else uses any more.

## Consequences

- There are no git sources, so `deny.toml` keeps `allow-git` empty.
- We trust GPUI Kit's maintainers to republish Zed's code faithfully. Every snapshot names its Zed commit in its description, and `Cargo.lock` holds each crate's checksum.
- Bumping GPUI means bumping `gpui-kit` and `gpui-component` together to a pair released against the same snapshot, then fixing whatever changed in their API.
- GPUI's tree brings duplicate majors of several crates and a few unmaintained ones (`ttf-parser`, `rustybuzz`, `paste`, `instant`, `rustls-pemfile`). `deny.toml` ignores those advisories by id and allows the extra licenses (Unlicense, 0BSD, CC0-1.0) only for the crates that carry them. `rust-doctor.toml` turns off its duplicate-majors rule; `cargo deny` still lists the duplicates.
- GPUI turns on `serde_json`'s `preserve_order` in any build that includes the Linux UI, `cargo clippy --workspace` among them, which makes `serde_json::Value` larger in every crate of that build.
