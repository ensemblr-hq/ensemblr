//! Request validation from Kaneo v2.53.0's pinned `OpenAPI` operations.
use serde_json::Value;

/// Validates `method`, `path` and optional JSON `body`, returning whether Kaneo accepts their shapes.
pub(super) fn valid(method: &str, path: &str, body: Option<&Value>) -> bool {
    let Ok(url) = url::Url::parse(&format!("http://fake{path}")) else {
        return false;
    };
    if let Some(ticket) = url.path().strip_prefix("/task/by-ticket-id/")
        && !ticket.rsplit_once('-').is_some_and(|(prefix, number)| {
            ticket.len() <= 128
                && !prefix.is_empty()
                && !number.is_empty()
                && number.bytes().all(|c| c.is_ascii_digit())
                && number
                    .parse::<u32>()
                    .is_ok_and(|n| (1..=2_147_483_647).contains(&n))
        })
    {
        return false;
    }
    let Ok(contract) = serde_json::from_str::<Value>(include_str!("contract.json")) else {
        return false;
    };
    let Some(operation) = contract["paths"].as_object().and_then(|paths| {
        paths.iter().find_map(|(template, ops)| {
            let a: Vec<_> = template.split('/').collect();
            let b: Vec<_> = url.path().split('/').collect();
            (a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.starts_with('{') || *a == b))
                .then(|| ops.get(method.to_ascii_lowercase()))
                .flatten()
        })
    }) else {
        return true;
    };
    let query: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
    if operation["parameters"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|p| {
            p["in"] == "query"
                && p["required"] == true
                && p["name"]
                    .as_str()
                    .is_none_or(|name| !query.contains_key(name))
        })
    {
        return false;
    }
    let schema = &operation["requestBody"]["content"]["application/json"]["schema"];
    schema.is_null() || body.is_some_and(|v| matches_schema(schema, v))
}

/// Checks JSON `value` recursively against the pinned `schema`, returning false for missing or mistyped fields.
fn matches_schema(schema: &Value, value: &Value) -> bool {
    if let Some(reference) = schema["$ref"].as_str() {
        let Ok(contract) = serde_json::from_str::<Value>(include_str!("contract.json")) else {
            return false;
        };
        return contract
            .pointer(&reference[1..])
            .is_some_and(|s| matches_schema(s, value));
    }
    if let Some(parts) = schema["allOf"].as_array()
        && !parts.iter().all(|s| matches_schema(s, value))
    {
        return false;
    }
    if !matches_type(schema, value) {
        return false;
    }
    if let Some(fields) = value.as_object()
        && !matches_fields(schema, fields)
    {
        return false;
    }
    if let Some(items) = value.as_array()
        && items.iter().any(|v| !matches_schema(&schema["items"], v))
    {
        return false;
    }
    true
}

/// Checks `value` against the type or types `schema` names; a schema naming none takes any.
fn matches_type(schema: &Value, value: &Value) -> bool {
    let types: Vec<_> = schema["type"].as_array().map_or_else(
        || schema["type"].as_str().into_iter().collect(),
        |v| v.iter().filter_map(Value::as_str).collect(),
    );
    types.is_empty()
        || types.iter().any(|t| match *t {
            "string" => value.is_string(),
            "null" => value.is_null(),
            "object" => value.is_object(),
            "array" => value.is_array(),
            "boolean" => value.is_boolean(),
            "number" => value.is_number(),
            "integer" => value.is_i64() || value.is_u64(),
            _ => false,
        })
}

/// Checks an object's `fields` for `schema`'s required names and property types.
fn matches_fields(schema: &Value, fields: &serde_json::Map<String, Value>) -> bool {
    let missing = schema["required"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|k| k.as_str().is_none_or(|name| !fields.contains_key(name)));
    !missing
        && fields.iter().all(|(k, v)| {
            schema["properties"]
                .get(k)
                .is_none_or(|s| matches_schema(s, v))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Verifies required queries and ticket syntax against the pinned API's validation behavior.
    #[test]
    fn required_queries_and_ticket_suffix() {
        assert!(!valid("GET", "/project", None));
        assert!(valid("GET", "/project?workspaceId=org", None));
        assert!(!valid("GET", "/search?q=x", None));
        assert!(!valid("GET", "/search?workspaceId=org", None));
        assert!(!valid("GET", "/task/by-ticket-id/opaque", None));
        assert!(valid("GET", "/task/by-ticket-id/ENG-12", None));
        for ticket in [
            "ENG-0".to_owned(),
            "ENG-2147483648".to_owned(),
            format!("{}-1", "A".repeat(127)),
        ] {
            assert!(!valid("GET", &format!("/task/by-ticket-id/{ticket}"), None));
        }
        assert!(valid("GET", "/task/by-ticket-id/ENG-2147483647", None));
    }

    /// Verifies missing required fields and null or wrong field types on every required write.
    #[test]
    fn required_write_shapes() {
        let contract: Value = serde_json::from_str(include_str!("contract.json")).unwrap();
        for (path, operations) in contract["paths"].as_object().unwrap() {
            for (method, operation) in operations.as_object().unwrap() {
                let schema = &operation["requestBody"]["content"]["application/json"]["schema"];
                if schema.is_null() {
                    continue;
                }
                assert!(!valid(&method.to_uppercase(), path, None));
                for (field, shape) in schema["properties"].as_object().unwrap() {
                    let mut body = json!({});
                    for required in schema["required"].as_array().into_iter().flatten() {
                        body[required.as_str().unwrap()] = json!("value");
                    }
                    body[field] = if shape["type"] == "array" {
                        json!({})
                    } else {
                        json!([])
                    };
                    assert!(
                        !valid(&method.to_uppercase(), path, Some(&body)),
                        "{method} {path}: {field}"
                    );
                    if shape["type"] == "string" {
                        body[field] = Value::Null;
                        assert!(!valid(&method.to_uppercase(), path, Some(&body)));
                    }
                }
            }
        }
    }
}
