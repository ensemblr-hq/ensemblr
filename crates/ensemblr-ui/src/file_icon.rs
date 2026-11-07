//! The icon for a file or folder, from its name: one glyph per kind, the
//! way Zed's file icons work, drawn from Lucide (ISC licence,
//! `assets/icons/LICENSE-LUCIDE`). Zed's own file icons are GPL and never
//! come here (ADR 0144). Both apps draw a file through this: Ensemblr's
//! file tree, Go to File, diff header and attachments, and the timeline's
//! chips and file grid in both.
//!
//! A file's exact name wins over its extension, so `Cargo.toml` reads as a
//! manifest and `Cargo.lock` as a lock file; names and extensions compare
//! without case. Anything unknown is a plain file.

use gpui::assets::IconName;

macro_rules! svg {
    ($name:literal) => {
        (
            concat!("icons/", $name, ".svg"),
            include_bytes!(concat!("../assets/icons/", $name, ".svg")),
        )
    };
}

/// The Lucide icons this module draws that neither gpui-kit's default
/// bundle nor `assets::EXTRA` serves, by the path an `Icon` asks for.
pub(crate) const SVGS: &[(&str, &[u8])] = &[
    svg!("file-cog"),
    svg!("file-diff"),
    svg!("file-digit"),
    svg!("file-key"),
    svg!("file-lock"),
    svg!("file-terminal"),
    svg!("folder-check"),
    svg!("folder-code"),
    svg!("folder-cog"),
    svg!("folder-git-2"),
    svg!("scale"),
    svg!("snowflake"),
];

/// Whole file names, lower-cased, and their glyphs.
const NAMES: &[(&[&str], IconName)] = &[
    (
        &[
            "cargo.lock",
            "flake.lock",
            "package-lock.json",
            "yarn.lock",
            "pnpm-lock.yaml",
            "bun.lock",
            "bun.lockb",
            "gemfile.lock",
            "poetry.lock",
            "uv.lock",
            "composer.lock",
            "go.sum",
        ],
        IconName::FileLock,
    ),
    (
        &[
            "cargo.toml",
            "package.json",
            "pyproject.toml",
            "go.mod",
            "gemfile",
            "composer.json",
            "deno.json",
        ],
        IconName::Package,
    ),
    (
        &[
            "dockerfile",
            "containerfile",
            ".dockerignore",
            "compose.yml",
            "compose.yaml",
            "docker-compose.yml",
            "docker-compose.yaml",
        ],
        IconName::Container,
    ),
    (
        &["agents.md", "claude.md", "gemini.md", ".cursorrules"],
        IconName::Bot,
    ),
    (
        &[
            "justfile",
            ".justfile",
            "makefile",
            "gnumakefile",
            "procfile",
            ".envrc",
        ],
        IconName::FileTerminal,
    ),
    (
        &[
            ".gitignore",
            ".gitattributes",
            ".gitmodules",
            ".git-blame-ignore-revs",
            ".mailmap",
        ],
        IconName::GitBranch,
    ),
    (
        &[".editorconfig", "rust-toolchain", "rust-toolchain.toml"],
        IconName::FileCog,
    ),
    (&[".env"], IconName::FileKey),
];

/// Names that start so, lower-cased: `LICENSE-APACHE`, `README.md`.
const PREFIXES: &[(&str, IconName)] = &[
    ("license", IconName::Scale),
    ("licence", IconName::Scale),
    ("copying", IconName::Scale),
    ("readme", IconName::BookOpen),
    (".env.", IconName::FileKey),
];

/// Extensions, lower-cased, and their glyphs.
const EXTENSIONS: &[(&[&str], IconName)] = &[
    (
        &[
            "rs", "py", "js", "mjs", "cjs", "ts", "mts", "cts", "tsx", "jsx", "go", "c", "h", "cc",
            "cpp", "cxx", "hpp", "hh", "java", "kt", "kts", "swift", "rb", "php", "lua", "zig",
            "ex", "exs", "erl", "hs", "ml", "scala", "dart", "cs", "fs", "jl", "elm", "clj",
            "gleam", "vue", "svelte", "astro", "html", "htm", "css", "scss", "sass", "less", "sql",
            "scad", "wgsl", "glsl", "proto", "graphql", "gql", "ipynb",
        ],
        IconName::FileCode,
    ),
    (&["nix"], IconName::Snowflake),
    (
        &["sh", "bash", "zsh", "fish", "nu", "ps1", "bat", "cmd"],
        IconName::FileTerminal,
    ),
    (
        &[
            "json", "jsonc", "json5", "jsonl", "ndjson", "xml", "plist", "db", "sqlite", "parquet",
        ],
        IconName::FileBraces,
    ),
    (
        &["toml", "yaml", "yml", "ini", "cfg", "conf", "properties"],
        IconName::FileCog,
    ),
    (
        &[
            "md", "markdown", "mdx", "rst", "adoc", "txt", "text", "log", "org",
        ],
        IconName::FileText,
    ),
    (
        &["doc", "docx", "odt", "rtf", "pages", "tex", "epub"],
        IconName::FilePen,
    ),
    (
        &[
            "png", "jpg", "jpeg", "gif", "webp", "avif", "heic", "heif", "bmp", "tif", "tiff",
            "svg", "ico", "raw", "cr2", "nef", "dng",
        ],
        IconName::FileImage,
    ),
    (
        &[
            "mp3", "wav", "flac", "ogg", "oga", "opus", "m4a", "aac", "aiff", "wma",
        ],
        IconName::FileMusic,
    ),
    (
        &["mp4", "mov", "mkv", "webm", "avi", "m4v", "wmv", "flv"],
        IconName::FileVideoCamera,
    ),
    (&["pdf"], IconName::FileScan),
    (
        &["xls", "xlsx", "ods", "csv", "tsv", "numbers"],
        IconName::FileSpreadsheet,
    ),
    // `key` is Keynote's: a private key is usually a `.pem`.
    (&["ppt", "pptx", "odp", "key"], IconName::Presentation),
    (
        &[
            "zip", "tar", "gz", "tgz", "bz2", "xz", "zst", "7z", "rar", "dmg", "iso", "jar", "deb",
            "rpm",
        ],
        IconName::FileArchive,
    ),
    (&["ttf", "otf", "woff", "woff2"], IconName::FileType),
    (&["diff", "patch"], IconName::FileDiff),
    (&["lock"], IconName::FileLock),
    (
        &["pem", "crt", "cer", "pub", "asc", "gpg", "p12"],
        IconName::FileKey,
    ),
    (
        &["exe", "dll", "so", "dylib", "wasm", "o", "a", "bin"],
        IconName::FileDigit,
    ),
];

/// Folder names, lower-cased, that have a glyph of their own, open or not.
const FOLDERS: &[(&[&str], IconName)] = &[
    (&[".git", ".github", ".gitlab"], IconName::FolderGit2),
    (&["src"], IconName::FolderCode),
    (
        &["test", "tests", "__tests__", "spec"],
        IconName::FolderCheck,
    ),
    (
        &[
            ".config",
            ".cargo",
            ".vscode",
            ".zed",
            ".idea",
            ".claude",
            ".ensemblr",
        ],
        IconName::FolderCog,
    ),
];

fn find(table: &[(&[&str], IconName)], key: &str) -> Option<IconName> {
    table
        .iter()
        .find(|(keys, _)| keys.contains(&key))
        .map(|(_, glyph)| *glyph)
}

/// The glyph for a file named `name` (its last path component).
#[must_use]
pub fn file(name: &str) -> IconName {
    let name = name.to_ascii_lowercase();
    if let Some(glyph) = find(NAMES, &name) {
        return glyph;
    }
    if let Some((_, glyph)) = PREFIXES.iter().find(|(prefix, _)| name.starts_with(prefix)) {
        return *glyph;
    }
    // A leading dot starts a name, not an extension: `.bashrc` has none.
    let extension = name
        .rsplit_once('.')
        .filter(|(stem, _)| !stem.is_empty())
        .map(|(_, extension)| extension);
    if let Some(glyph) = extension.and_then(|extension| find(EXTENSIONS, extension)) {
        return glyph;
    }
    if name.starts_with('.') && name.ends_with("rc") {
        return IconName::FileCog;
    }
    IconName::File
}

/// The glyph for the file at `path`, from its last component.
#[must_use]
pub fn file_at(path: &std::path::Path) -> IconName {
    path.file_name()
        .and_then(|name| name.to_str())
        .map_or(IconName::File, file)
}

/// The glyph for a folder named `name`: its own if it has one, else an
/// open or closed folder.
#[must_use]
pub fn folder(name: &str, open: bool) -> IconName {
    find(FOLDERS, &name.to_ascii_lowercase()).unwrap_or(if open {
        IconName::FolderOpen
    } else {
        IconName::Folder
    })
}

/// The glyph for the folder at `path`, from its last component.
#[must_use]
pub fn folder_at(path: &std::path::Path, open: bool) -> IconName {
    let name = path.file_name().and_then(|name| name.to_str());
    folder(name.unwrap_or_default(), open)
}

#[cfg(test)]
mod tests {
    use gpui::AssetSource as _;
    use gpui::assets::IconName;

    use super::{EXTENSIONS, FOLDERS, NAMES, PREFIXES, file, file_at, folder, folder_at};
    use crate::assets::Assets;

    #[test]
    fn exact_names_win_over_their_extension() {
        assert_eq!(file("Cargo.toml"), IconName::Package);
        assert_eq!(file("Cargo.lock"), IconName::FileLock);
        assert_eq!(file("flake.lock"), IconName::FileLock);
        assert_eq!(file("flake.nix"), IconName::Snowflake);
        assert_eq!(file("package.json"), IconName::Package);
        assert_eq!(file("AGENTS.md"), IconName::Bot);
        assert_eq!(file("CLAUDE.md"), IconName::Bot);
        assert_eq!(file("rust-toolchain.toml"), IconName::FileCog);
        assert_eq!(file("Dockerfile"), IconName::Container);
    }

    #[test]
    fn dot_files_match_by_whole_name() {
        assert_eq!(file(".gitignore"), IconName::GitBranch);
        assert_eq!(file(".gitattributes"), IconName::GitBranch);
        assert_eq!(file(".envrc"), IconName::FileTerminal);
        assert_eq!(file(".editorconfig"), IconName::FileCog);
        assert_eq!(file(".env"), IconName::FileKey);
        assert_eq!(file(".env.local"), IconName::FileKey);
        assert_eq!(file(".npmrc"), IconName::FileCog);
        assert_eq!(file(".dockerignore"), IconName::Container);
    }

    #[test]
    fn prefixes_cover_licences_and_readmes() {
        assert_eq!(file("LICENSE"), IconName::Scale);
        assert_eq!(file("LICENSE-APACHE"), IconName::Scale);
        assert_eq!(file("licence.txt"), IconName::Scale);
        assert_eq!(file("README.md"), IconName::BookOpen);
        assert_eq!(file("readme"), IconName::BookOpen);
    }

    #[test]
    fn extensions_ignore_case() {
        assert_eq!(file("main.rs"), IconName::FileCode);
        assert_eq!(file("App.TSX"), IconName::FileCode);
        assert_eq!(file("deny.toml"), IconName::FileCog);
        assert_eq!(file("ci.yml"), IconName::FileCog);
        assert_eq!(file("GLOSSARY.md"), IconName::FileText);
        assert_eq!(file("Scan.JPEG"), IconName::FileImage);
        assert_eq!(file("totals.csv"), IconName::FileSpreadsheet);
        assert_eq!(file("build.sh"), IconName::FileTerminal);
        assert_eq!(file("schema.json"), IconName::FileBraces);
        assert_eq!(file("fix.patch"), IconName::FileDiff);
        assert_eq!(file("archive.tar.gz"), IconName::FileArchive);
    }

    #[test]
    fn anything_unknown_is_a_plain_file() {
        assert_eq!(file("notes.zzz"), IconName::File);
        assert_eq!(file("no-extension"), IconName::File);
        assert_eq!(file(".hidden"), IconName::File);
        assert_eq!(file(""), IconName::File);
        assert_eq!(file_at(std::path::Path::new("/")), IconName::File);
    }

    #[test]
    fn a_path_takes_its_last_component() {
        assert_eq!(
            file_at(std::path::Path::new("crates/ensemblr-ui/Cargo.toml")),
            IconName::Package
        );
    }

    #[test]
    fn folders_open_and_close_unless_they_have_their_own() {
        assert_eq!(folder("apps", false), IconName::Folder);
        assert_eq!(folder("apps", true), IconName::FolderOpen);
        assert_eq!(folder(".github", true), IconName::FolderGit2);
        assert_eq!(folder("SRC", false), IconName::FolderCode);
        assert_eq!(folder("tests", false), IconName::FolderCheck);
        assert_eq!(folder(".cargo", false), IconName::FolderCog);
        assert_eq!(
            folder_at(std::path::Path::new("crates/ensemblr-ui/src"), true),
            IconName::FolderCode
        );
    }

    #[test]
    fn every_glyph_is_one_the_assets_serve() {
        let glyphs = NAMES
            .iter()
            .chain(EXTENSIONS)
            .chain(FOLDERS)
            .map(|(_, glyph)| *glyph)
            .chain(PREFIXES.iter().map(|(_, glyph)| *glyph))
            .chain([IconName::File, IconName::Folder, IconName::FolderOpen]);
        for glyph in glyphs {
            let path = glyph.path();
            assert!(Assets.load(&path).is_ok_and(|svg| svg.is_some()), "{path}");
        }
    }

    #[test]
    fn tables_are_lower_case() {
        let keys = NAMES
            .iter()
            .chain(EXTENSIONS)
            .chain(FOLDERS)
            .flat_map(|(keys, _)| keys.iter().copied())
            .chain(PREFIXES.iter().map(|(prefix, _)| *prefix));
        for key in keys {
            assert_eq!(key, key.to_ascii_lowercase(), "{key}");
        }
    }
}
