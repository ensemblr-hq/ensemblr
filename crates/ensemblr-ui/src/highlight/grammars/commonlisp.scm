; Common Lisp. The grammar has no keyword tokens for most forms: a form's
; head is a symbol, so only the defining forms and `loop`'s words colour.
[(comment) (block_comment)] @comment
(str_lit) @string
(char_lit) @string
(num_lit) @number
(complex_num_lit) @number
(nil_lit) @constant
(kwd_lit) @constant
(kwd_symbol) @constant
(defun_keyword) @keyword
(defun_header function_name: (sym_lit) @function)
(self_referential_reader_macro) @keyword
(for_clause_word) @keyword
(accumulation_verb) @keyword
(loop_macro "loop" @keyword)
(quoting_lit "'" @punctuation.special)
(package_lit) @type
