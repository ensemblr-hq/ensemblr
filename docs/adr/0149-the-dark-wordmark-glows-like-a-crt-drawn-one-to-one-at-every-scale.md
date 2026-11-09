# The dark wordmark glows like a CRT, drawn 1:1 at every scale

ADR 0137 turned down the brand guide's CRT glow on the welcome screen's wordmark for two reasons. The kit's pre-rendered picture brought its own near-black ground, which showed as a box on the app's dark grey, and its 3 px scanlines beat when the picture was scaled to the window. The owner asked for the effect again with a fix for each: render it on a clear ground, and never scale it.

## Decision

**The dark theme's wordmark wears the guide's bloom and scanlines, and nothing else does.** That is the wordmark `Lockup` draws on the welcome screen and on onboarding's Welcome. The coloured e, the tray glyphs, the app icon, the symbolic icon, the title band, the chrome's colours and Concierge stay as they were. The kit's own exported files stay flat as well, as the guide asks: these renders are app assets only. The wordmark still holds still.

**The look is the kit's `.crt` rules on a clear ground.** The bloom is `drop-shadow(0 0 4px rgba(150,200,255,.5)) drop-shadow(0 0 26px rgba(70,110,240,.32))`. The scanlines are the kit's 1 px line every 3 px at 32% black, applied as RGB × 0.68 with alpha kept, so they darken the letters and the bloom and leave the window's ground alone. The kit's radial near-black ground is dropped, and wherever the artwork's alpha is 0 the window shows through. The 26 px shadow still has 2/255 alpha 40 px from the letters, so each picture keeps 64 px of room on every side, where every edge pixel is fully clear. A test holds that for every render.

**There is one render per scale step, and each is drawn 1:1.** The steps are every quarter from 1x to 3x. `lockup::source` takes the display's exact step, or the next one up between steps, and 3x above 3x. GPUI's `paint_image` snaps an image to device pixels by rounding each edge on its own, so a box sized in logical pixels can come out a pixel short and be resampled. The lockup therefore sizes the picture from its own pixel size over its step's scale; at that step it covers exactly that many device pixels wherever it lands. The scanlines are drawn on the finished raster in device rows, because CSS pixels fall between rows at a fractional scale: a line round(s) rows thick (1 at least) every round(3s) rows, starting at row 0.

**The layout box stays the letters'.** The wordmark still takes 356.5 × 64 at the hero size. The picture sits inside that box at −64 px on both axes, so nothing on the welcome screen or onboarding moves, and the bloom spills over whatever lies around it. The welcome screen's cached view sets no content mask. The content panel (`chrome::panel`) and onboarding's scrolling page do clip to their own bounds, but even in the smallest window, 960 × 600, the wordmark sits far enough inside both that the bloom is down to 1/255 or less where an edge cuts it. The closest is onboarding's panel top, 55 px above the letters. A scrolled onboarding page clips the bloom along with everything else on it.

**Light stays flat until the owner chooses.** Its renders are made again at the same nine steps, as the letters' box alone. The effect on light was rendered for comparison only and isn't shipped.

**Every render is drawn from the kit's vector.** 0137's three renders per theme were the kit's 1036 × 186 export, resized. These are drawn by Chrome at each scale from the SVG in the kit's `climb/`. `WORD_ASPECT` came from that trimmed export and is half a percent narrower than the vector's ink, so each render fits the measured ink box to `WORD_HEIGHT` × `WORD_ASPECT` on each axis separately, which is what the resized renders did.

## Considered options

- **Scanlines in CSS, as the kit draws them.** A `repeating-linear-gradient` in CSS pixels lands between device rows at 1.25x, 1.5x and the other fractional scales, and beats.
- **One 3x render, scaled to the window.** That is 0137's beat.
- **Drawing the effect live in GPUI.** GPUI has no shader and no blur for an image, and patching or forking it is ruled out.
- **40 px of room for the bloom.** It leaves a faint edge, 2/255 to 3/255 alpha, around the picture.
- **Sizing the picture as letters plus room in logical pixels.** GPUI's per-edge rounding makes it a pixel narrower at some origins, and a 1 px squeeze resamples every row.
- **The effect on the light theme.** Rendered for comparison. The owner chooses.

## Consequences

- 0137's "No CRT glow" paragraph, and the CRT entry in its considered options, are superseded. The rest of 0137 stands.
- 18 renders, 1.4 MB in the binary, where six took 160 KB.
- The bloom reaches 64 px past the wordmark's box, under the welcome screen's sentence and onboarding's title.
- Between steps, at 1.1x for instance, the next step up is scaled down as before, and its scanlines can beat a little there.
- The light wordmark is drawn again from the vector: the same box, sharper at 1x.

## How the renders were made

On a copy of the kit at `~/.local/share/concierge/scratch/01a1b01d-69ea-739a-9d3c-15fa17f442d5/identity-crt/`, with the original left alone. `lib.js` and `mark.js` are copied unchanged from `identity/climb/`. `scene.html` is copied with these additions:

```diff
@@ -31,6 +31,11 @@
   .px > div { display: flex; flex-direction: column; align-items: center; gap: 8px; }
+  /* The app's welcome wordmark (Ensemblr ADR 0149): .crt's bloom on a clear ground, no scanlines;
+     render-app-wordmarks.sh draws those on the finished raster, in device rows. */
+  .app { width: max-content; }
+  .app svg { display: block; }
+  .app.bloom { filter: drop-shadow(0 0 4px rgba(150,200,255,.5)) drop-shadow(0 0 26px rgba(70,110,240,.32)); }
 </style>
@@ -104,6 +109,7 @@
+  if (what === 'app') return `<div class="app${q.get('crt') ? ' bloom' : ''}" data-h="200">${wordmarkSVG({ opt, tier: 'hero', theme })}</div>`;
   if (what === 'word') return `<div style="padding:24px" data-h="${q.get('h') || 160}">${wordmarkSVG({ opt, tier: q.get('tier') || 'hero', theme })}</div>`;
@@ -112,7 +118,24 @@
 };
 
+// ?what=app&ink=x,y,w,h&pad=P: the letters' inked box (x,y,w,h in the SVG's units, measured from a
+// render without ink=) drawn exactly 64 px tall and 64 × 1036/186 px wide, the app's WORD_HEIGHT
+// and WORD_ASPECT, with P px of clear room on every side. WORD_ASPECT came from the kit's trimmed
+// 1036 × 186 export, half a percent narrower than the vector's ink, so the box fills each axis on
+// its own, as the app's flat renders always have. Without ink= the word stands 200 px tall at the
+// page's top left, for measuring.
+function fitApp() {
+  if (scene !== 'asset' || q.get('what') !== 'app' || !q.get('ink')) return;
+  const [x, y, w, h] = q.get('ink').split(',').map(Number);
+  const pad = Number(q.get('pad') || 0), H = 64, W = H * 1036 / 186, ux = w / W, uy = h / H;
+  const svg = document.querySelector('.app svg.wm');
+  svg.setAttribute('viewBox', `${x - pad * ux} ${y - pad * uy} ${w + 2 * pad * ux} ${h + 2 * pad * uy}`);
+  svg.setAttribute('preserveAspectRatio', 'none');
+  svg.setAttribute('width', W + 2 * pad);
+  svg.setAttribute('height', H + 2 * pad);
+}
+
 // Build after the fonts load: Option 2's slant comes from the type's measured italic angle.
-fontsReady().then(() => { root.innerHTML = SCENES[scene](); finishWordmarks(); document.body.dataset.ready = '1'; });
+fontsReady().then(() => { root.innerHTML = SCENES[scene](); finishWordmarks(); fitApp(); document.body.dataset.ready = '1'; });
```

The renders came from this checkout's root with Chrome 157 and ImageMagick 7.1 on Linux, running:

```sh
~/.local/share/concierge/scratch/01a1b01d-69ea-739a-9d3c-15fa17f442d5/identity-crt/render-app-wordmarks.sh \
  apps/ensemblr/crates/ensemblr-app/assets/brand \
  ~/.local/share/concierge/scratch/01a1b01d-69ea-739a-9d3c-15fa17f442d5/identity-crt/preview
```

It measured the ink box as `5.8175,-147.8875,843.5250,150.5712` in the SVG's units. The script, beside `scene.html` in the copy:

```bash
#!/usr/bin/env bash
# Renders Ensemblr's welcome wordmark for the app (Ensemblr ADR 0149): one picture per display
# scale, every quarter step from 1x to 3x, each drawn 1:1 by the app.
#   wordmark-dark@<s>x.png   CRT: .crt's bloom on a clear ground, 64 px of room a side, scanlines
#   wordmark-light@<s>x.png  flat, the letters' box alone
#   PREVIEWDIR/wordmark-light-crt@<s>x.png  the light wordmark with the effect, for comparing only
# The bloom's 26 px shadow still has 2/255 alpha 40 px out; at 64 px it is 0, so no edge shows.
# Usage: render-app-wordmarks.sh OUTDIR PREVIEWDIR
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="$1" preview="$2"
mkdir -p "$out" "$preview"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
page="file://$here/scene.html?opt=1&pal=blue&scene=asset&what=app"

chrome() { # scale window-size query, then --screenshot=FILE or --dump-dom
  google-chrome-stable --headless=new --disable-gpu --hide-scrollbars \
    --default-background-color=00000000 --user-data-dir="$work/profile" \
    --force-device-scale-factor="$1" --window-size="$2" --virtual-time-budget=8000 \
    "$4" "$page$3" 2>/dev/null
}

# 1. The letters' inked box, in the SVG's units: the word 200 px tall, rendered at 4x and trimmed.
chrome 4 1200,300 "" --screenshot="$work/measure.png" >/dev/null
read -r vx vy vw vh <<<"$(chrome 4 1200,300 "" --dump-dom | grep -o 'viewBox="[^"]*"' | head -1 | cut -d'"' -f2)"
read -r iw ih ix iy <<<"$(magick "$work/measure.png" -format '%@' info: | tr 'x+' '  ')"
ink=$(awk -v vx="$vx" -v vy="$vy" -v vh="$vh" -v ix="$ix" -v iy="$iy" -v iw="$iw" -v ih="$ih" \
  'BEGIN { u = vh / 800; printf "%.4f,%.4f,%.4f,%.4f", vx + ix * u, vy + iy * u, iw * u, ih * u }')
echo "ink box: $ink (viewBox $vx $vy $vw $vh)"

# 2. Each scale: render, crop the picture's exact device size, and on the CRT ones darken the
#    scanline rows: a pitch of round(3s) rows, round(s) rows thick (1 at least), from row 0,
#    RGB × 0.68, alpha kept, so the ground shows through untouched wherever the art is clear.
render() { # theme pad crt scale file
  local theme=$1 pad=$2 crt=$3 s=$4 file=$5 w h pitch line
  read -r w h pitch line <<<"$(awk -v p="$pad" -v s="$s" 'BEGIN {
    r = 64 * 1036 / 186; l = int(s + 0.5); if (l < 1) l = 1
    print int((r + 2 * p) * s + 0.5), int((64 + 2 * p) * s + 0.5), int(3 * s + 0.5), l }')"
  chrome "$s" 1500,400 "&theme=$theme&ink=$ink&pad=$pad$([ "$crt" = 1 ] && echo '&crt=1')" \
    --screenshot="$work/shot.png" >/dev/null
  if [ "$crt" = 1 ]; then
    magick "$work/shot.png" -crop "${w}x${h}+0+0" +repage \
      -channel RGB -fx "j % $pitch < $line ? u * 0.68 : u" +channel "$file"
  else
    magick "$work/shot.png" -crop "${w}x${h}+0+0" +repage "$file"
  fi
  echo "$(basename "$file") ${w}x${h}$([ "$crt" = 1 ] && echo " scanlines every $pitch rows, $line thick")"
}

for s in 1 1.25 1.5 1.75 2 2.25 2.5 2.75 3; do
  render dark 64 1 "$s" "$out/wordmark-dark@${s}x.png"
  render light 0 0 "$s" "$out/wordmark-light@${s}x.png"
  render light 64 1 "$s" "$preview/wordmark-light-crt@${s}x.png"
done
```
