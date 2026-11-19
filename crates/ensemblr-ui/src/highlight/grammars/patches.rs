//! Patterns put in front of a grammar's own query. gpui-component's
//! highlighter gives the first capture of a node the colour, so each of these
//! wins over the query behind it where that leaves a comment, string or
//! keyword with a capture that has no colour (`@spell`, `@conditional`,
//! `@type.qualifier`), or with another colour.

/// A pattern of a grammar's query that colours a node the wrong way, which
/// no pattern put in front can beat, as `(from, to)`: `PowerShell`'s
/// assignment values, which wrap their string in a capture with no colour.
pub(super) const POWERSHELL_ASSIGNMENT: (&str, &str) = (
    "(assignment_expression\n  value: (pipeline) @assignvalue)",
    "",
);

/// Elixir's `def`, `defmodule` and the rest, which a later pattern of the
/// crate's own query takes back.
pub(super) const ELIXIR: &str = r#"
(call
  target: (identifier) @keyword
  (#any-of? @keyword "def" "defdelegate" "defexception" "defguard" "defguardp"
    "defimpl" "defmacro" "defmacrop" "defmodule" "defp" "defprotocol" "defstruct"
    "alias" "case" "cond" "for" "if" "import" "quote" "raise" "receive" "require"
    "try" "unless" "use" "with"))
"#;

/// HTML's attribute values with their quotes: its query colours only what
/// is between them.
pub(super) const HTML: &str = "(quoted_attribute_value) @string";

/// Make's conditionals and directives, which its query captures as
/// `@conditional` and `@include`.
pub(super) const MAKE: &str = r#"
["ifeq" "ifneq" "ifdef" "ifndef" "else" "endif" "include" "sinclude" "define"
 "endef" "export" "unexport" "override" "private" "undefine" "vpath"] @keyword
"#;

/// Scala's comments, which its query also captures as `@spell`.
pub(super) const SCALA: &str = "[(comment) (block_comment)] @comment";

/// GLSL's storage qualifiers, which its query captures as
/// `@type.qualifier`.
pub(super) const GLSL: &str = r#"
["in" "out" "inout" "uniform" "shared" "layout" "attribute" "varying" "buffer"
 "coherent" "readonly" "writeonly" "precision" "highp" "mediump" "lowp"
 "centroid" "sample" "patch" "smooth" "flat" "noperspective" "invariant"
 "precise"] @keyword
"#;

/// PowerShell's strings other than the plain `'…'` ones its query colours.
pub(super) const POWERSHELL: &str = r"
[(expandable_string_literal) (expandable_here_string_literal)
 (verbatim_string_characters) (verbatim_here_string_characters)] @string
";

/// Solidity's struct-expression pattern, which its crate wrote so that
/// tree-sitter 0.26 rejects the whole query.
pub(super) const SOLIDITY_STRUCT: (&str, &str) = (
    "(struct_expression type: ((expression(identifier)) @type .))",
    "(struct_expression type: (expression (identifier) @type))",
);
