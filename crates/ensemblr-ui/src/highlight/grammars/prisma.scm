; Prisma schemas.
[(comment) (developer_comment)] @comment
(string) @string
(number) @number
[(true) (false) (null)] @constant
["datasource" "enum" "generator" "model" "type" "view"] @keyword
(model_declaration (identifier) @type)
(view_declaration (identifier) @type)
(enum_declaration (identifier) @type)
(type_declaration (identifier) @type)
(datasource_declaration (identifier) @type)
(generator_declaration (identifier) @type)
(column_declaration (identifier) @property)
(column_type (identifier) @type)
(enumeral) @constant
(call_expression (identifier) @function)
(attribute (identifier) @attribute)
(attribute (call_expression (identifier) @attribute))
(block_attribute_declaration (identifier) @attribute)
(block_attribute_declaration (call_expression (identifier) @attribute))
["@" "@@"] @attribute
