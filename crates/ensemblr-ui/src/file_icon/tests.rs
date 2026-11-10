use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use gpui::{DevicePixels, TestAppContext};

use super::table::{EXTENSIONS, FOLDERS, NAMES, PREFIXES, SVGS};
use super::{FILE, FOLDER, FileIcon, file, file_at, folder, folder_at, raster};

/// Every icon the tables and the fallbacks name.
fn named() -> Vec<&'static str> {
    NAMES
        .iter()
        .chain(EXTENSIONS)
        .map(|(_, icon)| *icon)
        .chain(PREFIXES.iter().map(|(_, icon, _)| *icon))
        .chain(
            FOLDERS
                .iter()
                .flat_map(|(_, (closed, open))| [*closed, *open]),
        )
        .chain([FILE, FOLDER.0, FOLDER.1])
        .collect()
}

/// Every key of the tables, prefixes included.
fn keys() -> Vec<&'static str> {
    NAMES
        .iter()
        .chain(EXTENSIONS)
        .flat_map(|(keys, _)| keys.iter().copied())
        .chain(FOLDERS.iter().flat_map(|(keys, _)| keys.iter().copied()))
        .chain(PREFIXES.iter().map(|(prefix, _, _)| *prefix))
        .collect()
}

#[test]
fn every_icon_the_tables_name_has_an_svg() {
    for name in named() {
        assert!(FileIcon(name).svg(false).is_some(), "{name}");
    }
}

#[test]
fn every_svg_is_one_the_tables_name() {
    let named = named().into_iter().collect::<HashSet<_>>();
    for (name, _, _) in SVGS {
        assert!(named.contains(name), "{name} is bundled but never drawn");
    }
}

#[test]
fn no_icon_is_bundled_twice() {
    let mut seen = HashSet::new();
    for (name, _, _) in SVGS {
        assert!(seen.insert(*name), "{name}");
    }
}

#[test]
fn tables_are_lower_case() {
    for key in keys() {
        assert_eq!(key, key.to_ascii_lowercase(), "{key}");
    }
}

#[test]
fn no_key_is_in_two_rows_of_a_table() {
    let tables: [Vec<&str>; 3] = [
        NAMES
            .iter()
            .flat_map(|(keys, _)| keys.iter().copied())
            .collect(),
        EXTENSIONS
            .iter()
            .flat_map(|(keys, _)| keys.iter().copied())
            .collect(),
        FOLDERS
            .iter()
            .flat_map(|(keys, _)| keys.iter().copied())
            .collect(),
    ];
    for table in tables {
        let mut seen = HashSet::new();
        for key in table {
            assert!(seen.insert(key), "{key} is in two rows; the first wins");
        }
    }
}

#[test]
fn no_prefix_hides_behind_an_earlier_one() {
    for (at, (prefix, _, _)) in PREFIXES.iter().enumerate() {
        let earlier = PREFIXES[..at]
            .iter()
            .find(|(e, _, _)| prefix.starts_with(e));
        assert!(
            earlier.is_none(),
            "{prefix} never matches: {earlier:?} comes first"
        );
    }
}

#[test]
fn the_light_theme_draws_the_light_variant_where_there_is_one() {
    for (name, dark, light) in SVGS {
        let icon = FileIcon(name);
        assert_eq!(icon.svg(false), Some((*dark, false)), "{name}");
        let expected = light.map_or((*dark, false), |light| (light, true));
        assert_eq!(icon.svg(true), Some(expected), "{name}");
    }
}

#[test]
fn anything_unknown_is_a_plain_file() {
    assert_eq!(file("notes.zzz"), FileIcon(FILE));
    assert_eq!(file("no-extension"), FileIcon(FILE));
    assert_eq!(file(".hidden"), FileIcon(FILE));
    assert_eq!(file(""), FileIcon(FILE));
    assert_eq!(file("trailing."), FileIcon(FILE));
    assert_eq!(file_at(Path::new("/")), FileIcon(FILE));
}

#[test]
fn folders_without_an_icon_of_their_own_open_and_close() {
    assert_eq!(folder("zzz-not-a-folder-name", false), FileIcon(FOLDER.0));
    assert_eq!(folder("zzz-not-a-folder-name", true), FileIcon(FOLDER.1));
    assert_eq!(folder_at(Path::new("/"), false), FileIcon(FOLDER.0));
}

/// The name of the icon `file` gives a file called `name`.
fn of(name: &str) -> &'static str {
    file(name).name()
}

#[test]
fn exact_names_win_over_their_extension() {
    assert_eq!(of("package.json"), "nodejs");
    assert_eq!(of("schema.json"), "json");
    assert_eq!(of("pyproject.toml"), "python-misc");
    assert_eq!(of("deny.toml"), "toml");
    assert_eq!(of("Cargo.toml"), "toml");
    assert_eq!(of("uv.lock"), "uv");
    assert_eq!(of("Cargo.lock"), "lock");
    assert_eq!(of("flake.lock"), "lock");
    assert_eq!(of("go.mod"), "go-mod");
    assert_eq!(of("go.sum"), "go-mod");
    assert_eq!(of("AGENTS.md"), "agent");
    assert_eq!(of("CLAUDE.md"), "claude");
    assert_eq!(of("GLOSSARY.md"), "markdown");
    assert_eq!(of("justfile"), "just");
    assert_eq!(of("Makefile"), "makefile");
    assert_eq!(of("flake.nix"), "nix");
    assert_eq!(of("biome.json"), "biome");
    assert_eq!(of("pnpm-lock.yaml"), "pnpm");
    assert_eq!(of("yarn.lock"), "yarn");
    assert_eq!(of("bun.lock"), "bun");
    assert_eq!(of("Dockerfile"), "docker");
    assert_eq!(of("compose.yaml"), "docker");
    assert_eq!(of("other.yaml"), "yaml");
}

#[test]
fn dot_files_match_by_their_whole_name() {
    assert_eq!(of(".gitignore"), "git");
    assert_eq!(of(".gitattributes"), "git");
    assert_eq!(of(".gitmodules"), "git");
    assert_eq!(of(".envrc"), "console");
    assert_eq!(of(".env"), "tune");
    assert_eq!(of(".editorconfig"), "editorconfig");
    assert_eq!(of(".dockerignore"), "docker");
    assert_eq!(of(".npmrc"), "npm");
    assert_eq!(of(".bashrc"), "console");
    // Through the `.env.` prefix, and exact beats prefix.
    assert_eq!(of(".env.local"), "tune");
    assert_eq!(of(".env.example"), "tune");
    assert_eq!(of(".env.d.ts"), "typescript-def");
}

#[test]
fn prefixes_cover_licences_readmes_and_config_families() {
    assert_eq!(of("LICENSE"), "license");
    assert_eq!(of("LICENSE-APACHE"), "license");
    assert_eq!(of("LICENSE-MATERIAL-ICON-THEME"), "license");
    assert_eq!(of("README.md"), "readme");
    assert_eq!(of("README"), "readme");
    assert_eq!(of("CHANGELOG.md"), "changelog");
    assert_eq!(of("tsconfig.build.json"), "tsconfig");
    assert_eq!(of("vite.config.ts"), "vite");
    assert_eq!(of("eslint.config.js"), "eslint");
    assert_eq!(of(".prettierrc"), "prettier");
    assert_eq!(of("Dockerfile.dev"), "docker");
}

#[test]
fn a_prefix_is_a_whole_word_and_yields_to_a_known_extension() {
    // In this repository: a Rust test module and the bundled SVGs.
    assert_eq!(of("copying.rs"), "rust");
    assert_eq!(of("readme.svg"), "svg");
    assert_eq!(of("license.svg"), "svg");
    assert_eq!(of("tsconfig.svg"), "svg");
    assert_eq!(of("webpack.svg"), "svg");
    assert_eq!(of("LicenseKey.tsx"), "react_ts");
    assert_eq!(of("readme_parser.rs"), "rust");
    assert_eq!(of("compose.rs"), "rust");
    // Their own files keep the prefix's icon.
    assert_eq!(of("LICENSE.txt"), "license");
    assert_eq!(of("README.rst"), "readme");
    assert_eq!(of("COPYING.LESSER"), "license");
    assert_eq!(of("tsconfig.build.json"), "tsconfig");
    assert_eq!(of("vite.config.mts"), "vite");
    assert_eq!(of(".eslintrc.cjs"), "eslint");
}

#[test]
fn extensions_ignore_case() {
    assert_eq!(of("App.TSX"), "react_ts");
    assert_eq!(of("Scan.JPEG"), "image");
    assert_eq!(of("main.RS"), "rust");
    assert_eq!(of("NOTES.MD"), "markdown");
    assert_eq!(of("Data.CSV"), "table");
}

#[test]
fn the_longest_extension_wins() {
    assert_eq!(of("index.d.ts"), "typescript-def");
    assert_eq!(of("index.ts"), "typescript");
    assert_eq!(of("a.test.ts"), "test-ts");
    assert_eq!(of("a.spec.ts"), "test-ts");
    assert_eq!(of("a.test.js"), "test-js");
    assert_eq!(of("a.test.tsx"), "test-jsx");
    assert_eq!(of("a.ts.map"), "json");
}

#[test]
fn languages_take_their_own_icons() {
    for (name, icon) in [
        ("main.rs", "rust"),
        ("app.py", "python"),
        ("main.go", "go"),
        ("a.c", "c"),
        ("a.cpp", "cpp"),
        ("a.h", "h"),
        ("a.kt", "kotlin"),
        ("a.swift", "swift"),
        ("a.zig", "zig"),
        ("a.vue", "vue"),
        ("a.svelte", "svelte"),
        ("a.astro", "astro"),
        ("a.scss", "sass"),
        ("a.sql", "database"),
        ("a.proto", "proto"),
        ("a.wgsl", "shader"),
        ("a.sh", "console"),
        ("a.ps1", "powershell"),
        ("a.yml", "yaml"),
        ("a.xml", "xml"),
        ("a.mdx", "mdx"),
        ("a.txt", "document"),
        ("a.pdf", "pdf"),
        ("a.svg", "svg"),
        ("a.mp3", "audio"),
        ("a.mp4", "video"),
        ("a.zip", "zip"),
        ("a.woff2", "font"),
        ("a.diff", "diff"),
        ("a.pem", "key"),
        ("a.crt", "certificate"),
        ("a.wasm", "webassembly"),
        ("a.docx", "word"),
        ("a.pptx", "powerpoint"),
        ("a.xlsx", "table"),
    ] {
        assert_eq!(of(name), icon, "{name}");
    }
}

#[test]
fn a_path_takes_its_last_component() {
    assert_eq!(
        file_at(Path::new("crates/ensemblr-ui/src/lib.rs")).name(),
        "rust"
    );
    assert_eq!(file_at(Path::new("/a/b/Cargo.lock")).name(), "lock");
    assert_eq!(
        folder_at(Path::new("/repo/.github"), false).name(),
        "folder-github"
    );
    assert_eq!(
        folder_at(Path::new("a/b/src"), true).name(),
        "folder-src-open"
    );
}

#[test]
fn folders_with_an_icon_of_their_own_open_and_close() {
    for (name, closed) in [
        ("src", "folder-src"),
        (".github", "folder-github"),
        (".git", "folder-git"),
        ("tests", "folder-test"),
        ("__tests__", "folder-test"),
        (".claude", "folder-claude"),
        (".agents", "folder-robot"),
        (".cargo", "folder-rust"),
        (".context", "folder-context"),
        (".ensemblr", "folder-config"),
        (".vscode", "folder-vscode"),
        ("crates", "folder-lib"),
        ("node_modules", "folder-node"),
        ("target", "folder-target"),
        ("docs", "folder-docs"),
        ("SRC", "folder-src"),
    ] {
        assert_eq!(folder(name, false).name(), closed, "{name}");
        assert_eq!(
            folder(name, true).name(),
            format!("{closed}-open"),
            "{name}"
        );
    }
}

#[test]
fn the_repository_s_own_names_all_have_an_icon() {
    for name in [
        "Cargo.toml",
        "Cargo.lock",
        "flake.nix",
        "flake.lock",
        "justfile",
        "AGENTS.md",
        "CLAUDE.md",
        "GLOSSARY.md",
        "LICENSE",
        "README.md",
        ".envrc",
        ".gitignore",
        "rust-toolchain.toml",
        "rustfmt.toml",
        "clippy.toml",
        "deny.toml",
        "package.json",
        "tsconfig.json",
        "index.html",
    ] {
        assert_ne!(of(name), FILE, "{name}");
    }
    for name in [
        ".agents",
        ".cargo",
        ".claude",
        ".config",
        ".context",
        ".ensemblr",
        ".github",
        ".git",
        ".vscode",
        ".zed",
        ".idea",
        "apps",
        "crates",
        "docs",
        "integrations",
        "packaging",
        "scripts",
        "src",
        "tests",
        "assets",
        "node_modules",
        "target",
        "dist",
        "build",
        "public",
        "lib",
        "bin",
        "examples",
        "benches",
        "fonts",
        "icons",
        "images",
        "schemas",
        "migrations",
        "resources",
        "playground",
    ] {
        assert_ne!(folder(name, false).name(), FOLDER.0, "{name}");
    }
}

#[gpui::test]
fn every_icon_draws_at_its_exact_side(cx: &mut TestAppContext) {
    let side = DevicePixels(28);
    for (name, _, light) in SVGS {
        for theme in [false, true].into_iter().filter(|l| !l || light.is_some()) {
            let image = cx
                .update(|cx| raster(FileIcon(name), side, theme, cx))
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            let drawn = image.size(0);
            assert_eq!(drawn.width, side, "{name}");
            assert!(drawn.height <= side, "{name}");
        }
    }
}

#[gpui::test]
fn a_drawn_icon_is_kept_for_its_side_and_theme(cx: &mut TestAppContext) {
    let icon = FileIcon(FILE);
    let (first, again, larger) = cx.update(|cx| {
        (
            raster(icon, DevicePixels(28), false, cx),
            raster(icon, DevicePixels(28), false, cx),
            raster(icon, DevicePixels(32), false, cx),
        )
    });
    let (first, again, larger) = (first.unwrap(), again.unwrap(), larger.unwrap());
    assert!(Arc::ptr_eq(&first, &again));
    assert!(!Arc::ptr_eq(&first, &larger));
}
