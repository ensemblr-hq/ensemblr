; Vue single-file components: HTML's tags, plus the directives.
(comment) @comment
(tag_name) @tag
(erroneous_end_tag_name) @tag
(doctype) @tag.doctype
["<" ">" "</" "/>" "<!"] @punctuation.bracket
(attribute_name) @attribute
(attribute (quoted_attribute_value) @string)
(attribute (attribute_value) @string)
(directive_name) @attribute
(directive_modifier) @property
(directive_value) @property
(entity) @string.escape
["{{" "}}"] @punctuation.special
