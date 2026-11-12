# Soft shadows are dithered in a patched copy of GPUI's renderers

The owner saw heavy banding on every soft shadow in both apps, worst on the
dark theme's dialogs and popovers. GPUI renders into 8-bit `BGRA8Unorm`
targets, the window surface and gpui-fast's layer tiles alike, and never
dithers. A black shadow at 0.4 over the dark page's `#1b1a19` has about 11
grey levels to fall through, and with a 32 px blur some of those levels are
20 px wide. One level on a page that dark is a few percent of luminance, so
the steps show as rings.

The shader's math isn't at fault. It integrates the blur exactly along one
axis and with four samples along the other, and a simulation against the
exact Gaussian stays within about 1% and never ripples. No shadow recipe
helps either. A stack of small blurs sums to the same gradient and rounds
again at every draw, and a smaller blur only narrows the bands while it
changes the look. Removing the steps takes noise added before the target
rounds, and only the fragment shader can add it.

## Decision

Both apps build GPUI's two renderer crates from a copy in `vendor/`, chosen
through `[patch.crates-io]` in the root `Cargo.toml`:

- `vendor/gpui-fast-apple-0.1.14`, the Metal renderer for macOS
- `vendor/gpui-fast-wgpu-0.1.14`, the wgpu renderer for Linux

Each is the crates.io release at the same version, unchanged except for its
shader: `src/shaders.metal` and `src/shaders.wgsl`. `vendor/` is excluded
from the workspace's members, so our lints, `just boundaries` and
`rust-doctor` don't run on GPUI's code, and cargo-deny reads its licence,
Apache-2.0, like any other dependency's. The Nix packages add `vendor` to
their sources.

### The dither

The shadow fragment shaders add interleaved gradient noise `n` in [0, 1),
taken from the pixel's position, to every shadow with a blur. The noise has
to land as `n/255` on the output whatever is under the shadow. Noise in the
alpha wouldn't: the blend scales it by the colour beneath, so over a dark
page it vanishes. So the noise goes into the colour the blend adds:

- Metal blends shadows with straight alpha (`SourceAlpha,
  OneMinusSourceAlpha`), so the colour gains `n / (255 * a)`.
- wgpu blends with straight alpha (`ALPHA_BLENDING`) or, on a premultiplied
  surface, `PREMULTIPLIED_ALPHA_BLENDING`; the shader reads which from
  `globals.premultiplied_alpha` and adds `n / (255 * a)` or `n / 255`.

The noise is scaled by `smoothstep(0, 2/255, a)`, so the transparent part of
the shadow's quad gets none and the division never grows large. A shadow
with no blur draws a crisp ring and gets no noise. Because the noise is
one-sided, a dithered shadow is on average half a level lighter, which can't
be seen. The pattern is fixed to the pixel, so it doesn't flicker between
frames.

gpui-fast's rounded clips wrap each fragment's `return` at build time (Metal)
or when the shader is made (wgpu), and multiply the alpha by the clip's
coverage; the noise is scaled with it.

## Carrying it to a GPUI bump

`vendor/gpui-fast-apple.patch` and `vendor/gpui-fast-wgpu.patch` hold the
shader change. When ADR 0151's bump moves either crate to a new version:

1. Copy the new release from `~/.cargo/registry/src/*/` to
   `vendor/<crate>-<version>/`, dropping `Cargo.lock` and `.cargo-ok`.
2. Apply the patch inside it with `patch -p1 < ../<crate>.patch`. If it
   doesn't apply, make the same change by hand and write the patch again.
3. Point the `[patch.crates-io]` entry at the new directory, delete the old
   one, and check that `Cargo.lock` lists the crate with no `source`.
4. Check that only the shader differs from the release: `diff -r` against
   the registry copy.
5. Run the checks in `vendor/README.md`.

A `[patch]` entry whose version no longer matches what `gpui-kit` asks for
is ignored with a warning, and the bands come back. Read the build's
warnings after a bump.

## Dropping it

If gpui-fast dithers its shadows itself, or renders into a deeper format,
delete `vendor/`, the `[patch.crates-io]` table and the `exclude`, remove
`../vendor` from the Nix sources, and run `cargo update -p gpui-fast-apple
-p gpui-fast-wgpu --precise <version>` so the lockfile takes the crates from
crates.io again. Offering the dither to `longbridge/gpui-fast` is the way to
get there.

## Considered options

- Stack small-blur shadows in our recipes. They sum to the same gradient,
  so the bands stay, and each draw rounds again.
- Halve every blur. It halves the bands' width but leaves the steps, and
  every shadow gets visibly tighter.
- Patch through a git fork. ADR 0015 and ADR 0151 keep `allow-git` empty.
- Dither every primitive, or the whole frame. Only shadows draw wide, faint
  gradients here; noise on flat fills and text would cost a pass and be
  seen.

## Consequences

- ADR 0151's crates.io source no longer holds for these two crates.
  `Cargo.lock` has no checksum for them, so the review is of the copy in
  `vendor/`: a change there outside the shaders is a change to GPUI.
- A GPUI bump has the extra steps above.
- The macOS debug build compiles shaders at run time (`runtime_shaders`), so
  a mistake in `shaders.metal` shows when a window opens, not at build time.
  `vendor/README.md` says how to compile it first.
