//! [`Client`]'s terminal requests (phase 9): start and stop a Workspace's
//! terminals, act on one, read its text, and follow the one on screen.

use std::fmt;

use ensemblr_core::terminal::{CellPx, Frame, GridSize, Palette, Secret, TerminalId};
use ensemblr_core::{WorkspaceId, WorktreeId};
use ensemblr_protocol::{
    Request, Response, StartTerminal, TerminalInfo, TerminalOp, TerminalRequest, TerminalResponse,
    Update,
};

use crate::client::Client;
use crate::error::ClientError;
use crate::subscription::Live;
use ensemblr_socket::Step;

impl Client {
    /// Starts a terminal in a live Workspace: a Shell, the setup script or
    /// a run script.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: a
    /// script of that kind runs already (`conflict`, naming it), the run
    /// script is unknown or not offered here.
    pub async fn start_terminal(
        &self,
        workspace: WorkspaceId,
        start: StartTerminal,
    ) -> Result<TerminalInfo, ClientError> {
        self.start_terminal_in(workspace, None, start).await
    }

    /// [`Client::start_terminal`] in the Child worktree `worktree` names
    /// (`None`: the root worktree): a Shell, a command or the setup script
    /// that runs in that child's folder.
    ///
    /// # Errors
    ///
    /// As [`Client::start_terminal`], and `worktree_not_found` for a child
    /// that isn't live.
    pub async fn start_terminal_in(
        &self,
        workspace: WorkspaceId,
        worktree: Option<WorktreeId>,
        start: StartTerminal,
    ) -> Result<TerminalInfo, ClientError> {
        match self
            .terminal(TerminalRequest::Start {
                workspace,
                start,
                worktree,
            })
            .await?
        {
            TerminalResponse::Started { info } => Ok(info),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Stops a terminal; with `close`, its tab goes too.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn stop_terminal(
        &self,
        terminal: TerminalId,
        close: bool,
    ) -> Result<(), ClientError> {
        self.done(Request::Terminal(TerminalRequest::Stop { terminal, close }))
            .await
    }

    /// A Workspace's terminals, in the dock's order.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_terminals(
        &self,
        workspace: WorkspaceId,
    ) -> Result<Vec<TerminalInfo>, ClientError> {
        match self.terminal(TerminalRequest::List { workspace }).await? {
            TerminalResponse::List { terminals } => Ok(terminals),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Acts on a terminal: input, a resize, scrolling, the wheel or the
    /// selection. [`Self::copy_terminal`] and
    /// [`Self::answer_terminal_prompt`] take the two ops that answer.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: input
    /// to a script, to an ended process, a busy one, or a paste too large.
    pub async fn terminal_op(
        &self,
        terminal: TerminalId,
        op: TerminalOp,
    ) -> Result<(), ClientError> {
        self.done(Request::Terminal(TerminalRequest::Op { terminal, op }))
            .await
    }

    /// The selected text; `None` when nothing is selected.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn copy_terminal(&self, terminal: TerminalId) -> Result<Option<String>, ClientError> {
        let op = TerminalOp::Copy;
        match self.terminal(TerminalRequest::Op { terminal, op }).await? {
            TerminalResponse::Copied { text } => Ok(text),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Answers the password prompt a script waits at: `false` when the
    /// prompt closed first, and nothing was sent.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn answer_terminal_prompt(
        &self,
        terminal: TerminalId,
        value: Secret,
    ) -> Result<bool, ClientError> {
        let op = TerminalOp::AnswerPrompt { value };
        match self.terminal(TerminalRequest::Op { terminal, op }).await? {
            TerminalResponse::Answered { answered } => Ok(answered),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The last `lines` lines of a terminal as text, with SGR when `ansi`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn read_terminal(
        &self,
        terminal: TerminalId,
        ansi: bool,
        lines: u32,
    ) -> Result<String, ClientError> {
        let request = TerminalRequest::Read {
            terminal,
            ansi,
            lines,
        };
        match self.terminal(request).await? {
            TerminalResponse::Text { text } => Ok(text),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Follows a terminal on screen at `size`: a full frame first, then the
    /// changed rows, at most one frame per display frame. Show it only
    /// while it is on screen; dropping the subscription ends it.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_terminal(
        &self,
        terminal: TerminalId,
        size: GridSize,
        cell: CellPx,
        palette: Option<Palette>,
    ) -> Result<TerminalSubscription, ClientError> {
        let view = View {
            size,
            cell,
            palette,
        };
        let (live, first) = self.open_terminal_subscription(terminal, view).await?;
        Ok(TerminalSubscription {
            client: self.clone(),
            terminal,
            view,
            live,
            first,
        })
    }

    /// Opens a terminal subscription on the current connection.
    async fn open_terminal_subscription(
        &self,
        terminal: TerminalId,
        view: View,
    ) -> Result<(Live, Box<Frame>), ClientError> {
        let request = Request::Terminal(TerminalRequest::Subscribe {
            terminal,
            size: view.size,
            cell: view.cell,
            palette: view.palette,
        });
        self.open_subscription(request, |response| match response {
            Response::Terminal(TerminalResponse::Subscribed { frame }) => Some(frame),
            _ => None,
        })
        .await
    }

    /// The answer to a terminal request.
    async fn terminal(&self, request: TerminalRequest) -> Result<TerminalResponse, ClientError> {
        match self.request(Request::Terminal(request)).await? {
            Response::Terminal(answer) => Ok(answer),
            _ => Err(ClientError::Unexpected),
        }
    }
}

/// What a subscription asks the daemon for again after a reconnect.
#[derive(Debug, Clone, Copy)]
struct View {
    size: GridSize,
    cell: CellPx,
    palette: Option<Palette>,
}

/// What a [`TerminalSubscription`] reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalEvent {
    /// The rows that changed since the last frame.
    Frame(Box<Frame>),
    /// The connection dropped. The next call to
    /// [`TerminalSubscription::next`] subscribes again.
    Disconnected,
    /// The subscription is back after a dropped connection, starting from
    /// a full frame.
    Resubscribed(Box<Frame>),
}

/// Follows one terminal on screen. Dropping it ends the subscription.
pub struct TerminalSubscription {
    client: Client,
    terminal: TerminalId,
    view: View,
    live: Live,
    first: Box<Frame>,
}

impl fmt::Debug for TerminalSubscription {
    /// Writes subscription identity and route presence to `f`, returning its format result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TerminalSubscription")
            .field("terminal", &self.terminal)
            .field("connected", &self.live.connected())
            .finish_non_exhaustive()
    }
}

impl TerminalSubscription {
    /// The terminal.
    #[must_use]
    pub const fn terminal(&self) -> TerminalId {
        self.terminal
    }

    /// The full frame the subscription started with.
    #[must_use]
    pub fn first(&self) -> &Frame {
        &self.first
    }

    /// Remembers the size and palette the client shows it at now, which a
    /// resubscription asks for. The resize itself is
    /// [`TerminalOp::Resize`]; the palette goes with the next
    /// resubscription.
    pub const fn remember(&mut self, size: GridSize, cell: CellPx, palette: Option<Palette>) {
        self.view = View {
            size,
            cell,
            palette,
        };
    }

    /// The next frame, reconnecting after a dropped connection with a full
    /// one. Cancel safe.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] that waiting won't fix: the terminal is gone, or
    /// the daemon now speaks another protocol version.
    pub async fn next(&mut self) -> Result<TerminalEvent, ClientError> {
        let client = &self.client;
        let (terminal, view) = (self.terminal, self.view);
        loop {
            let update = match self
                .live
                .follow(
                    &mut self.first,
                    || client.open_terminal_subscription(terminal, view),
                    ClientError::is_transient,
                )
                .await?
            {
                Step::Update(update) => update,
                Step::Disconnected => return Ok(TerminalEvent::Disconnected),
                Step::Resubscribed(state) => {
                    return Ok(TerminalEvent::Resubscribed(state));
                }
            };
            if let Update::TerminalFrame { frame } = update {
                return Ok(TerminalEvent::Frame(frame));
            }
        }
    }
}
