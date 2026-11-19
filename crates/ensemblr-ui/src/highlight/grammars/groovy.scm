; Groovy, whose grammar is Java's with closures and `def`.
[(line_comment) (block_comment) (shebang)] @comment
[(string_literal) (character_literal)] @string
(escape_sequence) @string.escape
[
  (decimal_integer_literal) (hex_integer_literal) (octal_integer_literal)
  (binary_integer_literal) (decimal_floating_point_literal)
  (hex_floating_point_literal)
] @number
[(true) (false) (null_literal)] @constant
[(this) (super)] @variable.special
(type_identifier) @type
[(integral_type) (floating_point_type) (boolean_type) (void_type)] @type
(class_declaration name: (identifier) @type)
(interface_declaration name: (identifier) @type)
(enum_declaration name: (identifier) @type)
(method_declaration name: (identifier) @function)
(method_invocation name: (identifier) @function)
(constructor_declaration name: (identifier) @type)
(field_access field: (identifier) @property)
(marker_annotation name: (identifier) @attribute)
(annotation name: (identifier) @attribute)
(labeled_statement (identifier) @label)
[
  "abstract" "as" "assert" "break" "case" "catch" "class" "continue" "def"
  "default" "do" "else" "enum" "extends" "final" "finally" "for" "if"
  "implements" "import" "in" "instanceof" "interface" "native" "new"
  "package" "private" "protected" "public" "record" "return" "static"
  "switch" "synchronized" "throw" "throws" "transient" "try" "volatile"
  "while" "yield"
] @keyword
