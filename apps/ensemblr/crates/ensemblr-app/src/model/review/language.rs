//! A file's language, by its name: the grammar the code surface highlights
//! it with, by a name `ensemblr-ui`'s `code-grammars` registers (gpui-
//! component's bundled grammars and the ones `highlight::grammars` adds). A
//! name the table doesn't know is plain text. Angular's templates are
//! `.html`, so they colour as HTML.

/// Whole file names first: they say more than an extension.
const NAMES: &[(&str, &str)] = &[
    ("Cargo.lock", "toml"),
    ("Pipfile", "toml"),
    (".bashrc", "bash"),
    (".bash_profile", "bash"),
    (".bash_aliases", "bash"),
    (".zshrc", "bash"),
    (".zprofile", "bash"),
    (".zshenv", "bash"),
    (".profile", "bash"),
    (".envrc", "bash"),
    ("PKGBUILD", "bash"),
    ("flake.lock", "json"),
    ("Dockerfile", "dockerfile"),
    ("Containerfile", "dockerfile"),
    ("Makefile", "make"),
    ("makefile", "make"),
    ("GNUmakefile", "make"),
    ("CMakeLists.txt", "cmake"),
    ("Gemfile", "ruby"),
    ("Rakefile", "ruby"),
    ("Podfile", "ruby"),
    ("Brewfile", "ruby"),
    ("Vagrantfile", "ruby"),
    ("Fastfile", "ruby"),
    ("Jenkinsfile", "groovy"),
    ("BUILD", "starlark"),
    ("BUILD.bazel", "starlark"),
    ("WORKSPACE", "starlark"),
    ("WORKSPACE.bazel", "starlark"),
    ("MODULE.bazel", "starlark"),
    ("Tiltfile", "starlark"),
    (".gitconfig", "ini"),
    (".gitmodules", "ini"),
    (".editorconfig", "ini"),
    (".npmrc", "ini"),
    ("Doxyfile", "ini"),
];

/// Extensions, lower case.
const EXTENSIONS: &[(&str, &str)] = &[
    // The web.
    ("js", "javascript"),
    ("mjs", "javascript"),
    ("cjs", "javascript"),
    ("jsx", "javascript"),
    ("ts", "typescript"),
    ("mts", "typescript"),
    ("cts", "typescript"),
    ("tsx", "tsx"),
    ("astro", "astro"),
    ("vue", "vue"),
    ("svelte", "svelte"),
    ("html", "html"),
    ("htm", "html"),
    ("xhtml", "html"),
    ("css", "css"),
    ("scss", "css"),
    ("less", "css"),
    ("ejs", "ejs"),
    ("erb", "erb"),
    ("graphql", "graphql"),
    ("gql", "graphql"),
    // Data and configuration.
    ("json", "json"),
    ("jsonc", "json"),
    ("jsonl", "json"),
    ("webmanifest", "json"),
    ("toml", "toml"),
    ("yaml", "yaml"),
    ("yml", "yaml"),
    ("xml", "xml"),
    ("svg", "xml"),
    ("plist", "xml"),
    ("xsd", "xml"),
    ("xsl", "xml"),
    ("xslt", "xml"),
    ("xaml", "xml"),
    ("csproj", "xml"),
    ("fsproj", "xml"),
    ("vbproj", "xml"),
    ("props", "xml"),
    ("targets", "xml"),
    ("storyboard", "xml"),
    ("xib", "xml"),
    ("ini", "ini"),
    ("cfg", "ini"),
    ("properties", "ini"),
    ("desktop", "ini"),
    ("tf", "hcl"),
    ("tfvars", "hcl"),
    ("hcl", "hcl"),
    ("nix", "nix"),
    ("proto", "proto"),
    ("prisma", "prisma"),
    ("sql", "sql"),
    ("dockerfile", "dockerfile"),
    ("bzl", "starlark"),
    ("star", "starlark"),
    ("cmake", "cmake"),
    ("mk", "make"),
    ("mak", "make"),
    ("diff", "diff"),
    ("patch", "diff"),
    // Documents.
    ("md", "markdown"),
    ("markdown", "markdown"),
    ("mdx", "markdown"),
    // Shells and scripts.
    ("sh", "bash"),
    ("bash", "bash"),
    ("zsh", "bash"),
    ("ksh", "bash"),
    ("ps1", "powershell"),
    ("psm1", "powershell"),
    ("psd1", "powershell"),
    ("py", "python"),
    ("pyi", "python"),
    ("pyw", "python"),
    ("rb", "ruby"),
    ("rake", "ruby"),
    ("gemspec", "ruby"),
    ("ru", "ruby"),
    ("php", "php"),
    ("pl", "perl"),
    ("pm", "perl"),
    ("lua", "lua"),
    ("luau", "luau"),
    ("r", "r"),
    ("m", "objc"),
    ("mm", "objc"),
    ("gd", "gdscript"),
    ("groovy", "groovy"),
    ("gradle", "groovy"),
    // Compiled languages.
    ("rs", "rust"),
    ("go", "go"),
    ("c", "c"),
    ("h", "c"),
    ("cpp", "cpp"),
    ("cc", "cpp"),
    ("cxx", "cpp"),
    ("c++", "cpp"),
    ("hpp", "cpp"),
    ("hh", "cpp"),
    ("hxx", "cpp"),
    ("cu", "cpp"),
    ("cuh", "cpp"),
    ("cs", "csharp"),
    ("java", "java"),
    ("kt", "kotlin"),
    ("kts", "kotlin"),
    ("scala", "scala"),
    ("sc", "scala"),
    ("swift", "swift"),
    ("dart", "dart"),
    ("zig", "zig"),
    ("sol", "solidity"),
    ("pas", "pascal"),
    ("dpr", "pascal"),
    ("adb", "ada"),
    ("ads", "ada"),
    ("glsl", "glsl"),
    ("vert", "glsl"),
    ("frag", "glsl"),
    ("geom", "glsl"),
    ("comp", "glsl"),
    // Functional languages.
    ("hs", "haskell"),
    ("ex", "elixir"),
    ("exs", "elixir"),
    ("erl", "erlang"),
    ("hrl", "erlang"),
    ("gleam", "gleam"),
    ("elm", "elm"),
    ("lisp", "commonlisp"),
    ("scm", "scheme"),
    ("ss", "scheme"),
    ("rkt", "scheme"),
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
        .map(|(_, language)| *language)
        .or_else(|| variant_of(stem))
        .unwrap_or(TEXT)
}

/// `Dockerfile.dev` and the like: a known name, then a variant's.
fn variant_of(stem: &str) -> Option<&'static str> {
    let first = stem.split('.').next()?;
    ["Dockerfile", "Containerfile"]
        .contains(&first)
        .then_some("dockerfile")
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
    use gpui_component::highlighter::LanguageRegistry;

    use super::{EXTENSIONS, NAMES, TEXT, is_image, is_markdown, of};

    #[test]
    fn a_file_is_known_by_its_name_then_its_extension() {
        assert_eq!(of("src/main.rs"), "rust");
        assert_eq!(of("web/App.TSX"), "tsx");
        assert_eq!(of("web/App.jsx"), "javascript");
        assert_eq!(of("web/App.vue"), "vue");
        assert_eq!(of("web/pages/index.astro"), "astro");
        assert_eq!(of("src/app/app.component.html"), "html");
        assert_eq!(of("cmd/main.go"), "go");
        assert_eq!(of("Cargo.lock"), "toml");
        assert_eq!(of("deep/dir/flake.lock"), "json");
        assert_eq!(of("notes/README.md"), "markdown");
        assert_eq!(of("scripts/build.sh"), "bash");
        assert_eq!(of("styles/site.css"), "css");
        assert_eq!(of("nix/devshell.nix"), "nix");
        assert_eq!(of("flake.nix"), "nix");
        assert_eq!(of("Makefile"), "make");
        assert_eq!(of("infra/main.tf"), "hcl");
        assert_eq!(of("services/api/BUILD.bazel"), "starlark");
    }

    #[test]
    fn a_dockerfile_variant_is_a_dockerfile() {
        assert_eq!(of("Dockerfile"), "dockerfile");
        assert_eq!(of("docker/Dockerfile.dev"), "dockerfile");
        assert_eq!(of("api.dockerfile"), "dockerfile");
        assert_eq!(of("Dockerfile.yml"), "yaml");
    }

    #[test]
    fn what_the_table_doesnt_know_is_plain_text() {
        assert_eq!(of("LICENSE"), TEXT);
        assert_eq!(of(".env"), TEXT);
        assert_eq!(of("archive.tar.zst"), TEXT);
    }

    #[test]
    fn every_language_the_table_names_has_a_grammar() {
        ensemblr_ui::highlight::register_grammars();
        let registry = LanguageRegistry::singleton();
        let missing: Vec<&str> = NAMES
            .iter()
            .chain(EXTENSIONS.iter())
            .map(|(_, language)| *language)
            .filter(|language| {
                *language != TEXT
                    && !registry
                        .language(language)
                        .is_some_and(|config| config.has_grammar())
            })
            .collect();
        assert!(missing.is_empty(), "no grammar for {missing:?}");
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
