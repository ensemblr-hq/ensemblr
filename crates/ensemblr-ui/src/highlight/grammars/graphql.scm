; GraphQL. Bundled grammar, but gpui-component ships no query for it.
(comment) @comment
(string_value) @string
(description) @comment.doc
[(int_value) (float_value)] @number
[(boolean_value) (null_value)] @constant
[
  "directive" "enum" "extend" "fragment" "implements" "input" "interface"
  "mutation" "on" "query" "repeatable" "scalar" "schema" "subscription"
  "type" "union"
] @keyword
(operation_type) @keyword
(variable) @variable.special
(operation_definition (name) @function)
(fragment_definition (fragment_name (name) @function))
(fragment_spread (fragment_name (name) @function))
(field (name) @property)
(field (alias (name) @property))
(field_definition (name) @property)
(input_value_definition (name) @property)
(argument (name) @property)
(object_field (name) @property)
(named_type (name) @type)
(object_type_definition (name) @type)
(interface_type_definition (name) @type)
(input_object_type_definition (name) @type)
(enum_type_definition (name) @type)
(scalar_type_definition (name) @type)
(union_type_definition (name) @type)
(directive_definition (name) @attribute)
(directive (name) @attribute)
(enum_value (name) @constant)
(enum_value_definition (enum_value (name) @constant))
(directive_location) @constant
