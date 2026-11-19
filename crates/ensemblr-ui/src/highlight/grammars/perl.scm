; Perl.
[(comments) (pod_statement)] @comment
[
  (string_single_quoted) (string_double_quoted) (string_q_quoted)
  (string_qq_quoted) (backtick_quoted) (command_qx_quoted)
  (heredoc_body_statement) (word_list_qw)
] @string
(escape_sequence) @string.escape
[(integer) (floating_point) (hexadecimal) (octal) (scientific_notation) (version)] @number
[(true) (false)] @constant
(special_literal) @constant
[(scalar_variable) (array_variable) (hash_variable) (package_variable) (special_scalar_variable)] @variable.special
(function_definition name: (identifier) @function)
(function_definition_without_sub name: (identifier) @function)
(call_expression_with_bareword function_name: (identifier) @function)
(method_invocation function_name: (identifier) @function)
(package_name) @type
(module_name) @type
(label) @label
[(pattern_matcher) (substitution_pattern_s) (transliteration_tr_or_y) (regex_pattern_qr)] @string.regex
(scope) @keyword
(loop_control_keyword) @keyword
[
  "BEGIN" "CHECK" "END" "INIT" "UNITCHECK" "and" "bless" "cmp" "continue"
  "else" "elsif" "eq" "for" "foreach" "ge" "goto" "gt" "if" "isa" "last" "le"
  "local" "lt" "my" "ne" "next" "no" "not" "or" "our" "package" "redo"
  "require" "return" "state" "sub" "unless" "until" "use" "when" "while" "xor"
] @keyword
