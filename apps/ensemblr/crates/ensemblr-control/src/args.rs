//! Every op's arguments: one struct per op, strict (an unknown key is
//! `invalid-args` naming the keys the op takes), camelCase on the wire, and
//! the same struct gives MCP its `inputSchema` ([`schema`]). The names and
//! required flags are a contract (ADR 0107), held against Ensemblr 0.2's
//! reference by `tests/conformance.rs`.
//!
//! The structs live in a file per Builder: [`conversation`] (C),
//! [`workspace`] (B), [`terminal`] (A) and phase 13's [`bridge`], each
//! with its group's `Args` enum and the cross-field rules its `check`
//! applies after the schema (exactly one of, not both, a peer needs a
//! title, a workspace-relative path). A field's doc comment is what the model reads about it. This file
//! is the lead's: the alias rewrite, the parse and the schemas.

pub mod bridge;
pub mod conversation;
mod names;
pub mod terminal;
pub mod workspace;

use schemars::{JsonSchema, generate::SchemaSettings};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::envelope::{Code, Envelope};
use crate::op::Op;

pub use names::{Names, Touch, id};

/// One call's arguments, parsed and checked: the group whose Builder
/// handles it.
#[derive(Debug, Clone, PartialEq)]
pub enum OpArgs {
    /// Conversations, delegation, naming, questions and plans (C).
    Conversation(conversation::Args),
    /// The board, tabs and focus, review, Linear and the Concierge's ops
    /// (B).
    Workspace(workspace::Args),
    /// Terminals, the compute queue and redaction (A).
    Terminal(terminal::Args),
    /// The Concierge Bridge's operations (phase 13, ADR 0124 and ADR 0126).
    Bridge(bridge::Args),
}

/// Spellings an op's own name invites, rewritten to the canonical key
/// before the schema runs; the canonical key wins when both are sent
/// (Ensemblr 0.2's argument naming).
pub const ALIASES: &[(Op, &str, &str)] = &[
    (Op::SetName, "name", "title"),
    (Op::SetSummary, "name", "title"),
    (Op::SpawnChatTab, "name", "title"),
    (Op::StartConversation, "name", "title"),
    (Op::ExitPlanMode, "name", "title"),
    (Op::SetBranchName, "branchName", "name"),
    (Op::SetBranchName, "slug", "name"),
    (Op::GetWorkspaceDiff, "file", "filePath"),
    (Op::GetWorkspaceDiff, "path", "filePath"),
    (Op::GetDiffComments, "file", "filePath"),
    (Op::GetDiffComments, "path", "filePath"),
    (Op::OpenTab, "file", "filePath"),
    (Op::OpenTab, "path", "filePath"),
];

/// `args` for `op`, rewritten, parsed and checked. Missing or `null`
/// arguments are `{}`.
///
/// # Errors
///
/// `invalid-args`: not an object, a key the op doesn't take, a missing or
/// mistyped one, or a cross-field rule broken.
pub fn parse(op: Op, args: Value) -> Result<OpArgs, Envelope> {
    let map = match args {
        Value::Null => Map::new(),
        Value::Object(map) => map,
        _ => {
            return Err(Envelope::new(
                Code::InvalidArgs,
                "The arguments must be a JSON object.",
            ));
        }
    };
    let parsed = typed(op, Value::Object(rewrite(op, map))).map_err(|error| {
        Envelope::new(
            Code::InvalidArgs,
            format!("The arguments don't fit: {error}."),
        )
    })?;
    parsed.check()?;
    Ok(parsed)
}

/// `map` with `op`'s aliases moved to their canonical keys.
fn rewrite(op: Op, map: Map<String, Value>) -> Map<String, Value> {
    ALIASES.iter().filter(|(aliased, ..)| *aliased == op).fold(
        map,
        |mut map, (_, alias, canonical)| {
            if let Some(value) = map.remove(*alias) {
                map.entry(*canonical).or_insert(value);
            }
            map
        },
    )
}

fn from<T: DeserializeOwned>(value: Value) -> Result<T, serde_json::Error> {
    serde_json::from_value(value)
}

/// `T`'s schema as MCP's `inputSchema` takes it: inline, with no
/// `$schema`, title or top-level description.
fn schema_of<T: JsonSchema>() -> Value {
    let generator = SchemaSettings::draft2020_12()
        .with(|settings| {
            settings.inline_subschemas = true;
            settings.meta_schema = None;
        })
        .into_generator();
    let mut schema = generator.into_root_schema_for::<T>().to_value();
    if let Some(object) = schema.as_object_mut() {
        object.remove("title");
        object.remove("description");
    }
    schema
}

/// Maps each op to its group and struct, once, for [`typed`], [`schema`]
/// and [`OpArgs::op`].
macro_rules! ops {
    ($($op:ident: $module:ident => $group:ident),* $(,)?) => {
        fn typed(op: Op, value: Value) -> Result<OpArgs, serde_json::Error> {
            Ok(match op {
                $(Op::$op => OpArgs::$group($module::Args::$op(from(value)?)),)*
            })
        }

        /// `op`'s `inputSchema`.
        #[must_use]
        pub fn schema(op: Op) -> Value {
            let schema = match op {
                $(Op::$op => schema_of::<$module::$op>(),)*
            };
            if matches!(op, Op::KaneoListIssues | Op::KaneoGetIssue | Op::KaneoGetMetadata | Op::KaneoCreateComment | Op::KaneoCreateIssue | Op::KaneoUpdateIssue) {
                workspace::kaneo_schema(schema)
            } else {
                schema
            }
        }

        impl OpArgs {
            /// The op these are the arguments of.
            #[must_use]
            pub const fn op(&self) -> Op {
                match self {
                    $(Self::$group($module::Args::$op(_)) => Op::$op,)*
                }
            }
        }
    };
}

ops! {
    SpawnChatTab: conversation => Conversation,
    StartConversation: conversation => Conversation,
    SendFollowUp: conversation => Conversation,
    WaitForAgents: conversation => Conversation,
    NotifyOrchestrator: conversation => Conversation,
    MessageConcierge: conversation => Conversation,
    ListModels: conversation => Conversation,
    CloseTab: conversation => Conversation,
    StartTerminal: terminal => Terminal,
    ListRunScripts: terminal => Terminal,
    StopTerminal: terminal => Terminal,
    WriteTerminal: terminal => Terminal,
    ReadTerminalOutput: terminal => Terminal,
    RunQueued: terminal => Terminal,
    WaitForJob: terminal => Terminal,
    CancelJob: terminal => Terminal,
    OpenTab: workspace => Workspace,
    FocusTab: workspace => Workspace,
    FocusDockTab: workspace => Workspace,
    FocusPanel: workspace => Workspace,
    FocusWorkspace: workspace => Workspace,
    CreateWorkspace: workspace => Workspace,
    SetWorkspaceStatus: workspace => Workspace,
    MergePullRequest: workspace => Workspace,
    GetWorkspaceStatus: workspace => Workspace,
    ListProjects: workspace => Workspace,
    ListWorkspaces: workspace => Workspace,
    ListWorktrees: workspace => Workspace,
    MergeWorktree: workspace => Workspace,
    DiscardWorktree: workspace => Workspace,
    ListTabs: conversation => Conversation,
    ListTerminals: terminal => Terminal,
    SetName: conversation => Conversation,
    SetBranchName: conversation => Conversation,
    SetSummary: conversation => Conversation,
    GetConversationStatus: conversation => Conversation,
    GetLastMessage: conversation => Conversation,
    ReadConversation: conversation => Conversation,
    GetWorkspaceDiff: workspace => Workspace,
    GetDiffComments: workspace => Workspace,
    AddDiffComments: workspace => Workspace,
    ResolveDiffComments: workspace => Workspace,
    StartReview: conversation => Conversation,
    LinearListIssues: workspace => Workspace,
    LinearGetIssue: workspace => Workspace,
    LinearGetMetadata: workspace => Workspace,
    LinearCreateComment: workspace => Workspace,
    LinearCreateIssue: workspace => Workspace,
    LinearUpdateIssue: workspace => Workspace,
    KaneoListIssues: workspace => Workspace,
    KaneoGetIssue: workspace => Workspace,
    KaneoGetMetadata: workspace => Workspace,
    KaneoCreateComment: workspace => Workspace,
    KaneoCreateIssue: workspace => Workspace,
    KaneoUpdateIssue: workspace => Workspace,
    RecallMemory: workspace => Workspace,
    GetAppSettings: workspace => Workspace,
    UpdateAppSettings: workspace => Workspace,
    AskUserQuestion: conversation => Conversation,
    ExitPlanMode: conversation => Conversation,
    GetSessionBrief: conversation => Conversation,
    CheckPlanModeTool: workspace => Workspace,
    ReportToolInventory: conversation => Conversation,
    RedactText: terminal => Terminal,
    GetLinkedIssue: workspace => Workspace,
    MintConciergeToken: bridge => Bridge,
    ReleaseConciergeToken: bridge => Bridge,
    TakeConciergeMessages: bridge => Bridge,
    ApproveConciergeSettings: bridge => Bridge,
    RenewConciergeToken: bridge => Bridge,
    ExchangeUpdates: bridge => Bridge,
    ListConciergeProjects: bridge => Bridge,
}

impl OpArgs {
    /// The cross-field rules of the group's Builder.
    ///
    /// # Errors
    ///
    /// `invalid-args` naming the rule broken.
    pub fn check(&self) -> Result<(), Envelope> {
        match self {
            Self::Conversation(args) => args.check(),
            Self::Workspace(args) => args.check(),
            Self::Terminal(args) => args.check(),
            Self::Bridge(args) => args.check(),
        }
    }
}

/// The `invalid-args` envelope for a broken cross-field rule.
#[must_use]
pub fn invalid(error: impl Into<String>) -> Envelope {
    Envelope::new(Code::InvalidArgs, error)
}

/// Whether `path` is relative to the Workspace's root and stays inside it
/// as written: no root, no drive letter, no `..` segment (closes Ensemblr
/// 0.2 audit CO-04). Symlinks are the handler's to resolve.
///
/// # Errors
///
/// `invalid-args` saying so.
pub fn workspace_relative(path: &str) -> Result<(), Envelope> {
    let drive = path.as_bytes().get(1) == Some(&b':');
    let escapes = path.split(['/', '\\']).any(|segment| segment == "..");
    if path.is_empty() || path.starts_with(['/', '\\']) || drive || escapes {
        return Err(invalid(format!(
            "`{path}` must be a path relative to the Workspace's root, inside it."
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{OpArgs, conversation, parse, schema, workspace_relative};
    use crate::envelope::Code;
    use crate::op::Op;

    #[test]
    fn an_alias_is_rewritten_and_the_canonical_key_wins() {
        let parsed = parse(Op::SetName, json!({"name": "Parser"})).ok();
        assert_eq!(
            parsed,
            Some(OpArgs::Conversation(conversation::Args::SetName(
                conversation::SetName {
                    title: "Parser".to_owned()
                }
            )))
        );
        let both = parse(Op::SetName, json!({"name": "a", "title": "b"})).ok();
        assert_eq!(
            both,
            Some(OpArgs::Conversation(conversation::Args::SetName(
                conversation::SetName {
                    title: "b".to_owned()
                }
            )))
        );
    }

    #[test]
    fn an_unknown_key_names_the_keys_the_op_takes() {
        let refused = parse(Op::SetName, json!({"label": "x"})).err();
        let refused = refused.map(|envelope| (envelope.code, envelope.error));
        assert!(
            matches!(&refused, Some((Code::InvalidArgs, error)) if error.contains("title")),
            "{refused:?}"
        );
        assert!(parse(Op::ListModels, json!([])).is_err());
        assert!(parse(Op::ListModels, serde_json::Value::Null).is_ok());
    }

    #[test]
    fn every_schema_is_a_strict_object() {
        for op in Op::ALL {
            let schema = schema(op);
            assert_eq!(schema["type"], "object", "{op:?}");
            assert_eq!(schema["additionalProperties"], false, "{op:?}");
            assert!(schema.get("$defs").is_none(), "{op:?}");
        }
    }

    #[test]
    fn a_path_must_stay_inside_the_workspace() {
        for good in ["src/lib.rs", "a/b..c/d", ".context/x"] {
            assert!(workspace_relative(good).is_ok(), "{good}");
        }
        for bad in ["", "/etc/passwd", "\\x", "C:\\x", "a/../../b", ".."] {
            assert!(workspace_relative(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn parsed_arguments_know_their_op() {
        for op in Op::ALL {
            if let Ok(parsed) = parse(op, json!({})) {
                assert_eq!(parsed.op(), op);
            }
        }
    }
}
