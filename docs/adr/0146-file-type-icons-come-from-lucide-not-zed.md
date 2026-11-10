# File type icons come from Lucide, not Zed

Partly superseded by ADR 0153. File type icons are Material Icon Theme's, in colour and with logos, drawn through the same `ensemblr_ui::file_icon`. Zed's icons still never come here. The text below is kept as the record of the earlier decision.

Ensemblr's file tree drew the same outline file for every file and a plain folder for every folder. The owner asked for proper file type icons and suggested taking Zed's. Ensemblr and the shared crates go public under Apache-2.0, and no GPL code or asset may enter them (ADR 0103), so where the icons come from is a licence question first.

Zed keeps its file type icons in [`assets/icons/file_icons/`](https://github.com/zed-industries/zed/tree/main/assets/icons/file_icons) and maps names to them in its `file_icons` crate. Both the [`assets`](https://github.com/zed-industries/zed/blob/main/crates/assets/Cargo.toml) crate that embeds them and the [`file_icons`](https://github.com/zed-industries/zed/blob/main/crates/file_icons/Cargo.toml) crate declare `GPL-3.0-or-later`, and Zed's README says its source is GPL-3.0-or-later except for components marked Apache-2.0. The one licence notice in that tree, [`assets/icons/LICENSES`](https://github.com/zed-industries/zed/blob/main/assets/icons/LICENSES), is Lucide's ISC licence and covers the UI icons Zed drew from Lucide, not the file icons. The file icons were added piece by piece by Zed's team and contributors, and many are language and tool logos (Rust, Nix, Docker, GitHub), which carry trademark terms on top of copyright.

## Decision

**Zed's file icons are not copied, traced or redrawn.** They are GPL with no permissive grant of their own.

**The icons are Lucide's**, from the 1.43.0 release gpui-kit already bundles, under the ISC licence in `crates/ensemblr-ui/assets/icons/LICENSE-LUCIDE`. Lucide is the set every other icon in both apps comes from, at the same 2 px stroke, so the tree keeps one look. Twelve new SVGs join the ones the crate already served: `file-cog`, `file-diff`, `file-digit`, `file-key`, `file-lock`, `file-terminal`, `folder-check`, `folder-code`, `folder-cog`, `folder-git-2`, `scale` and `snowflake`.

**No brand logos.** Lucide has none, and a neutral glyph stands in where Zed shows a logo: a snowflake for Nix, a container for Docker, a package for a manifest, the branch for Git's own files. A generic snowflake is not the NixOS mark.

**One mapping, in `ensemblr_ui::file_icon`, for both apps.** It looks up a file's whole name first (`Cargo.toml` is a manifest, `Cargo.lock` a lock file, `AGENTS.md` and `CLAUDE.md` an agent's instructions), then a prefix (`LICENSE*`, `README*`, `.env.*`), then the extension, ignoring case, and falls back to the plain file. `.git`, `.github`, `src`, `tests` and the config folders have glyphs of their own; other folders open and close. `docs` has none, because Lucide has no folder that reads as documents. Ensemblr's file tree, Go to File, file search, diff header, Checks threads and attachments, the timeline's diff summary, and Concierge's Outputs, attachments and file grid all draw through it.

**The tree stays quiet.** Every glyph takes the muted tint at the size its place already used. Dot-files' names are muted the way ignored entries' already were.

## Considered options

- **Zed's icons.** Ruled out by their licence.
- **Material Icon Theme's icons** (MIT). Permissive, but coloured and mostly logos, so each would need a trademark check, and they would look unlike every other icon in the apps.
- **Drawing our own.** Possible, but Lucide already has a file-shaped glyph for nearly every kind the tree shows.

## Consequences

- Concierge's own file-kind glyphs go away; its `FileKind` stays for previews only. A Markdown Output now shows the text file glyph instead of the pen.
- A new kind of file is one line in a table in `file_icon.rs`, and its tests check every glyph is one the assets serve.
- If the owner wants language logos later, each one needs its licence and its trademark policy checked and a new ADR.
