//! Bringing things forward in the app (rows 18–22): each op is a broadcast
//! on the control subscription to every connected app (phase 12 Q17),
//! since what a window shows is the app's (ADR 0105). With no app
//! connected the op still succeeds and says nothing was shown; `open_tab`
//! still spends its budget.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_control::args::terminal::ScriptKind;
use ensemblr_control::args::workspace::{
    Args, FocusDockTab, FocusPanel, FocusTab, FocusWorkspace, OpenTab, Panel, TabVariant,
};
use ensemblr_control::envelope::Code;
use ensemblr_control::{Envelope, Origin, Reply};
use ensemblr_core::control::Lineage;
use ensemblr_core::terminal::{TerminalId, TerminalKind};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{
    FocusTarget, OpenView, Request, Response, TerminalRequest, TerminalResponse,
};
use serde_json::{Value, json};

use crate::control::dispatch::scope::target;
use crate::control::feed;
use crate::shared::Shared;

/// Routes the focus ops; `None` for any other.
pub(super) async fn route(shared: &Arc<Shared>, origin: &Origin, args: &Args) -> Option<Reply> {
    Some(match args {
        Args::OpenTab(args) => open_tab(shared, origin, args),
        Args::FocusTab(args) => focus_tab(shared, origin, args).await,
        Args::FocusDockTab(args) => focus_dock_tab(shared, origin, args).await,
        Args::FocusPanel(args) => focus_panel(shared, origin, args),
        Args::FocusWorkspace(args) => focus_workspace(shared, origin, args),
        _ => return None,
    })
}

/// What a broadcast tells the agent when no app was there to show it.
const NOT_SHOWN: &str = "No Ensemblr window is open, so nothing was brought forward. Carry \
     on; the user sees it when they open the app.";

/// What a broadcast answers: whether an app was there to show it.
fn shown(delivered: bool) -> Value {
    if delivered {
        json!({"focused": true})
    } else {
        json!({"focused": false, "note": NOT_SHOWN})
    }
}

/// `open_tab`: a file, a diff or a review comment, as a view tab.
pub(super) fn open_tab(shared: &Arc<Shared>, origin: &Origin, args: &OpenTab) -> Reply {
    let workspace = target(shared, origin, None)?;
    let path = args.file_path.as_deref().map(PathBuf::from);
    if let Some(path) = &path {
        inside(shared, workspace, path)?;
    }
    let (view, title) = match (args.variant, path) {
        (TabVariant::File, Some(path)) => (
            OpenView::File {
                turn: args.turn_id.clone(),
                path: path.clone(),
            },
            basename(&path),
        ),
        (TabVariant::Diff, Some(path)) => (
            OpenView::Diff {
                pr: args.pr_number,
                path: path.clone(),
            },
            basename(&path),
        ),
        (TabVariant::Comment, path) => (
            OpenView::Comment {
                body: args.comment_body.clone().unwrap_or_default(),
                path,
            },
            "Comment".to_owned(),
        ),
        // The arguments' check asks a file or diff tab for its path.
        (TabVariant::File | TabVariant::Diff, None) => {
            return Err(Envelope::new(
                Code::InvalidArgs,
                "A `file` or `diff` tab needs the `filePath` to open.",
            ));
        }
    };
    let delivered = feed::focus(shared, workspace, FocusTarget::OpenView { view });
    // A view tab is the app's (ADR 0105): the id names this request.
    let id = uuid::Uuid::now_v7().to_string();
    let answer = json!({"chatTabId": id, "title": title});
    Ok(if delivered {
        answer
    } else {
        super::with(answer, "note", NOT_SHOWN)
    })
}

/// `path`, relative to `workspace`'s worktree, resolves inside it: a link
/// that leads out is refused (Ensemblr 0.2 audit CO-04). A path that
/// isn't there yet (a deleted file's diff) is held to its words, which the
/// arguments' check already did.
fn inside(shared: &Shared, workspace: WorkspaceId, path: &Path) -> Result<(), Envelope> {
    let Ok(worktree) = crate::workspaces::live_worktree(shared, workspace) else {
        return Err(Envelope::new(
            Code::NotFound,
            "The workspace has no worktree on this machine.",
        ));
    };
    let (Ok(root), Ok(resolved)) = (worktree.canonicalize(), worktree.join(path).canonicalize())
    else {
        return Ok(());
    };
    if resolved.starts_with(&root) {
        Ok(())
    } else {
        Err(Envelope::new(
            Code::InvalidArgs,
            format!(
                "`{}` leads outside the workspace. Name a file inside it.",
                path.display()
            ),
        ))
    }
}

fn basename(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// `focus_tab`: one of the caller's Workspace's chat tabs. A closed
/// sub-agent of the caller's own tree opens again first
/// (`reopened: true`); any other closed tab stays closed.
pub(super) async fn focus_tab(shared: &Arc<Shared>, origin: &Origin, args: &FocusTab) -> Reply {
    let workspace = target(shared, origin, None)?;
    let missing = || {
        Envelope::new(
            Code::NotFound,
            format!(
                "No chat tab has the id `{}`. List them with `{}`.",
                args.chat_tab_id,
                origin.spelling.tool("list_tabs")
            ),
        )
    };
    let session: SessionId = args.chat_tab_id.parse().map_err(|_| missing())?;
    let found = shared
        .state
        .records()
        .workspaces
        .values()
        .find_map(|entry| {
            entry
                .workspace
                .sessions
                .get(&session)
                .map(|record| (entry.workspace.id, record.closed, record.lineage))
        });
    match found {
        None => Err(missing()),
        Some((owner, ..)) if owner != workspace => Err(Envelope::new(
            Code::DeniedScope,
            "That chat tab is another workspace's; you can bring forward only your own.",
        )),
        Some((_, true, lineage)) if below(origin, &lineage) => {
            reopen(shared, session).await?;
            let delivered = feed::focus(shared, workspace, FocusTarget::Tab { session });
            Ok(super::with(shown(delivered), "reopened", true))
        }
        Some((_, true, _)) => Ok(json!({
            "focused": false,
            "note": "That chat tab is closed, and it stays closed: you can open again only a \
                     sub-agent of your own tree. The user can reopen any tab from the Closed \
                     tabs list.",
        })),
        Some((_, false, _)) => Ok(shown(feed::focus(
            shared,
            workspace,
            FocusTarget::Tab { session },
        ))),
    }
}

/// Whether a Session of `lineage` is a sub-agent in the caller's own tree:
/// its child, or below it as their tree's root.
fn below(origin: &Origin, lineage: &Lineage) -> bool {
    origin.session().is_some_and(|caller| {
        lineage.depth > 0 && (lineage.parent == Some(caller) || lineage.root == Some(caller))
    })
}

/// Opens `session`'s closed tab again, last among its Workspace's. A tab
/// closed mid-turn still runs that turn and stops after it, so it opens
/// only once it has stopped.
async fn reopen(shared: &Arc<Shared>, session: SessionId) -> Result<(), Envelope> {
    if shared.sessions.commands(session).is_some() {
        return Err(Envelope::new(
            Code::Conflict,
            "That chat tab was closed while its agent worked, and the agent stops once its turn \
             ends. Bring it forward again after that.",
        ));
    }
    crate::sessions::handle(shared, Request::ReopenSession { session })
        .await
        .map_err(|failure| super::failed("Opening the tab again", &failure))?;
    Ok(())
}

/// `focus_dock_tab`: a terminal, by id or as the setup or run script.
pub(super) async fn focus_dock_tab(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &FocusDockTab,
) -> Reply {
    let workspace = target(shared, origin, args.workspace_id.as_deref())?;
    let terminals = terminals(shared, workspace).await?;
    let found = match (&args.terminal_id, args.kind) {
        (Some(id), _) => {
            let id: Option<TerminalId> = id.parse().ok();
            match terminals.iter().find(|terminal| Some(terminal.0) == id) {
                Some(found) => Some(found.0),
                None if foreign(shared, origin, id).await => {
                    return Err(Envelope::new(
                        Code::DeniedScope,
                        "That terminal is another workspace's; name one of this workspace's.",
                    ));
                }
                None => None,
            }
        }
        (None, Some(kind)) => terminals
            .iter()
            .find(|terminal| {
                matches!(
                    (&terminal.1, kind),
                    (TerminalKind::Setup, ScriptKind::Setup)
                        | (TerminalKind::Run { .. }, ScriptKind::Run)
                )
            })
            .map(|terminal| terminal.0),
        (None, None) => None,
    };
    let Some(terminal) = found else {
        return Err(Envelope::new(
            Code::NotFound,
            format!(
                "The workspace has no such terminal. List them with `{}`.",
                origin.spelling.tool("list_terminals")
            ),
        ));
    };
    Ok(shown(feed::focus(
        shared,
        workspace,
        FocusTarget::DockTab { terminal },
    )))
}

/// `workspace`'s terminals: their ids and kinds.
async fn terminals(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<Vec<(TerminalId, TerminalKind)>, Envelope> {
    match crate::terminals::handle(shared, TerminalRequest::List { workspace }).await {
        Ok(Response::Terminal(TerminalResponse::List { terminals })) => Ok(terminals
            .into_iter()
            .map(|info| (info.id, info.kind))
            .collect()),
        Ok(_) | Err(_) => Err(Envelope::new(
            Code::Internal,
            "Ensemblr couldn't list the workspace's terminals. Retry once.",
        )),
    }
}

/// Whether `id` is a terminal of a Workspace other than the caller's.
async fn foreign(shared: &Arc<Shared>, origin: &Origin, id: Option<TerminalId>) -> bool {
    let Some(id) = id else {
        return false;
    };
    let others: Vec<WorkspaceId> = shared
        .state
        .records()
        .workspaces
        .keys()
        .copied()
        .filter(|workspace| Some(*workspace) != origin.workspace)
        .collect();
    for workspace in others {
        if terminals(shared, workspace)
            .await
            .is_ok_and(|terminals| terminals.iter().any(|terminal| terminal.0 == id))
        {
            return true;
        }
    }
    false
}

/// `focus_panel`: the agents, files, changes or checks.
pub(super) fn focus_panel(shared: &Arc<Shared>, origin: &Origin, args: &FocusPanel) -> Reply {
    let workspace = target(shared, origin, args.workspace_id.as_deref())?;
    let panel = match args.panel {
        Panel::Agents => ensemblr_protocol::FocusPanel::Agents,
        Panel::Files => ensemblr_protocol::FocusPanel::Files,
        Panel::Changes => ensemblr_protocol::FocusPanel::Changes,
        Panel::Checks => ensemblr_protocol::FocusPanel::Checks,
    };
    Ok(shown(feed::focus(
        shared,
        workspace,
        FocusTarget::Panel { panel },
    )))
}

/// `focus_workspace` (the Concierge's): a Workspace itself.
pub(super) fn focus_workspace(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &FocusWorkspace,
) -> Reply {
    let workspace = target(shared, origin, Some(&args.workspace_id))?;
    Ok(shown(feed::focus(
        shared,
        workspace,
        FocusTarget::Workspace,
    )))
}
