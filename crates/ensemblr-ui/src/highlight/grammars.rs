//! The grammars `code-grammars` registers with gpui-component's language
//! registry, for every highlighter in the process: answers' code blocks and
//! Ensemblr's diffs and previews. gpui-component bundles 35 and registers
//! them itself; this adds the popular ones it doesn't (Vue, Nix, Haskell,
//! Dockerfile and the rest), mends the bundled ones whose queries leave code
//! plain, and registers the other names code blocks and files go by
//! (`jsx`, `golang`, `tf`), which gpui-component's own short list misses.
//!
//! gpui-component's highlighter lets a later capture override an earlier
//! one on text it covers with a different node, so a query made of two puts
//! the base language first: JavaScript's before JSX's, C's before C++'s. On
//! the very same node the first capture wins, so a pattern that corrects a
//! bundled query goes in front of it (`patches`).
//!
//! Angular's and Clojure's grammar crates need an older tree-sitter than
//! the workspace links, so Angular templates colour as HTML and Clojure
//! stays plain.

use std::sync::Once;

use gpui::SharedString;
use gpui_component::highlighter::{GrammarConfig, LanguageRegistry};

mod patches;
mod predicates;

/// vue's query: its crate exports none.
const VUE_HIGHLIGHTS: &str = include_str!("grammars/vue.scm");

/// perl's query: its crate exports none.
const PERL_HIGHLIGHTS: &str = include_str!("grammars/perl.scm");

/// groovy's query: its crate exports none.
const GROOVY_HIGHLIGHTS: &str = include_str!("grammars/groovy.scm");

/// gdscript's query: its crate exports none.
const GDSCRIPT_HIGHLIGHTS: &str = include_str!("grammars/gdscript.scm");

/// matlab's query: its crate exports none.
const MATLAB_HIGHLIGHTS: &str = include_str!("grammars/matlab.scm");

/// commonlisp's query: its crate exports none.
const COMMONLISP_HIGHLIGHTS: &str = include_str!("grammars/commonlisp.scm");

/// pascal's query: its crate exports none.
const PASCAL_HIGHLIGHTS: &str = include_str!("grammars/pascal.scm");

/// prisma's query: its crate exports none.
const PRISMA_HIGHLIGHTS: &str = include_str!("grammars/prisma.scm");

/// GraphQL's and Protocol Buffers' queries: gpui-component bundles their
/// grammars with none.
const GRAPHQL_HIGHLIGHTS: &str = include_str!("grammars/graphql.scm");
const PROTO_HIGHLIGHTS: &str = include_str!("grammars/proto.scm");

/// Vue's injections: JavaScript, TypeScript and CSS in the component.
const VUE_INJECTIONS: &str = include_str!("grammars/vue_injections.scm");

/// HCL's query: its crate ships none.
const HCL_HIGHLIGHTS: &str = include_str!("grammars/hcl.scm");

/// ERB's injections: HTML around the tags, Ruby in them.
const ERB_INJECTIONS: &str = r#"
((content) @injection.content
  (#set! injection.language "html")
  (#set! injection.combined))
((code) @injection.content
  (#set! injection.language "ruby")
  (#set! injection.combined))
"#;

/// Other names for a registered language, lower case: what code blocks
/// and file extensions call it, past the ones gpui-component knows.
const ALIASES: &[(&str, &str)] = &[
    ("jsx", "javascript"),
    ("mjs", "javascript"),
    ("cjs", "javascript"),
    ("node", "javascript"),
    ("mts", "typescript"),
    ("cts", "typescript"),
    ("golang", "go"),
    ("shell", "bash"),
    ("shellscript", "bash"),
    ("zsh", "bash"),
    ("ksh", "bash"),
    ("pyi", "python"),
    ("pyw", "python"),
    ("python3", "python"),
    ("docker", "dockerfile"),
    ("containerfile", "dockerfile"),
    ("hs", "haskell"),
    ("erl", "erlang"),
    ("hrl", "erlang"),
    ("pl", "perl"),
    ("pm", "perl"),
    ("sol", "solidity"),
    ("objective-c", "objc"),
    ("objectivec", "objc"),
    ("obj-c", "objc"),
    ("svg", "xml"),
    ("xsd", "xml"),
    ("xsl", "xml"),
    ("xslt", "xml"),
    ("plist", "xml"),
    ("csproj", "xml"),
    ("cfg", "ini"),
    ("editorconfig", "ini"),
    ("gitconfig", "ini"),
    ("properties", "ini"),
    ("desktop", "ini"),
    ("ps1", "powershell"),
    ("psm1", "powershell"),
    ("pwsh", "powershell"),
    ("gradle", "groovy"),
    ("vert", "glsl"),
    ("frag", "glsl"),
    ("regexp", "regex"),
    ("lisp", "commonlisp"),
    ("common-lisp", "commonlisp"),
    ("scm", "scheme"),
    ("racket", "scheme"),
    ("rkt", "scheme"),
    ("octave", "matlab"),
    ("gd", "gdscript"),
    ("pas", "pascal"),
    ("delphi", "pascal"),
    ("adb", "ada"),
    ("ads", "ada"),
    ("bzl", "starlark"),
    ("bazel", "starlark"),
    ("terraform", "hcl"),
    ("tf", "hcl"),
    ("tfvars", "hcl"),
    ("angular", "html"),
    ("htm", "html"),
    ("xhtml", "html"),
    ("h", "c"),
    ("hpp", "cpp"),
    ("hh", "cpp"),
    ("hxx", "cpp"),
    ("cc", "cpp"),
    ("cxx", "cpp"),
    ("cuda", "cpp"),
    ("c#", "csharp"),
    ("gql", "graphql"),
    ("patch", "diff"),
    ("mk", "make"),
    ("gemspec", "ruby"),
    ("rake", "ruby"),
    ("exs", "elixir"),
    ("less", "css"),
    ("postgres", "sql"),
    ("postgresql", "sql"),
    ("mysql", "sql"),
    ("sqlite", "sql"),
    ("json5", "json"),
];

/// Registers every grammar, mended query and alias, once per process.
pub(super) fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let registry = LanguageRegistry::singleton();
        for config in added().into_iter().chain(mended(registry)) {
            registry.register(&config.name, &config);
        }
        // Every query, the bundled ones too, with Neovim's predicate as one
        // tree-sitter runs.
        for name in registry.languages() {
            if let Some(config) = registry.language(&name)
                && (config.highlights.contains(predicates::LUA_MATCH)
                    || config.injections.contains(predicates::LUA_MATCH))
            {
                let runnable = GrammarConfig {
                    highlights: predicates::runnable(&config.highlights).into(),
                    injections: predicates::runnable(&config.injections).into(),
                    ..config
                };
                registry.register(&name, &runnable);
            }
        }
        for (alias, name) in ALIASES {
            if let Some(config) = registry.language(name) {
                registry.register(alias, &config);
            }
        }
    });
}

/// A grammar by its name, with its highlights and injections.
fn grammar(
    name: &str,
    language: tree_sitter::Language,
    highlights: &str,
    injections: &str,
) -> GrammarConfig {
    GrammarConfig::new(name, language, Vec::new(), highlights, injections, "")
}

/// The grammars gpui-component doesn't bundle.
fn added() -> Vec<GrammarConfig> {
    [added_a_to_v(), added_d_to_o(), added_p_to_z()].concat()
}

/// `added`'s first part: Ada and the grammars with queries of our own.
fn added_a_to_v() -> Vec<GrammarConfig> {
    vec![
        grammar(
            "ada",
            tree_sitter_ada::LANGUAGE.into(),
            tree_sitter_ada::HIGHLIGHTS_QUERY,
            "",
        ),
        grammar(
            "commonlisp",
            tree_sitter_commonlisp::LANGUAGE_COMMONLISP.into(),
            COMMONLISP_HIGHLIGHTS,
            "",
        ),
        grammar(
            "gdscript",
            tree_sitter_gdscript::LANGUAGE.into(),
            GDSCRIPT_HIGHLIGHTS,
            "",
        ),
        grammar(
            "groovy",
            tree_sitter_groovy::LANGUAGE.into(),
            GROOVY_HIGHLIGHTS,
            "",
        ),
        grammar(
            "matlab",
            tree_sitter_matlab::LANGUAGE.into(),
            MATLAB_HIGHLIGHTS,
            "",
        ),
        grammar(
            "pascal",
            tree_sitter_pascal::LANGUAGE.into(),
            PASCAL_HIGHLIGHTS,
            "",
        ),
        grammar(
            "perl",
            tree_sitter_perl::LANGUAGE.into(),
            PERL_HIGHLIGHTS,
            "",
        ),
        grammar(
            "prisma",
            tree_sitter_prisma_io::LANGUAGE.into(),
            PRISMA_HIGHLIGHTS,
            "",
        ),
        grammar(
            "vue",
            tree_sitter_vue_next::LANGUAGE.into(),
            VUE_HIGHLIGHTS,
            VUE_INJECTIONS,
        ),
    ]
}

/// `added`'s second part, Dart to Objective-C.
fn added_d_to_o() -> Vec<GrammarConfig> {
    vec![
        grammar(
            "dart",
            tree_sitter_dart::LANGUAGE.into(),
            tree_sitter_dart::HIGHLIGHTS_QUERY,
            "",
        ),
        grammar(
            "dockerfile",
            tree_sitter_containerfile::LANGUAGE.into(),
            tree_sitter_containerfile::HIGHLIGHTS_QUERY,
            tree_sitter_containerfile::INJECTIONS_QUERY,
        ),
        grammar(
            "elm",
            tree_sitter_elm::LANGUAGE.into(),
            tree_sitter_elm::HIGHLIGHTS_QUERY,
            tree_sitter_elm::INJECTIONS_QUERY,
        ),
        grammar(
            "erlang",
            tree_sitter_erlang::LANGUAGE.into(),
            tree_sitter_erlang::HIGHLIGHTS_QUERY,
            "",
        ),
        grammar(
            "gleam",
            tree_sitter_gleam::LANGUAGE.into(),
            tree_sitter_gleam::HIGHLIGHT_QUERY,
            "",
        ),
        grammar(
            "glsl",
            tree_sitter_glsl::LANGUAGE_GLSL.into(),
            &joined(patches::GLSL, tree_sitter_glsl::HIGHLIGHTS_QUERY),
            "",
        ),
        grammar(
            "haskell",
            tree_sitter_haskell::LANGUAGE.into(),
            tree_sitter_haskell::HIGHLIGHTS_QUERY,
            tree_sitter_haskell::INJECTIONS_QUERY,
        ),
        grammar("hcl", tree_sitter_hcl::LANGUAGE.into(), HCL_HIGHLIGHTS, ""),
        grammar(
            "ini",
            tree_sitter_ini::LANGUAGE.into(),
            tree_sitter_ini::HIGHLIGHTS_QUERY,
            "",
        ),
        grammar(
            "luau",
            tree_sitter_luau::LANGUAGE.into(),
            tree_sitter_luau::HIGHLIGHTS_QUERY,
            tree_sitter_luau::INJECTIONS_QUERY,
        ),
        // Its `''…''` shell scripts colour as bash.
        grammar(
            "nix",
            tree_sitter_nix::LANGUAGE.into(),
            tree_sitter_nix::HIGHLIGHTS_QUERY,
            tree_sitter_nix::INJECTIONS_QUERY,
        ),
        grammar(
            "objc",
            tree_sitter_objc::LANGUAGE.into(),
            // A delta on C's query, which it needs under it.
            &joined(
                tree_sitter_c::HIGHLIGHT_QUERY,
                tree_sitter_objc::HIGHLIGHTS_QUERY,
            ),
            tree_sitter_objc::INJECTIONS_QUERY,
        ),
    ]
}

/// `added`'s third part, PowerShell to XML.
fn added_p_to_z() -> Vec<GrammarConfig> {
    vec![
        grammar(
            "powershell",
            tree_sitter_powershell::LANGUAGE.into(),
            &joined(
                patches::POWERSHELL,
                &replaced(
                    tree_sitter_powershell::HIGHLIGHTS_QUERY,
                    patches::POWERSHELL_ASSIGNMENT,
                ),
            ),
            "",
        ),
        grammar(
            "prolog",
            tree_sitter_prolog::LANGUAGE.into(),
            tree_sitter_prolog::HIGHLIGHTS_QUERY,
            "",
        ),
        grammar(
            "r",
            tree_sitter_r::LANGUAGE.into(),
            tree_sitter_r::HIGHLIGHTS_QUERY,
            "",
        ),
        grammar(
            "regex",
            tree_sitter_regex::LANGUAGE.into(),
            tree_sitter_regex::HIGHLIGHTS_QUERY,
            "",
        ),
        grammar(
            "scheme",
            tree_sitter_scheme::LANGUAGE.into(),
            tree_sitter_scheme::HIGHLIGHTS_QUERY,
            "",
        ),
        grammar(
            "solidity",
            tree_sitter_solidity::LANGUAGE.into(),
            &replaced(
                tree_sitter_solidity::HIGHLIGHT_QUERY,
                patches::SOLIDITY_STRUCT,
            ),
            "",
        ),
        grammar(
            "starlark",
            tree_sitter_starlark::LANGUAGE.into(),
            tree_sitter_starlark::HIGHLIGHTS_QUERY,
            tree_sitter_starlark::INJECTIONS_QUERY,
        ),
        grammar(
            "xml",
            tree_sitter_xml::LANGUAGE_XML.into(),
            tree_sitter_xml::XML_HIGHLIGHT_QUERY,
            "",
        ),
    ]
}

/// The bundled grammars whose queries gpui-component leaves short.
fn mended(registry: &LanguageRegistry) -> Vec<GrammarConfig> {
    let jsx = tree_sitter_javascript::JSX_HIGHLIGHT_QUERY;
    let mut mended = Vec::new();
    // JSX's tags and attributes, in `.js` and `.jsx` files too.
    if let Some(javascript) = registry.language("javascript") {
        mended.push(GrammarConfig {
            highlights: joined(&javascript.highlights, jsx),
            ..javascript
        });
    }
    // TypeScript's query, which carries JavaScript's, then JSX's:
    // gpui-component gives TSX only TypeScript's additions to JavaScript.
    if let (Some(tsx), Some(typescript)) =
        (registry.language("tsx"), registry.language("typescript"))
    {
        mended.push(GrammarConfig {
            highlights: joined(&typescript.highlights, jsx),
            injections: typescript.injections,
            ..tsx
        });
    }
    // C's query, then C++'s additions to it.
    if let Some(cpp) = registry.language("cpp") {
        mended.push(GrammarConfig {
            highlights: joined(
                tree_sitter_c::HIGHLIGHT_QUERY,
                tree_sitter_cpp::HIGHLIGHT_QUERY,
            ),
            ..cpp
        });
    }
    // Ruby in `<% %>`: gpui-component gives ERB EJS's injections, which
    // inject JavaScript.
    if let Some(erb) = registry.language("erb") {
        mended.push(GrammarConfig {
            injections: ERB_INJECTIONS.into(),
            ..erb
        });
    }
    // Our own queries, where gpui-component bundles a grammar with none.
    for (name, highlights) in [("graphql", GRAPHQL_HIGHLIGHTS), ("proto", PROTO_HIGHLIGHTS)] {
        if let Some(config) = registry.language(name) {
            mended.push(GrammarConfig {
                highlights: highlights.into(),
                ..config
            });
        }
    }
    // Patterns before a bundled query, whose captures of the same node
    // they take over.
    let in_front = [
        ("elixir", patches::ELIXIR),
        ("html", patches::HTML),
        ("make", patches::MAKE),
        ("scala", patches::SCALA),
    ];
    for (name, extra) in in_front {
        if let Some(config) = registry.language(name) {
            mended.push(GrammarConfig {
                highlights: joined(extra, &config.highlights),
                ..config
            });
        }
    }
    // Their grammars' own queries, where gpui-component has none.
    let empty = [
        ("cmake", tree_sitter_cmake::HIGHLIGHTS_QUERY.into()),
        ("csharp", tree_sitter_c_sharp::HIGHLIGHTS_QUERY.into()),
        ("swift", tree_sitter_swift::HIGHLIGHTS_QUERY.into()),
    ];
    for (name, highlights) in empty {
        if let Some(config) = registry.language(name) {
            mended.push(GrammarConfig {
                highlights,
                ..config
            });
        }
    }
    mended
}

/// `query` with one pattern of it rewritten, as `(from, to)`.
fn replaced(query: &str, (from, to): (&str, &str)) -> SharedString {
    query.replace(from, to).into()
}

/// Two queries as one. Of captures on the very same node `first`'s win; of
/// nested ones, `then`'s.
fn joined(first: &str, then: &str) -> SharedString {
    format!("{first}\n{then}").into()
}

#[cfg(test)]
mod tests;
