; MATLAB and Octave.
(comment) @comment
(string) @string
(escape_sequence) @string.escape
(number) @number
(function_definition name: (identifier) @function)
(function_call name: (identifier) @function)
(class_definition name: (identifier) @type)
(property name: (identifier) @property)
(field_expression field: (identifier) @property)
(end_keyword) @keyword
[
  "arguments" "break" "case" "catch" "classdef" "continue" "else" "elseif"
  "end" "endfunction" "enumeration" "events" "for" "function" "global" "if"
  "methods" "otherwise" "parfor" "persistent" "properties" "return" "spmd"
  "switch" "try" "while"
] @keyword
