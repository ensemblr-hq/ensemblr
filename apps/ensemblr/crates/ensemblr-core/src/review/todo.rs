//! A Workspace's todos: the Checks tab's "Your todos" (Builder B).

use serde::{Deserialize, Serialize};

use super::TodoId;

/// The longest todo, in characters.
pub const TODO_MAX: usize = 500;

/// One todo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Todo {
    /// Its id.
    pub id: TodoId,
    /// What it says.
    pub text: String,
    /// Whether it is done.
    pub done: bool,
}
