; Protocol Buffers. Bundled grammar, but gpui-component ships no query for it.
(comment) @comment
(string) @string
["\"proto2\"" "\"proto3\""] @string
(escape_sequence) @string.escape
[(int_lit) (float_lit)] @number
[(true) (false)] @constant
[
  "syntax" "edition" "package" "option" "import" "service" "rpc" "returns"
  "message" "enum" "oneof" "repeated" "optional" "required" "reserved"
  "extend" "extensions" "to" "max" "map" "stream" "weak" "public"
] @keyword
[(key_type) (type)] @type
(message_name (identifier) @type)
(enum_name (identifier) @type)
(service_name (identifier) @type)
(rpc_name (identifier) @function)
(field (identifier) @property)
(map_field (identifier) @property)
(oneof_field (identifier) @property)
(enum_field (identifier) @constant)
(field_number) @number
