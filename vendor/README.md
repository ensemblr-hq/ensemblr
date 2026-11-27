# Patched GPUI crates

GPUI's two renderer crates, built from here instead of crates.io through
`[patch.crates-io]` in the root `Cargo.toml` (ADR 0167). Each directory is
the crates.io release at the version in its name, without its `Cargo.lock`,
and with a patch to dither soft shadows so they don't band on the 8-bit
surface. The Apple patch also compiles the shader staging helper only when
the build script precompiles Metal shaders.

| Directory | Shader | Patch |
| --- | --- | --- |
| `gpui-fast-apple-0.1.14` | `src/shaders.metal`, `shadow_fragment` | `gpui-fast-apple.patch` |
| `gpui-fast-wgpu-0.1.14` | `src/shaders.wgsl`, `fs_shadow` | `gpui-fast-wgpu.patch` |

Both crates are Apache-2.0, published by Longbridge from
`longbridge/gpui-fast`; their `LICENSE` stays beside them.

## Moving to a new GPUI release

1. Copy the new release from `~/.cargo/registry/src/*/<crate>-<version>/` to
   `vendor/<crate>-<version>/`, then delete its `Cargo.lock` and
   `.cargo-ok`.
2. Inside it, run `patch -p1 < ../<crate>.patch`. If a hunk fails, make the
   change by hand and write the patch again with
   `diff -u --label a/src/<file> --label b/src/<file> <registry file> <vendored file>`.
3. Point the `[patch.crates-io]` entry at the new directory and delete the
   old one. `Cargo.lock` must list the crate with no `source` line. If cargo
   warns that a patch was not used, the version doesn't match what
   `gpui-kit` asks for.
4. `diff -r` the directory against the registry copy. Only the files in the
   patch may differ.
5. Check both shaders, below.

## Checking the shaders

- Metal: debug builds compile the shader when a window opens
  (`runtime_shaders`), so `cargo check` doesn't catch a mistake. Compile the
  staged copy, `target/debug/build/gpui-fast-apple-*/out/stitched_shaders.metal`,
  with `xcrun -sdk macosx metal -c` (needs the Metal Toolchain:
  `xcodebuild -downloadComponent MetalToolchain`), or pass its text to
  `MTLDevice.makeLibrary(source:options:)`, which is what GPUI does.
- WGSL: parse and validate the sources the renderer builds with naga, at the
  version in `Cargo.lock`: `shaders.wgsl` followed by `shaders_storage.wgsl`,
  by `shaders_webgl.wgsl`, and the subpixel variant, each before and after
  `fast::rounded_clip::shader`. That crate's own tests in
  `src/fast/rounded_clip.rs` do the same.

Remove this directory when gpui-fast dithers shadows itself; ADR 0167 lists
the steps.
