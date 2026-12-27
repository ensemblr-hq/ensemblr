//! REST response shapes; organization is Kaneo's workspace on the wire.
/// `CurrentUser` response fields from the pinned public REST contract.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    pub name: String,
    pub email: String,
    pub image: Option<String>,
    pub role: Option<String>,
    pub managed_profile_fields: Vec<String>,
}
/// `Workspace` response fields from the pinned public REST contract.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Organization {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub logo: Option<String>,
    pub description: Option<String>,
    pub created_at: String,
    pub role: Option<String>,
}
/// `Project` response fields from the pinned public REST contract.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KaneoProject {
    pub include_subtasks: Option<bool>,
    pub id: String,
    pub workspace_id: String,
    pub background_version: Option<String>,
    pub slug: String,
    pub icon: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub created_at: String,
    pub is_public: Option<bool>,
    pub archived_at: Option<String>,
    pub position: f64,
    pub last_task_number: f64,
}
/// `Column` response fields from the pinned public REST contract.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub slug: String,
    pub position: f64,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub is_final: bool,
    pub created_at: String,
    pub updated_at: String,
}
/// `Task` response fields from the pinned public REST contract.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub project_id: String,
    pub position: Option<f64>,
    pub number: Option<f64>,
    pub user_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub description_deferred: Option<bool>,
    pub status: String,
    pub priority: String,
    pub start_date: Option<String>,
    pub due_date: Option<String>,
    pub recurrence: Option<serde_json::Value>,
    pub created_at: String,
    pub custom_fields: Option<Vec<serde_json::Value>>,
}
/// `BoardTask` response fields from the pinned public REST contract.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardTask {
    pub id: String,
    pub title: String,
    pub number: Option<f64>,
    pub description: Option<String>,
    pub description_deferred: Option<bool>,
    pub status: String,
    pub priority: String,
    pub start_date: Option<String>,
    pub due_date: Option<String>,
    pub recurrence: serde_json::Value,
    pub position: Option<f64>,
    pub created_at: String,
    pub user_id: Option<String>,
    pub assignee_name: Option<String>,
    pub assignee_id: Option<String>,
    pub assignee_image: Option<String>,
    pub project_id: String,
    pub is_subtask: Option<bool>,
    pub subtask_counts: serde_json::Value,
    pub labels: Vec<TaskLabel>,
    pub external_links: Vec<TaskExternalLink>,
}
/// `TaskLabel` response fields from the pinned public REST contract.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskLabel {
    pub id: String,
    pub name: String,
    pub color: String,
}
/// `TaskExternalLink` response fields from the pinned public REST contract.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskExternalLink {
    pub id: String,
    pub task_id: String,
    pub integration_id: Option<String>,
    pub resource_type: String,
    pub external_id: String,
    pub url: String,
    pub title: Option<String>,
    pub metadata: Option<serde_json::Value>,
    pub created_at: String,
    pub updated_at: String,
}
/// `BoardResponse` response fields from the pinned public REST contract.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardPage {
    pub data: Board,
    pub pagination: BoardPagination,
}
/// `Board` response fields from the pinned public REST contract.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub icon: Option<String>,
    pub description: Option<String>,
    pub description_deferred: Option<bool>,
    pub is_public: Option<bool>,
    pub include_subtasks: Option<bool>,
    pub workspace_id: String,
    pub background_version: Option<String>,
    pub columns: Vec<BoardColumn>,
    pub archived_tasks: Vec<BoardTask>,
    pub planned_tasks: Vec<BoardTask>,
}
/// `BoardColumn` response fields from the pinned public REST contract.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardColumn {
    pub id: String,
    pub page_key: Option<String>,
    pub column_id: Option<String>,
    pub slug: String,
    pub name: String,
    pub icon: Option<String>,
    pub is_final: bool,
    pub position: Option<f64>,
    pub tasks: Vec<BoardTask>,
}
/// `BoardPagination` response fields from the pinned public REST contract.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardPagination {
    pub total: f64,
    pub page: f64,
    pub page_size: f64,
    pub total_pages: f64,
    pub related_page: f64,
    pub related_page_size: f64,
    pub related_total_pages: f64,
    pub related_revision: Option<String>,
    pub revision: Option<String>,
}
/// `Comment` response fields from the pinned public REST contract.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Comment {
    pub id: String,
    pub task_id: String,
    pub user_id: String,
    pub content: String,
    pub created_at: String,
    pub updated_at: String,
    pub user: CommentAuthor,
}
/// `CommentAuthor` response fields from the pinned public REST contract.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentAuthor {
    pub name: String,
    pub image: Option<String>,
}
/// `TaskRelationWithTasks` response fields; a `subtask` relation's source is
/// the parent and its target the child.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskRelation {
    pub id: String,
    pub source_task_id: String,
    pub target_task_id: String,
    pub relation_type: String,
    pub created_at: String,
    pub source_task: Option<RelatedTask>,
}
/// `RelatedTask` response fields an identifier is made of.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelatedTask {
    pub id: String,
    pub number: Option<f64>,
    pub project_id: String,
}
/// `Label` response fields from the pinned public REST contract.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Label {
    pub id: String,
    pub name: String,
    pub color: String,
    pub created_at: String,
    pub updated_at: String,
    pub deletion_started_at: Option<String>,
    pub task_id: Option<String>,
    pub workspace_id: Option<String>,
}
/// `WorkspaceMember` response fields from the pinned public REST contract.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub id: String,
    pub name: String,
    pub email: String,
    pub image: Option<String>,
    pub role: String,
}
