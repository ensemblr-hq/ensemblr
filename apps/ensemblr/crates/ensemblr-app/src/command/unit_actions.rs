//! Phase 7's commands that carry no data, each with the action it
//! dispatches: [`super::action`] reads them here.

use gpui::Action;

use super::{
    About, ArchiveWorkspace, CardMenu, ChangeBaseBranch, CloseWindow, CommandId, CopyBranchName,
    CreateWorkspaceFrom, DeleteWorkspace, Dismiss, HideApp, HideOthers, JumpToNeedsYou,
    LockWorkspace, Minimize, MoveCardDown, MoveCardLeft, MoveCardRight, MoveCardUp,
    MoveWorkspaceDown, MoveWorkspaceUp, NewWorkspace, NextRegion, NextWorkspace, OpenAtLogin,
    OpenProject, OpenWorkspace, PinWorkspace, PreviousRegion, PreviousWorkspace, Quit,
    RenameWorkspace, RestoreWorkspace, Retry, SearchWorkspaces, SelectDown, SelectLeft,
    SelectRight, SelectUp, ShowAll, ShowBoard, ShowHistory, ShowMainWindow, ShowShortcuts,
    StopAllAndQuit, ToggleDock, ToggleRightPanel, ToggleSidebar, Zoom,
};

/// Builds one unit action.
pub(super) type Build = fn() -> Box<dyn Action>;

/// Each command's unit action, built when asked for. A test holds that
/// every command but the two data ones is here.
pub(super) const UNIT_ACTIONS: [(CommandId, Build); 48] = [
    (CommandId::NewWorkspace, || Box::new(NewWorkspace)),
    (CommandId::CreateWorkspaceFrom, || {
        Box::new(CreateWorkspaceFrom)
    }),
    (CommandId::OpenProject, || Box::new(OpenProject)),
    (CommandId::ShowBoard, || Box::new(ShowBoard)),
    (CommandId::ShowHistory, || Box::new(ShowHistory)),
    (CommandId::JumpToNeedsYou, || Box::new(JumpToNeedsYou)),
    (CommandId::NextWorkspace, || Box::new(NextWorkspace)),
    (CommandId::PreviousWorkspace, || Box::new(PreviousWorkspace)),
    (CommandId::MoveWorkspaceDown, || Box::new(MoveWorkspaceDown)),
    (CommandId::MoveWorkspaceUp, || Box::new(MoveWorkspaceUp)),
    (CommandId::ToggleSidebar, || Box::new(ToggleSidebar)),
    (CommandId::ToggleRightPanel, || Box::new(ToggleRightPanel)),
    (CommandId::ToggleDock, || Box::new(ToggleDock)),
    (CommandId::SearchWorkspaces, || Box::new(SearchWorkspaces)),
    (CommandId::PinWorkspace, || Box::new(PinWorkspace)),
    (CommandId::RenameWorkspace, || Box::new(RenameWorkspace)),
    (CommandId::ChangeBaseBranch, || Box::new(ChangeBaseBranch)),
    (CommandId::ArchiveWorkspace, || Box::new(ArchiveWorkspace)),
    (CommandId::RestoreWorkspace, || Box::new(RestoreWorkspace)),
    (CommandId::DeleteWorkspace, || Box::new(DeleteWorkspace)),
    (CommandId::LockWorkspace, || Box::new(LockWorkspace)),
    (CommandId::CopyBranchName, || Box::new(CopyBranchName)),
    (CommandId::OpenWorkspace, || Box::new(OpenWorkspace)),
    (CommandId::SelectLeft, || Box::new(SelectLeft)),
    (CommandId::SelectRight, || Box::new(SelectRight)),
    (CommandId::SelectUp, || Box::new(SelectUp)),
    (CommandId::SelectDown, || Box::new(SelectDown)),
    (CommandId::MoveCardLeft, || Box::new(MoveCardLeft)),
    (CommandId::MoveCardRight, || Box::new(MoveCardRight)),
    (CommandId::MoveCardUp, || Box::new(MoveCardUp)),
    (CommandId::MoveCardDown, || Box::new(MoveCardDown)),
    (CommandId::CardMenu, || Box::new(CardMenu)),
    (CommandId::NextRegion, || Box::new(NextRegion)),
    (CommandId::PreviousRegion, || Box::new(PreviousRegion)),
    (CommandId::Dismiss, || Box::new(Dismiss)),
    (CommandId::ShowMainWindow, || Box::new(ShowMainWindow)),
    (CommandId::OpenAtLogin, || Box::new(OpenAtLogin)),
    (CommandId::About, || Box::new(About)),
    (CommandId::HideApp, || Box::new(HideApp)),
    (CommandId::HideOthers, || Box::new(HideOthers)),
    (CommandId::ShowAll, || Box::new(ShowAll)),
    (CommandId::Quit, || Box::new(Quit)),
    (CommandId::StopAllAndQuit, || Box::new(StopAllAndQuit)),
    (CommandId::CloseWindow, || Box::new(CloseWindow)),
    (CommandId::Minimize, || Box::new(Minimize)),
    (CommandId::Zoom, || Box::new(Zoom)),
    (CommandId::ShowShortcuts, || Box::new(ShowShortcuts)),
    (CommandId::Retry, || Box::new(Retry)),
];
