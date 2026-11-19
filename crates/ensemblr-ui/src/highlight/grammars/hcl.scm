; HCL and Terraform: written for Ensemblr from tree-sitter-hcl's node types.
; Later patterns override earlier ones.

(identifier) @variable

[
  (string_lit)
  (quoted_template)
  (heredoc_template)
  (template_literal)
] @string

[
  (heredoc_start)
  (heredoc_identifier)
] @punctuation.delimiter

(numeric_lit) @number

(bool_lit) @boolean

(null_lit) @constant

[
  "if"
  "else"
  "endif"
  "for"
  "endfor"
  "in"
] @keyword

(block
  (identifier) @type)

(attribute
  (identifier) @property)

(get_attr
  (identifier) @property)

(function_call
  (identifier) @function)

[
  "="
  "=="
  "!="
  "<"
  "<="
  ">"
  ">="
  "+"
  "-"
  "*"
  "/"
  "%"
  "&&"
  "||"
  "!"
  "?"
  ":"
  "=>"
] @operator

[
  "("
  ")"
  "["
  "]"
  (block_start)
  (block_end)
  (object_start)
  (object_end)
  (tuple_start)
  (tuple_end)
] @punctuation.bracket

[
  "."
  ","
] @punctuation.delimiter

[
  (template_interpolation_start)
  (template_interpolation_end)
  (template_directive_start)
  (template_directive_end)
] @punctuation.special

(comment) @comment
