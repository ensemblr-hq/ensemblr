//! The arguments of the conversation ops (Builder C): delegation, waits,
//! reports, naming, the record of a conversation, reviews, questions and
//! plans. Field names and required flags are frozen by the conformance
//! test; the doc comments are what the model reads, and [`Args::check`]'s
//! rules are C's.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::invalid;
use crate::envelope::Envelope;

/// `ensemblr_spawn_chat_tab`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SpawnChatTab {
    /// The new chat tab's title.
    pub title: Option<String>,
}

/// `StartConversation.worktree`'s word for cutting a new Child worktree.
pub const NEW_WORKTREE: &str = "new";

/// `ensemblr_start_conversation`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct StartConversation {
    /// What the new conversation is asked to do.
    pub prompt: String,
    /// Start it with AFK on (the Concierge and automation runs only).
    pub afk_mode: Option<bool>,
    /// An empty chat tab from `spawn_chat_tab` to start it in.
    pub chat_tab_id: Option<String>,
    /// The model id, from `list_models`; inherited when left out.
    pub model: Option<String>,
    /// Start a peer orchestrator rather than a sub-agent; needs `title`.
    pub peer: Option<bool>,
    /// Start it in Plan Mode (the Concierge and automation runs only).
    pub plan_mode: Option<bool>,
    /// A thinking level on the model's own ladder.
    pub thinking_level: Option<String>,
    /// The chat tab's title.
    pub title: Option<String>,
    /// Wait for its first report before answering.
    pub wait: Option<bool>,
    /// The Workspace to start it in (the Concierge and automation runs only).
    pub workspace_id: Option<String>,
    /// The worktree to start it in (ADR 0206): `"new"`, with
    /// `worktreeName`, cuts a Child worktree from the Workspace's HEAD; the
    /// id of a live child opens it there. Left out, it opens in your own
    /// worktree. Only an Orchestrator (depth 0) may pass it; a sub-agent
    /// that does is refused with `denied-scope`.
    pub worktree: Option<String>,
    /// The new Child worktree's name; with `worktree: "new"` only.
    pub worktree_name: Option<String>,
}

/// `ensemblr_send_follow_up`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SendFollowUp {
    /// The conversation to send it to.
    pub agent_session_id: String,
    /// The message.
    pub prompt: String,
    /// Wait for its report before answering.
    pub wait: Option<bool>,
}

/// When a wait ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WaitMode {
    /// When the first target settles.
    First,
    /// When every target has settled.
    All,
}

/// How much of each report a wait carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Reports {
    /// The whole last message.
    Full,
    /// Its start.
    Brief,
}

/// `ensemblr_wait_for_agents`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct WaitForAgents {
    /// The conversations to wait on; your own live sub-agents when left
    /// out.
    pub targets: Option<Vec<String>>,
    /// `first` (the default) or `all`.
    pub mode: Option<WaitMode>,
    /// `full` (the default) or `brief`.
    pub reports: Option<Reports>,
    /// How long to wait, at most 300000.
    pub timeout_ms: Option<u64>,
}

/// Why a sub-agent tells its orchestrator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotifyReason {
    /// It needs a decision to go on.
    NeedDecision,
    /// It can't go on.
    Blocked,
    /// Where it stands.
    Progress,
    /// It finished.
    Done,
}

/// `ensemblr_notify_orchestrator`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct NotifyOrchestrator {
    /// Why.
    pub reason: NotifyReason,
    /// What the orchestrator should read.
    pub message: String,
}

/// Why a Workspace agent writes to the Concierge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConciergeReason {
    /// It needs a decision to go on.
    NeedDecision,
    /// It can't go on.
    Blocked,
    /// The brief it was given is wrong.
    BriefWrong,
    /// Where it stands.
    Progress,
    /// It finished.
    Done,
}

/// `ensemblr_message_concierge`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MessageConcierge {
    /// Why.
    pub reason: ConciergeReason,
    /// The message, at most 4000 characters.
    #[schemars(length(max = 4000))]
    pub message: String,
}

/// `ensemblr_list_models`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListModels {}

/// `ensemblr_close_tab`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CloseTab {
    /// The chat tab to close.
    pub chat_tab_id: String,
}

/// `ensemblr_list_tabs`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ListTabs {
    /// Another Workspace's tabs; your own when left out.
    pub workspace_id: Option<String>,
}

/// `ensemblr_set_name`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SetName {
    /// Your chat tab's title.
    pub title: String,
}

/// `ensemblr_set_branch_name`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SetBranchName {
    /// A branch-style name, at most 120 characters. The Workspace's name
    /// uses the last segment written as words.
    #[schemars(length(max = 120))]
    pub name: String,
    /// The user asked for this name, so it replaces one already set.
    pub user_requested: Option<bool>,
    /// The Workspace to act in. The Concierge and an automation run, which
    /// have none of their own, name one; every other caller acts in its own
    /// and leaves it out.
    pub workspace_id: Option<String>,
}

/// `ensemblr_set_summary`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SetSummary {
    /// A short title, at most 80 characters.
    pub title: String,
    /// What was done, at most 4000 characters.
    pub summary: String,
}

/// `ensemblr_get_conversation_status`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct GetConversationStatus {
    /// The conversation; your own when left out.
    pub agent_session_id: Option<String>,
}

/// `ensemblr_get_last_message`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct GetLastMessage {
    /// The conversation.
    pub agent_session_id: String,
}

/// `ensemblr_read_conversation`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ReadConversation {
    /// The conversation.
    pub agent_session_id: String,
    /// Only how many entries it has; read this first.
    pub stat: Option<bool>,
    /// A page starting at this entry.
    pub from_ordinal: Option<u64>,
    /// This one entry, whole.
    pub ordinal: Option<u64>,
}

/// `ensemblr_start_review`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct StartReview {
    /// The review tab's title.
    pub title: Option<String>,
    /// The Workspace to act in. The Concierge and an automation run, which
    /// have none of their own, name one; every other caller acts in its own
    /// and leaves it out.
    pub workspace_id: Option<String>,
}

/// One option of a question.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct QuestionOption {
    /// What the user picks, distinct within the question, at most 80
    /// characters.
    #[schemars(length(min = 1, max = 80))]
    pub label: String,
    /// What picking it means.
    pub description: Option<String>,
}

/// One question.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Question {
    /// The question.
    pub question: String,
    /// A short header, at most 64 characters.
    pub header: Option<String>,
    /// Two to six options.
    #[schemars(length(min = 2, max = 6))]
    pub options: Vec<QuestionOption>,
    /// The user may pick more than one.
    pub multi_select: Option<bool>,
}

/// `ensemblr_ask_user_question`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct AskUserQuestion {
    /// One to four questions.
    #[schemars(length(min = 1, max = 4))]
    pub questions: Vec<Question>,
}

/// `ensemblr_exit_plan_mode`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ExitPlanMode {
    /// The plan's title, at most 80 characters.
    #[schemars(length(max = 80))]
    pub title: String,
    /// The whole plan, as Markdown, at most 60000 characters.
    #[schemars(length(max = 60000))]
    pub plan: String,
}

/// `getSessionBrief` (`/invoke` only).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetSessionBrief {}

/// `reportToolInventory` (`/invoke` only).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ReportToolInventory {
    /// Every tool the Session holds, by name.
    pub tools: Vec<String>,
}

/// The conversation ops' arguments, a variant per op, each its op's struct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Args {
    SpawnChatTab(SpawnChatTab),
    StartConversation(StartConversation),
    SendFollowUp(SendFollowUp),
    WaitForAgents(WaitForAgents),
    NotifyOrchestrator(NotifyOrchestrator),
    MessageConcierge(MessageConcierge),
    ListModels(ListModels),
    CloseTab(CloseTab),
    ListTabs(ListTabs),
    SetName(SetName),
    SetBranchName(SetBranchName),
    SetSummary(SetSummary),
    GetConversationStatus(GetConversationStatus),
    GetLastMessage(GetLastMessage),
    ReadConversation(ReadConversation),
    StartReview(StartReview),
    AskUserQuestion(AskUserQuestion),
    ExitPlanMode(ExitPlanMode),
    GetSessionBrief(GetSessionBrief),
    ReportToolInventory(ReportToolInventory),
}

/// The most questions one questionnaire asks.
pub const QUESTIONS_MAX: usize = 4;
/// The fewest options a question offers.
pub const OPTIONS_MIN: usize = 2;
/// The most options a question offers.
pub const OPTIONS_MAX: usize = 6;
/// The longest option label (Q14): a longer one is refused, since the
/// label is what the user picks and cutting it would change the choice.
pub const LABEL_MAX: usize = 80;
/// The longest question header (Q14): a longer one is trimmed, not
/// refused, since it only names the question's page.
pub const HEADER_MAX: usize = 64;
/// The labels the questionnaire keeps for its own rows, compared without
/// case.
pub const RESERVED_LABELS: [&str; 3] = ["other", "next", "type something"];
/// The longest message to the Concierge.
pub const CONCIERGE_MESSAGE_MAX: usize = 4_000;
/// The longest Workspace name `set_branch_name` takes.
pub const BRANCH_NAME_MAX: usize = 120;
/// The longest summary title; a longer one is truncated.
pub const SUMMARY_TITLE_MAX: usize = 80;
/// The longest summary; a longer one is truncated.
pub const SUMMARY_MAX: usize = 4_000;

impl Args {
    /// The rules the schema can't say: a peer needs a `title` and refuses
    /// `wait`, `afkMode` refuses `wait`, `planMode` and `afkMode` never
    /// both, text that must say something, the length limits that refuse
    /// rather than trim, and the questionnaire's counts, distinct and
    /// reserved labels.
    ///
    /// # Errors
    ///
    /// `invalid-args` naming the rule.
    pub fn check(&self) -> Result<(), Envelope> {
        match self {
            Self::StartConversation(args) => start(args),
            Self::SendFollowUp(args) => filled("prompt", &args.prompt),
            Self::WaitForAgents(args) => waited(args),
            Self::NotifyOrchestrator(args) => filled("message", &args.message),
            Self::MessageConcierge(args) => filled("message", &args.message).and(within(
                "message",
                &args.message,
                CONCIERGE_MESSAGE_MAX,
            )),
            Self::SetName(args) => filled("title", &args.title),
            Self::SetBranchName(args) => {
                filled("name", &args.name).and(within("name", &args.name, BRANCH_NAME_MAX))
            }
            Self::SetSummary(args) => {
                filled("title", &args.title).and(filled("summary", &args.summary))
            }
            Self::AskUserQuestion(args) => questionnaire(&args.questions),
            Self::ExitPlanMode(args) => planned(args),
            _ => Ok(()),
        }
    }
}

/// `invalid-args` unless `text` says something.
fn filled(field: &str, text: &str) -> Result<(), Envelope> {
    if text.trim().is_empty() {
        return Err(invalid(format!(
            "`{field}` is empty. Write what it should say."
        )));
    }
    Ok(())
}

/// `invalid-args` when `text` runs past `limit` characters.
fn within(field: &str, text: &str, limit: usize) -> Result<(), Envelope> {
    let length = text.chars().count();
    if length > limit {
        return Err(invalid(format!(
            "`{field}` is {length} characters, more than the {limit} it may hold. Shorten it."
        )));
    }
    Ok(())
}

fn start(args: &StartConversation) -> Result<(), Envelope> {
    filled("prompt", &args.prompt)?;
    let on = |flag: Option<bool>| flag == Some(true);
    if on(args.peer) && args.title.is_none() {
        return Err(invalid(
            "A peer conversation needs a `title`, so the two orchestrators' tabs can be told \
             apart. Pass one.",
        ));
    }
    if on(args.peer) && on(args.wait) {
        return Err(invalid(
            "A peer is an orchestrator of its own, not a sub-agent to wait on. Leave out `wait`.",
        ));
    }
    if on(args.afk_mode) && on(args.wait) {
        return Err(invalid(
            "An AFK conversation runs far longer than a wait lasts. Leave out `wait` and check \
             on it later.",
        ));
    }
    if on(args.plan_mode) && on(args.afk_mode) {
        return Err(invalid(
            "A conversation can't start in Plan Mode and AFK at once. Pass one of them.",
        ));
    }
    Ok(())
}

fn waited(args: &WaitForAgents) -> Result<(), Envelope> {
    if args.targets.as_ref().is_some_and(Vec::is_empty) {
        return Err(invalid(
            "`targets` is empty. Name the conversations to wait on, or leave it out to wait on \
             your own sub-agents.",
        ));
    }
    Ok(())
}

fn planned(args: &ExitPlanMode) -> Result<(), Envelope> {
    filled("title", &args.title)?;
    within("title", &args.title, ensemblr_core::plan::TITLE_MAX)?;
    filled("plan", &args.plan)?;
    within("plan", &args.plan, ensemblr_core::plan::PLAN_MAX)
}

/// The questionnaire's rules (Q14): one to four distinct questions, two to
/// six options each, labels filled, at most [`LABEL_MAX`] characters,
/// distinct within their question and none of [`RESERVED_LABELS`].
fn questionnaire(questions: &[Question]) -> Result<(), Envelope> {
    if questions.is_empty() || questions.len() > QUESTIONS_MAX {
        return Err(invalid(format!(
            "Ask one to {QUESTIONS_MAX} questions at once, not {}. Split or merge them.",
            questions.len()
        )));
    }
    let mut asked = Vec::with_capacity(questions.len());
    for question in questions {
        filled("question", &question.question)?;
        let key = folded(&question.question);
        if asked.contains(&key) {
            return Err(invalid(format!(
                "\"{}\" is asked twice. Ask each question once.",
                question.question.trim()
            )));
        }
        asked.push(key);
        options(question)?;
    }
    Ok(())
}

fn options(question: &Question) -> Result<(), Envelope> {
    let count = question.options.len();
    if !(OPTIONS_MIN..=OPTIONS_MAX).contains(&count) {
        return Err(invalid(format!(
            "\"{}\" offers {count} options; offer {OPTIONS_MIN} to {OPTIONS_MAX}.",
            question.question.trim()
        )));
    }
    let mut labels = Vec::with_capacity(count);
    for option in &question.options {
        filled("label", &option.label)?;
        within("label", &option.label, LABEL_MAX)?;
        let key = folded(&option.label);
        if RESERVED_LABELS.contains(&key.as_str()) {
            return Err(invalid(format!(
                "\"{}\" is a label the questionnaire keeps for its own row. Word the option \
                 differently.",
                option.label.trim()
            )));
        }
        if labels.contains(&key) {
            return Err(invalid(format!(
                "\"{}\" is offered twice in one question. Give each option its own label.",
                option.label.trim()
            )));
        }
        labels.push(key);
    }
    Ok(())
}

/// `text` as two labels or questions are compared: trimmed, without case.
fn folded(text: &str) -> String {
    text.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::args::parse;
    use crate::envelope::Code;
    use crate::op::Op;

    fn refused(op: Op, args: Value) -> Option<String> {
        parse(op, args)
            .err()
            .filter(|envelope| envelope.code == Code::InvalidArgs)
            .map(|envelope| envelope.error)
    }

    fn asked(options: &[&str]) -> Value {
        let options: Vec<Value> = options
            .iter()
            .map(|label| json!({"label": label}))
            .collect();
        json!({"questions": [{"question": "Which parser?", "options": options}]})
    }

    #[test]
    fn a_questionnaire_counts_its_questions_and_options() {
        assert!(parse(Op::AskUserQuestion, asked(&["pest", "nom"])).is_ok());
        assert!(refused(Op::AskUserQuestion, json!({"questions": []})).is_some());
        assert!(refused(Op::AskUserQuestion, asked(&["pest"])).is_some());
        assert!(
            refused(
                Op::AskUserQuestion,
                asked(&["a", "b", "c", "d", "e", "f", "g"])
            )
            .is_some()
        );
        let five: Vec<Value> = (0..5)
            .map(|n| json!({"question": format!("Q{n}?"), "options": [{"label": "a"}, {"label": "b"}]}))
            .collect();
        assert!(refused(Op::AskUserQuestion, json!({"questions": five})).is_some());
    }

    #[test]
    fn labels_are_distinct_unreserved_and_never_cut() {
        let twice = refused(Op::AskUserQuestion, asked(&["pest", " PEST "]));
        assert!(twice.is_some_and(|error| error.contains("twice")));
        for reserved in ["Other", "next", "Type something"] {
            let error = refused(Op::AskUserQuestion, asked(&["pest", reserved]));
            assert!(
                error.is_some_and(|error| error.contains("keeps")),
                "{reserved}"
            );
        }
        let long = "x".repeat(81);
        assert!(refused(Op::AskUserQuestion, asked(&["pest", &long])).is_some());
        assert!(parse(Op::AskUserQuestion, asked(&["pest", &"x".repeat(80)])).is_ok());
        assert!(refused(Op::AskUserQuestion, asked(&["pest", "  "])).is_some());
        let same = json!({"questions": [
            {"question": "Which?", "options": [{"label": "a"}, {"label": "b"}]},
            {"question": "which? ", "options": [{"label": "a"}, {"label": "b"}]},
        ]});
        assert!(refused(Op::AskUserQuestion, same).is_some());
    }

    #[test]
    fn a_spawn_refuses_what_its_flags_cant_combine() {
        let start = |extra: Value| {
            let mut args = json!({"prompt": "Read the parser."});
            if let (Some(args), Some(extra)) = (args.as_object_mut(), extra.as_object()) {
                args.extend(extra.clone());
            }
            refused(Op::StartConversation, args)
        };
        assert_eq!(start(json!({})), None);
        assert!(start(json!({"peer": true})).is_some());
        assert_eq!(start(json!({"peer": true, "title": "Docs"})), None);
        assert!(start(json!({"peer": true, "title": "Docs", "wait": true})).is_some());
        assert!(start(json!({"afkMode": true, "wait": true})).is_some());
        assert!(start(json!({"afkMode": true, "planMode": true})).is_some());
        assert!(refused(Op::StartConversation, json!({"prompt": " "})).is_some());
        assert!(refused(Op::WaitForAgents, json!({"targets": []})).is_some());
    }

    #[test]
    fn limits_that_refuse_say_by_how_much() {
        let long = "x".repeat(4_001);
        let error = refused(
            Op::MessageConcierge,
            json!({"reason": "done", "message": long}),
        );
        assert!(error.is_some_and(|error| error.contains("4001") && error.contains("4000")));
        assert!(refused(Op::SetBranchName, json!({"name": "x".repeat(121)})).is_some());
        assert!(
            refused(
                Op::ExitPlanMode,
                json!({"title": "x".repeat(81), "plan": "p"})
            )
            .is_some()
        );
        assert!(
            parse(
                Op::SetSummary,
                json!({"title": "x".repeat(200), "summary": "s"})
            )
            .is_ok()
        );
    }

    #[test]
    fn the_schema_advertises_the_counts() {
        let schema = crate::args::schema(Op::AskUserQuestion);
        assert_eq!(schema["properties"]["questions"]["maxItems"], 4);
        let options = &schema["properties"]["questions"]["items"]["properties"]["options"];
        assert_eq!(options["minItems"], 2);
        assert_eq!(options["items"]["properties"]["label"]["maxLength"], 80);
    }
}
