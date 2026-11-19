; GDScript.
(comment) @comment
[(string) (string_name)] @string
(escape_sequence) @string.escape
[(integer) (float)] @number
[(true) (false) (null)] @constant
(function_definition name: (name) @function)
(constructor_definition "_init" @function)
(class_definition name: (name) @type)
(class_name_statement (name) @type)
(extends_statement (type) @type)
(type) @type
(enum_definition name: (name) @type)
(enumerator left: (identifier) @constant)
(const_statement name: (name) @constant)
(signal_statement name: (name) @function)
(annotation) @attribute
(call (identifier) @function)
(attribute_call (identifier) @function)
(get_node) @string.special
(region_start) @comment
(region_end) @comment
[
  "and" "as" "await" "break" "class" "class_name" "const" "continue" "elif"
  "else" "enum" "export" "extends" "for" "func" "get" "if" "in" "is" "match"
  "not" "onready" "or" "pass" "return" "set" "signal" "var" "when"
  "while"
] @keyword
[(static_keyword) (remote_keyword)] @keyword
