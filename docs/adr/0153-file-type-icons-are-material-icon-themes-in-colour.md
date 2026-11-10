# File type icons are Material Icon Theme's, in colour

ADR 0146 drew file type icons from Lucide: muted outlines, no logos, and a note that language logos would need a new ADR. The owner asked to swap the pack for something more colourful and showed Ensemblr 0.2's file tree beside this one. 0.2's tree has coloured logos and folders coloured by purpose: yellow braces for JSON, the TypeScript and HTML marks, Git's orange diamond, a green `src`.

Ensemblr and the shared crates go public under Apache-2.0, so the licence decides first:

- [vscode-icons](https://github.com/vscode-icons/vscode-icons), whose look 0.2's tree has, licenses its code under MIT, its icons under CC BY-SA 4.0, and its branded icons "under their copyright license", which it doesn't list.
- [Material Icon Theme](https://github.com/material-extensions/vscode-material-icon-theme) has one MIT licence over its code and its icons, and publishes them as the `material-icon-theme` npm package. It has over a thousand icons in one flat palette, folders coloured by purpose, and a `_light` variant of the icons that wouldn't show on a light background.
- [Catppuccin's icons](https://github.com/catppuccin/vscode-icons) are MIT too, pastel outlines in one set per Catppuccin flavour.

## Decision

**The icons are Material Icon Theme's**, copied unchanged from the `material-icon-theme` 5.40.0 package into `crates/ensemblr-ui/assets/file-icons/`, with its MIT notice beside them in `LICENSE-MATERIAL-ICON-THEME`. Only the icons the mapping names are bundled: 213 SVGs, about 130 KB. This replaces ADR 0146's Lucide glyphs and its rule against logos. The rest of 0146 stands: Zed's file icons never come here, and both apps draw through the one mapping in `ensemblr_ui::file_icon`.

**A logo says what format a file is.** Material draws the Rust, TypeScript, Nix, Docker and Git marks, among others. Each appears only beside a file or folder of its own technology, the way file icons in every editor use them, and none stands for Ensemblr or Concierge.

**The mapping follows Material's own**, from its `fileIcons.ts`, `folderIcons.ts` and `languageIcons.ts`, cut to the files a code or document folder usually holds. A file's whole name wins, then a prefix that starts it as a word (`LICENSE-APACHE`, `README.md`, `vite.config.ts`), then its longest known extension, so `index.d.ts` and `a.test.ts` read apart from `index.ts`; anything else is a plain file. A prefix yields to a known extension its files don't end in, so `copying.rs` is Rust and `readme.svg` an SVG. A folder with an icon of its own has an open and a closed one. Where Material has no entry (`.ensemblr`, `packaging`), the closest Material icon stands in; where it has none that reads right (`nix`, `.o`), the plain one does.

**Each icon is drawn in colour, one to one.** GPUI's `svg()` paints an SVG as a mask in one colour, and `img()` rasterizes an SVG at twice its own size and resamples it, which leaves a 14 px icon ragged on a 1x display. `FileIcon::render` rasterizes each icon at its side in whole device pixels through GPUI's own `SvgRenderer`, keeps the picture per icon, theme and side, and draws it with `img()`, one to one at 1x, 1.5x and 2x. At 1.25x a 14 px icon is 17.5 device pixels, and GPUI snaps its box to 17 or 18 by where it starts, so some rows resample it slightly. Under the light theme an icon with a `_light` variant draws that one.

**Files show their colours wherever they appear**: Ensemblr's file tree, Go to File, file search, the diff header and Changes rows, preview tabs, the palette, attachments and chips, and the timeline's file grid and diff summary in both apps. An ignored entry's icon dims with its name. What isn't a file type, such as an image attachment or a terminal selection, keeps its tinted Lucide glyph; a field that holds either is a `Glyph`.

## Considered options

- **vscode-icons.** The closest to 0.2's look, ruled out by share-alike icons and brand terms nobody wrote down.
- **Catppuccin's icons.** MIT and theme-aware, but quieter than what the owner showed.
- **Lucide's glyphs, tinted per kind.** Keeps 0146's licence and look, but they stay outlines, and the owner asked for another pack.

## Consequences

- Eleven of the twelve Lucide SVGs ADR 0146 added go. `file-diff` stays: the Checks threads use it.
- A new kind of file is a row in the tables under `crates/ensemblr-ui/src/file_icon/` and, for a new icon, its SVG from the same package version. The tests check that every icon named has an SVG, that every SVG is named, and that each one draws at its exact size.
- Bumping Material Icon Theme means copying the SVGs again from the new version and changing the version in the module docs under `file_icon/` and here.
- Each icon costs a texture of its side squared in device pixels per theme and size, made the first time it shows.
