//! Organization-scoped requests with shared tracker limits.

use super::{
    LinearCreateComment, LinearCreateIssue, LinearGetIssue, LinearGetMetadata, LinearListIssues,
    LinearUpdateIssue,
};
use schemars::JsonSchema;
use serde::Deserialize;

/// Kaneo request scoped to an organization, using the shared validated body.
#[derive(Debug, Clone, PartialEq, Eq, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct KaneoRequest<T> {
    /// Organization owning the ticket ids, by its id or by the slug its issues'
    /// URLs carry; required for issue operations.
    pub organization: String,
    /// Shared request fields and limits.
    #[schemars(flatten)]
    pub body: T,
}

impl<'de, T: serde::de::DeserializeOwned> Deserialize<'de> for KaneoRequest<T> {
    /// Decodes `deserializer` into an organization and a strictly validated shared body.
    /// Returns the request with its organization separated from the body.
    ///
    /// # Errors
    /// Returns a decode error for missing organization, unknown fields or invalid body values.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let fields = serde_json::Value::deserialize(deserializer)?;
        let organization = fields
            .get("organization")
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| <D::Error as serde::de::Error>::custom("Name the owning organization."))?
            .to_owned();
        let fields = fields
            .as_object()
            .ok_or_else(|| <D::Error as serde::de::Error>::custom("Expected an object."))?;
        if fields.contains_key("projectId") {
            return Err(<D::Error as serde::de::Error>::custom(
                "Use teamId for the Kaneo numbering project; projectId is unsupported.",
            ));
        }
        let body = serde_json::Value::Object(
            fields
                .iter()
                .filter(|(key, _)| key.as_str() != "organization")
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
        );
        let body = serde_json::from_value(body).map_err(<D::Error as serde::de::Error>::custom)?;
        Ok(Self { organization, body })
    }
}

/// Kaneo `ListIssues` with shared limits.
pub type KaneoListIssues = KaneoRequest<LinearListIssues>;
/// Kaneo `GetIssue` with shared limits.
pub type KaneoGetIssue = KaneoRequest<LinearGetIssue>;
/// Kaneo `GetMetadata` with shared limits.
pub type KaneoGetMetadata = KaneoRequest<LinearGetMetadata>;
/// Kaneo `CreateComment` with shared limits.
pub type KaneoCreateComment = KaneoRequest<LinearCreateComment>;
/// Kaneo `CreateIssue` with shared limits.
pub type KaneoCreateIssue = KaneoRequest<LinearCreateIssue>;
/// Kaneo `UpdateIssue` with shared limits.
pub type KaneoUpdateIssue = KaneoRequest<LinearUpdateIssue>;

/// Adapts the shared `schema` for Kaneo descriptions and supported fields, returning an independent value.
pub(crate) fn kaneo_schema(schema: serde_json::Value) -> serde_json::Value {
    match schema {
        serde_json::Value::String(text) => serde_json::Value::String(
            text.replace("Linear", "Kaneo")
                .replace("linear_", "kaneo_")
                .replace("The team, from", "The numbering project, from")
                .replace("One team's issues.", "One numbering project's issues."),
        ),
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.into_iter().map(kaneo_schema).collect())
        }
        serde_json::Value::Object(fields) => serde_json::Value::Object(
            fields
                .into_iter()
                .filter(|(key, _)| key != "projectId")
                .map(|(key, value)| (key, kaneo_schema(value)))
                .collect(),
        ),
        other => other,
    }
}

#[cfg(test)]
mod kaneo_tests {
    use crate::{Op, args};
    use serde_json::json;

    /// Verifies organization, schema choices and shared write limits for Kaneo calls.
    #[test]
    fn kaneo_requires_an_organization_and_reuses_write_limits() {
        let schema = args::schema(Op::KaneoCreateIssue);
        assert!(!schema.to_string().contains("Linear"));
        assert!(schema["properties"].get("projectId").is_none());
        assert!(args::parse(Op::KaneoCreateIssue, json!({"organization":"org", "teamId":"project", "title":"ok", "projectId":"ignored"})).is_err());
        assert!(args::parse(Op::KaneoGetIssue, json!({"issueId":"1"})).is_err());
        assert!(args::parse(Op::KaneoUpdateIssue, json!({"organization":"org", "issueId":"1", "title":"ok", "pullRequestUrl":"https://example.test/pr/1"})).is_err());
        for (op, input) in [
            (
                Op::KaneoCreateIssue,
                json!({"organization":"org", "teamId":"project", "title":"x".repeat(256)}),
            ),
            (
                Op::KaneoCreateComment,
                json!({"organization":"org", "issueId":"1", "commentBody":"x".repeat(8001)}),
            ),
            (
                Op::KaneoUpdateIssue,
                json!({"organization":"org", "issueId":"1", "priority":5}),
            ),
            (
                Op::KaneoUpdateIssue,
                json!({"organization":"org", "issueId":"1"}),
            ),
        ] {
            assert!(args::parse(op, input).is_err());
        }
        assert!(
            args::parse(
                Op::KaneoCreateIssue,
                json!({"organization":"org", "teamId":"project", "title":"ok", "priority":4})
            )
            .is_ok()
        );
    }
}
