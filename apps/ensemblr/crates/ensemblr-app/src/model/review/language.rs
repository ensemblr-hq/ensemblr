//! A file's language, by its name: the gpui-component grammar the code
//! surface highlights it with (phase 10 Q11's list; `ensemblr-ui`'s
//! `code-grammars`, which also registers Nix). A name the table doesn't
//! know is plain text.

/// Whole file names first: they say more than an extension.
const NAMES: [(&str, &str); 6] = [
    ("Cargo.lock", "toml"),
    (".bashrc", "bash"),
    (".zshrc", "bash"),
    (".profile", "bash"),
    ("PKGBUILD", "bash"),
    ("flake.lock", "json"),
];

/// Extensions, lower case.
const EXTENSIONS: [(&str, &str); 27] = [
    ("rs", "rust"),
    ("js", "javascript"),
    ("mjs", "javascript"),
    ("cjs", "javascript"),
    ("jsx", "javascript"),
    ("ts", "typescript"),
    ("mts", "typescript"),
    ("cts", "typescript"),
    ("tsx", "tsx"),
    ("json", "json"),
    ("jsonc", "json"),
    ("toml", "toml"),
    ("yaml", "yaml"),
    ("yml", "yaml"),
    ("md", "markdown"),
    ("markdown", "markdown"),
    ("mdx", "markdown"),
    ("py", "python"),
    ("pyi", "python"),
    ("go", "go"),
    ("sh", "bash"),
    ("bash", "bash"),
    ("zsh", "bash"),
    ("css", "css"),
    ("html", "html"),
    ("htm", "html"),
    ("nix", "nix"),
];

/// Plain text: no grammar.
pub(crate) const TEXT: &str = "text";

/// The language of the file at `path` (a repository path or any path).
pub(crate) fn of(path: &str) -> &'static str {
    let name = path.rsplit('/').next().unwrap_or(path);
    if let Some((_, language)) = NAMES.iter().find(|(listed, _)| *listed == name) {
        return language;
    }
    let Some((stem, extension)) = name.rsplit_once('.') else {
        return TEXT;
    };
    if stem.is_empty() && !name.starts_with("..") {
        // `.env` and the like: a dotfile, not an extension.
        return TEXT;
    }
    let extension = extension.to_ascii_lowercase();
    EXTENSIONS
        .iter()
        .find(|(listed, _)| *listed == extension)
        .map_or(TEXT, |(_, language)| language)
}

/// Whether the file at `path` is Markdown: it opens as a preview.
pub(crate) fn is_markdown(path: &str) -> bool {
    of(path) == "markdown"
}

/// The picture formats GPUI draws, by extension, lower case.
const PICTURES: [&str; 10] = [
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "tif", "tiff", "ico",
];

/// Whether the file at `path` is a picture: it opens as one, not as text.
pub(crate) fn is_image(path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    name.rsplit_once('.').is_some_and(|(stem, extension)| {
        !stem.is_empty() && PICTURES.contains(&extension.to_ascii_lowercase().as_str())
    })
}

#[cfg(test)]
mod tests {
    use super::{TEXT, is_image, is_markdown, of};

    #[test]
    fn a_file_is_known_by_its_name_then_its_extension() {
        assert_eq!(of("src/main.rs"), "rust");
        assert_eq!(of("web/App.TSX"), "tsx");
        assert_eq!(of("Cargo.lock"), "toml");
        assert_eq!(of("deep/dir/flake.lock"), "json");
        assert_eq!(of("notes/README.md"), "markdown");
        assert_eq!(of("scripts/build.sh"), "bash");
        assert_eq!(of("styles/site.css"), "css");
        assert_eq!(of("nix/devshell.nix"), "nix");
        assert_eq!(of("flake.nix"), "nix");
    }

    #[test]
    fn what_the_table_doesnt_know_is_plain_text() {
        assert_eq!(of("Makefile"), TEXT);
        assert_eq!(of(".env"), TEXT);
        assert_eq!(of("archive.tar.zst"), TEXT);
    }

    #[test]
    fn markdown_opens_as_a_preview() {
        assert!(is_markdown("docs/guide.markdown"));
        assert!(!is_markdown("docs/guide.txt"));
    }

    #[test]
    fn a_picture_is_known_by_its_extension() {
        assert!(is_image(".context/attachments/ab/ensemblr-paste-1-2.png"));
        assert!(is_image("/home/me/Shot.JPEG"));
        assert!(is_image("icons/logo.svg"));
        assert!(!is_image("src/png.rs"));
        assert!(!is_image(".png"));
        assert!(!is_image("README"));
    }
}
