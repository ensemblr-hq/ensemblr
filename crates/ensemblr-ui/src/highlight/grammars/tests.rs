use std::ops::Range;

use gpui::{HighlightStyle, Hsla};
use gpui_component::Rope;
use gpui_component::highlighter::{HighlightTheme, Language, LanguageRegistry, SyntaxHighlighter};

use super::{ALIASES, added, register};

/// A language, a sample of it, and words in the sample with the capture
/// each must colour as. A word is found by its first occurrence.
type Sample = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

const JSX: &str =
    "// note\nconst s = \"hi\";\nfunction App() {\n  return <section className=\"x\" />;\n}";
const JSX_WORDS: &[(&str, &str)] = &[
    ("// note", "comment"),
    ("const", "keyword"),
    ("\"hi\"", "string"),
    ("section", "tag"),
    ("className", "attribute"),
];

const SAMPLES: &[Sample] = &[
    // What gpui-component bundles.
    (
        "astro",
        "---\nconst title = \"Hello\";\n---\n<section class=\"big\">{title}</section>",
        &[
            ("const", "keyword"),
            ("\"Hello\"", "string"),
            ("section", "tag"),
        ],
    ),
    (
        "bash",
        "# note\nif [ -n \"$x\" ]; then echo \"hi\"; fi",
        &[
            ("# note", "comment"),
            ("if", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "c",
        "// note\nint main(void) {\n  const char *s = \"hi\";\n  return 0;\n}",
        &[
            ("// note", "comment"),
            ("return", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "cmake",
        "# note\nset(NAME \"app\")\nif(WIN32)\nendif()",
        &[
            ("# note", "comment"),
            ("\"app\"", "string"),
            ("if", "keyword"),
        ],
    ),
    (
        "cpp",
        "// note\nnamespace app {\nclass Box {};\nconst char* s = \"hi\";\n}",
        &[
            ("// note", "comment"),
            ("namespace", "keyword"),
            ("class", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "csharp",
        "// note\nnamespace App;\npublic class Box { string s = \"hi\"; }",
        &[
            ("// note", "comment"),
            ("public", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "css",
        "/* note */\n.box::after { content: \"hi\"; }\n@media screen {}",
        &[
            ("/* note */", "comment"),
            ("content", "property"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "ejs",
        "<% if (ok) { %>\n<section class=\"x\"><%= name %></section>\n<% } %>",
        &[("if", "keyword"), ("section", "tag")],
    ),
    (
        "elixir",
        "# note\ndefmodule App do\n  def hi, do: \"hi\"\nend",
        &[
            ("# note", "comment"),
            ("defmodule", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "erb",
        "<% if ok %>\n<section><%= name %></section>\n<% end %>",
        &[("if", "keyword"), ("section", "tag")],
    ),
    (
        "go",
        "// note\npackage main\nfunc main() { s := \"hi\" }",
        &[
            ("// note", "comment"),
            ("package", "keyword"),
            ("func", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "graphql",
        "# note\nquery Hero { hero(name: \"x\") { id } }",
        &[
            ("# note", "comment"),
            ("query", "keyword"),
            ("\"x\"", "string"),
        ],
    ),
    (
        "html",
        "<!-- note -->\n<section class=\"x\">hi</section>",
        &[
            ("<!-- note -->", "comment"),
            ("section", "tag"),
            ("class", "attribute"),
            ("\"x\"", "string"),
        ],
    ),
    (
        "java",
        "// note\npublic class Box { String s = \"hi\"; }",
        &[
            ("// note", "comment"),
            ("public", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    ("javascript", JSX, JSX_WORDS),
    (
        "kotlin",
        "// note\nfun main() { val s = \"hi\" }",
        &[
            ("// note", "comment"),
            ("fun", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "lua",
        "-- note\nlocal s = \"hi\"\nfunction go() end",
        &[
            ("-- note", "comment"),
            ("local", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "make",
        "# note\nall: build\nifeq ($(X),1)\nendif",
        &[("# note", "comment"), ("ifeq", "keyword")],
    ),
    (
        "markdown",
        "# Title\n\n```rust\nfn main() {}\n```",
        &[("Title", "title"), ("fn", "keyword")],
    ),
    (
        "php",
        "<?php\n// note\nfunction go() { return \"hi\"; }",
        &[
            ("// note", "comment"),
            ("function", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "proto",
        "// note\nsyntax = \"proto3\";\nmessage Box { string name = 1; }",
        &[
            ("// note", "comment"),
            ("message", "keyword"),
            ("\"proto3\"", "string"),
        ],
    ),
    (
        "python",
        "# note\ndef go():\n    return \"hi\"",
        &[
            ("# note", "comment"),
            ("def", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "ruby",
        "# note\ndef go\n  \"hi\"\nend",
        &[
            ("# note", "comment"),
            ("def", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "rust",
        "// note\nfn main() { let s = \"hi\"; }",
        &[
            ("// note", "comment"),
            ("fn", "keyword"),
            ("let", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "scala",
        "// note\nobject App { val s = \"hi\" }",
        &[
            ("// note", "comment"),
            ("object", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "sql",
        "-- note\nSELECT name FROM users WHERE id = 'x';",
        &[
            ("-- note", "comment"),
            ("SELECT", "keyword"),
            ("'x'", "string"),
        ],
    ),
    (
        "svelte",
        "<script>\n  let count = 0;\n</script>\n<section class=\"x\">{count}</section>",
        &[("let", "keyword"), ("section", "tag")],
    ),
    (
        "swift",
        "// note\nfunc go() -> String { return \"hi\" }",
        &[
            ("// note", "comment"),
            ("func", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "toml",
        "# note\n[package]\nname = \"app\"",
        &[("# note", "comment"), ("\"app\"", "string")],
    ),
    ("tsx", JSX, JSX_WORDS),
    (
        "typescript",
        "// note\ninterface Box { name: string }\nconst s = \"hi\";",
        &[
            ("// note", "comment"),
            ("interface", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "yaml",
        "# note\nname: \"app\"\nlist:\n  - one",
        &[("# note", "comment"), ("\"app\"", "string")],
    ),
    (
        "zig",
        "// note\nconst std = @import(\"std\");\npub fn main() void {}",
        &[
            ("// note", "comment"),
            ("const", "keyword"),
            ("\"std\"", "string"),
        ],
    ),
    (
        "json",
        "{\"name\": \"app\", \"n\": 1}",
        &[("\"app\"", "string"), ("1", "number")],
    ),
    // What `grammars` adds.
    (
        "ada",
        "-- note\nprocedure Hello is\nbegin\n   Put_Line (\"hi\");\nend Hello;",
        &[
            ("-- note", "comment"),
            ("procedure", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "commonlisp",
        "; note\n(defun go (x) \"hi\")",
        &[("; note", "comment"), ("\"hi\"", "string")],
    ),
    (
        "dart",
        "// note\nvoid main() { final s = \"hi\"; }",
        &[
            ("// note", "comment"),
            ("final", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "dockerfile",
        "# note\nFROM alpine:3\nRUN echo hi\nENV A=1",
        &[
            ("# note", "comment"),
            ("FROM", "keyword"),
            ("RUN", "keyword"),
        ],
    ),
    (
        "elm",
        "-- note\nmodule Main exposing (main)\nmain = text \"hi\"",
        &[
            ("-- note", "comment"),
            ("module", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "erlang",
        "% note\n-module(app).\ngo() -> case x of _ -> \"hi\" end.",
        &[
            ("% note", "comment"),
            ("case", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "gdscript",
        "# note\nextends Node\nfunc _ready():\n\tvar s = \"hi\"",
        &[
            ("# note", "comment"),
            ("func", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "gleam",
        "// note\npub fn main() { let s = \"hi\" }",
        &[
            ("// note", "comment"),
            ("fn", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "glsl",
        "// note\nvoid main() { if (t > 0.0) return; }\nuniform float t;",
        &[
            ("// note", "comment"),
            ("uniform", "keyword"),
            ("if", "keyword"),
        ],
    ),
    (
        "groovy",
        "// note\ndef s = \"hi\"\nclass Box {}",
        &[
            ("// note", "comment"),
            ("class", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "haskell",
        "-- note\nmodule Main where\nmain = putStrLn \"hi\"",
        &[
            ("-- note", "comment"),
            ("module", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "hcl",
        "# note\nresource \"aws_s3_bucket\" \"b\" {\n  bucket = \"hi\"\n  count  = 1\n  tags   = [for t in var.x : t]\n}",
        &[
            ("# note", "comment"),
            ("resource", "type"),
            ("\"hi\"", "string"),
            ("count", "property"),
            ("for", "keyword"),
        ],
    ),
    (
        "ini",
        "; note\n[core]\nname = app",
        &[("; note", "comment")],
    ),
    (
        "luau",
        "-- note\nlocal s: string = \"hi\"\nfunction go() end",
        &[
            ("-- note", "comment"),
            ("local", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "matlab",
        "% note\nfunction y = go(x)\n  s = 'hi';\nend",
        &[
            ("% note", "comment"),
            ("function", "keyword"),
            ("'hi'", "string"),
        ],
    ),
    (
        "nix",
        "# note\n{ pkgs }: let s = \"hi\"; in s",
        &[
            ("# note", "comment"),
            ("let", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "objc",
        "// note\n@interface Box : NSObject\n@end\nNSString *s = @\"hi\";",
        &[("// note", "comment"), ("\"hi\"", "string")],
    ),
    (
        "pascal",
        "{ note }\nprogram Hello;\nbegin\n  writeln('hi');\nend.",
        &[
            ("{ note }", "comment"),
            ("program", "keyword"),
            ("'hi'", "string"),
        ],
    ),
    (
        "perl",
        "# note\nmy $s = \"hi\";\nsub go { return 1; }",
        &[
            ("# note", "comment"),
            ("my", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "powershell",
        "# note\nfunction Go { $s = \"hi\"; if ($s) { return } }",
        &[
            ("# note", "comment"),
            ("function", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "prisma",
        "// note\nmodel User {\n  id   Int    @id\n  name String @default(\"x\")\n}",
        &[
            ("// note", "comment"),
            ("model", "keyword"),
            ("\"x\"", "string"),
        ],
    ),
    (
        "prolog",
        "% note\nhello(X) :- write(\"hi\").",
        &[("% note", "comment")],
    ),
    (
        "r",
        "# note\nf <- function(x) { if (x) \"hi\" }",
        &[
            ("# note", "comment"),
            ("function", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "scheme",
        "; note\n(define (go x) \"hi\")",
        &[("; note", "comment"), ("\"hi\"", "string")],
    ),
    (
        "solidity",
        "// note\ncontract Box { string s = \"hi\"; }",
        &[
            ("// note", "comment"),
            ("contract", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "starlark",
        "# note\ndef go():\n    return \"hi\"",
        &[
            ("# note", "comment"),
            ("def", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "vue",
        "<template>\n  <section class=\"x\">{{ msg }}</section>\n</template>\n<script setup lang=\"ts\">\nconst msg: string = \"hi\";\n</script>",
        &[
            ("section", "tag"),
            ("const", "keyword"),
            ("\"hi\"", "string"),
        ],
    ),
    (
        "xml",
        "<?xml version=\"1.0\"?>\n<!-- note -->\n<box name=\"x\">hi</box>",
        &[("<!-- note -->", "comment"), ("box", "tag")],
    ),
    // Names code blocks use.
    ("jsx", JSX, JSX_WORDS),
    (
        "golang",
        "// note\npackage main",
        &[("// note", "comment"), ("package", "keyword")],
    ),
    (
        "shell",
        "# note\nif true; then echo \"hi\"; fi",
        &[("# note", "comment"), ("if", "keyword")],
    ),
    (
        "tf",
        "# note\nlocals { name = \"x\" }",
        &[("# note", "comment"), ("\"x\"", "string")],
    ),
];

/// The colour the last style covering `byte` gives it.
fn colour_at(styles: &[(Range<usize>, HighlightStyle)], byte: usize) -> Option<Hsla> {
    styles
        .iter()
        .rev()
        .find(|(range, _)| range.contains(&byte))
        .and_then(|(_, style)| style.color)
}

/// Why `lang`'s sample doesn't colour as it should, one line a word.
fn misses(theme: &HighlightTheme, (lang, code, words): &Sample) -> Vec<String> {
    let mut highlighter = SyntaxHighlighter::new(lang);
    highlighter.update(None, &Rope::from_str(code), None);
    let styles = highlighter.styles(&(0..code.len()), theme);
    words
        .iter()
        .filter_map(|(word, capture)| {
            let expected = theme.style(capture).and_then(|style| style.color);
            assert!(expected.is_some(), "the theme has no colour for {capture}");
            let start = code
                .find(word)
                .unwrap_or_else(|| panic!("{word:?} isn't in {lang}'s sample"));
            let got = colour_at(&styles, start);
            (start..start + word.len())
                .any(|byte| colour_at(&styles, byte) != expected)
                .then(|| format!("{lang}: {word:?} should be {capture}, is {got:?}"))
        })
        .collect()
}

#[test]
fn every_language_colours_its_keywords_strings_and_comments() {
    register();
    let theme = HighlightTheme::default_dark();
    let misses: Vec<String> = SAMPLES
        .iter()
        .flat_map(|sample| misses(&theme, sample))
        .collect();
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}

#[test]
fn every_alias_names_a_grammar() {
    register();
    let registry = LanguageRegistry::singleton();
    for (alias, name) in ALIASES {
        let config = registry.language(alias);
        assert!(
            config
                .as_ref()
                .is_some_and(gpui_component::highlighter::LanguageConfig::has_grammar),
            "{alias} names no grammar ({name})"
        );
        assert_eq!(
            config.map(|config| config.name),
            registry.language(name).map(|config| config.name),
            "{alias}"
        );
    }
}

/// Predicates tree-sitter skips whose patterns are right without them:
/// Objective-C's `#has-ancestor?` keeps a field `@property` only inside a
/// struct, and every field is a property anyway; Luau's `#offset!` trims a
/// doc comment's `---` for a language no one registers.
const HARMLESS_UNRUN: [&str; 2] = ["has-ancestor?", "offset!"];

#[test]
fn every_registered_query_compiles() {
    register();
    let registry = LanguageRegistry::singleton();
    let names: Vec<String> = Language::all()
        .map(|language| language.name().to_string())
        .chain(added().into_iter().map(|config| config.name.to_string()))
        .collect();
    let failures: Vec<String> = names
        .iter()
        .filter_map(|name| {
            let config = registry.language(name)?;
            let language = config.language.as_ref()?;
            [
                ("highlights", &config.highlights),
                ("injections", &config.injections),
            ]
            .into_iter()
            .filter_map(
                |(kind, query)| match tree_sitter::Query::new(language, query) {
                    Err(err) => Some(format!("{name} {kind}: {err}")),
                    // A predicate tree-sitter doesn't run (Neovim's `#lua-match?`)
                    // is ignored, so its pattern matches more than it should.
                    Ok(query) => {
                        let ignored: Vec<String> = (0..query.pattern_count())
                            .flat_map(|pattern| query.general_predicates(pattern))
                            .map(|predicate| predicate.operator.to_string())
                            .filter(|operator| !HARMLESS_UNRUN.contains(&operator.as_str()))
                            .collect();
                        (!ignored.is_empty())
                            .then(|| format!("{name} {kind}: predicates not run: {ignored:?}"))
                    }
                },
            )
            .reduce(|a, b| format!("{a}\n{b}"))
        })
        .collect();
    assert!(
        failures.is_empty(),
        "queries that don't compile:\n{}",
        failures.join("\n")
    );
}
