//! Required REST surface, independently of the server version string.
use crate::KaneoError;
/// Earliest supported release.
pub const FLOOR: &str = "v2.29.3";
/// One required HTTP operation.
#[derive(Debug, Clone, Copy)]
pub struct Operation {
    pub method: &'static str,
    pub path: &'static str,
}
/// Operations actually used by Ensemblr.
pub const REQUIRED: &[Operation] = &[
    Operation {
        method: "GET",
        path: "/user/me",
    },
    Operation {
        method: "GET",
        path: "/workspace",
    },
    Operation {
        method: "GET",
        path: "/workspace/{id}/members",
    },
    Operation {
        method: "GET",
        path: "/project",
    },
    Operation {
        method: "GET",
        path: "/column/{projectId}",
    },
    Operation {
        method: "GET",
        path: "/label/workspace/{id}",
    },
    Operation {
        method: "GET",
        path: "/label/task/{id}",
    },
    Operation {
        method: "GET",
        path: "/task/tasks/{projectId}",
    },
    Operation {
        method: "GET",
        path: "/task/{id}",
    },
    Operation {
        method: "GET",
        path: "/task/{id}/description",
    },
    Operation {
        method: "GET",
        path: "/task/by-ticket-id/{ticket}",
    },
    Operation {
        method: "GET",
        path: "/search",
    },
    Operation {
        method: "GET",
        path: "/comment/{taskId}",
    },
    Operation {
        method: "GET",
        path: "/asset/{id}",
    },
    Operation {
        method: "PUT",
        path: "/label/{id}/task",
    },
    Operation {
        method: "DELETE",
        path: "/label/{id}/task",
    },
    Operation {
        method: "POST",
        path: "/task/{projectId}",
    },
    Operation {
        method: "PATCH",
        path: "/task/{id}",
    },
    Operation {
        method: "POST",
        path: "/comment/{taskId}",
    },
    Operation {
        method: "GET",
        path: "/task-relation/{taskId}",
    },
    Operation {
        method: "POST",
        path: "/task-relation",
    },
    Operation {
        method: "DELETE",
        path: "/task-relation/{id}",
    },
];
/// Checks parsed `OpenAPI` paths for every required operation.
/// # Errors
/// Returns missing operations with the supported floor, or malformed input.
pub fn check(spec: &serde_json::Value) -> Result<(), KaneoError> {
    let paths = spec
        .get("paths")
        .and_then(serde_json::Value::as_object)
        .ok_or(KaneoError::Malformed)?;
    let missing: Vec<_> = REQUIRED
        .iter()
        .filter(|op| {
            !paths.iter().any(|(path, methods)| {
                same_template(op.path, path)
                    && methods
                        .get(op.method.to_ascii_lowercase())
                        .is_some_and(serde_json::Value::is_object)
            })
        })
        .map(|op| format!("{} {}", op.method, op.path))
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(KaneoError::SpecMismatch {
            missing,
            floor: FLOOR,
        })
    }
}
/// Compares entire path segments, treating whole template parameters as unnamed slots.
fn same_template(required: &str, actual: &str) -> bool {
    let left: Vec<_> = required.split('/').collect();
    let right: Vec<_> = actual.split('/').collect();
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|(a, b)| *a == b || parameter(a) && parameter(b))
}
/// Reports whether a path segment consists of one nonempty template parameter.
fn parameter(segment: &str) -> bool {
    segment
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
        .is_some_and(|name| !name.is_empty() && !name.contains(['{', '}']))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Verifies the exact required surface, dropped operations and unreadable specs.
    #[test]
    fn required_surface() {
        let mut paths = serde_json::Map::new();
        for op in REQUIRED {
            paths
                .entry(op.path)
                .or_insert_with(|| serde_json::json!({}))[op.method.to_ascii_lowercase()] =
                serde_json::json!({});
        }
        let mut spec = serde_json::json!({"paths":paths});
        assert!(check(&spec).is_ok());
        spec["paths"].as_object_mut().unwrap().remove("/user/me");
        let err = check(&spec).unwrap_err().to_string();
        assert!(err.contains("GET /user/me") && err.contains(FLOOR));
        assert_eq!(check(&serde_json::json!({})), Err(KaneoError::Malformed));
        assert!(!REQUIRED.iter().any(|op| op.path == "/task/assigned"));
    }
}
