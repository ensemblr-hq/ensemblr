//! The Task's settings on [`TaskModel`]: the model and thinking level it
//! runs on, its Access level, Approval mode and Grants, and the Folders it
//! reaches. Each change goes to the daemon, which reports the Task again
//! with it; what it refuses shows under the history.

use ensemblr_lang::Msg;
use std::fmt;
use std::path::PathBuf;

use concierge_client::{ClientError, FolderTarget};
use concierge_core::{
    AccessLevel, AccountChoice, ApprovalMode, FolderMode, Grant, Harness, ThinkingLevel,
};
use gpui::Context;

use super::TaskModel;
use crate::model::approval::{NeverAskQuestion, ask_before};
use crate::model::folder_mode::switch_failure;
use crate::model::grants::widens_approval;
use crate::state::app::{NOT_CONNECTED, failed};
use crate::state::folder_chooser::choose_folder;
use crate::words::{msg, tr, tr_with};

const MODEL_FAILED: Msg = msg("app-couldnt-change-the-model");
const LEVEL_FAILED: Msg = msg("app-couldnt-change-the-thinking-level");
const HARNESS_FAILED: Msg = msg("app-couldnt-change-the-agent-for-this-task");
const ACCOUNT_FAILED: Msg = msg("app-couldnt-change-where-this-task-syncs");

/// A step of a change that failed, and why: the error reads "`step`: why",
/// so the message names the call that failed rather than the first one.
struct Failed(Msg, ClientError);

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", failed(&self.0, &self.1))
    }
}

impl TaskModel {
    /// Changes the Task's Approval mode, unless the pick asks first: Never
    /// ask returns its question, and nothing changes until the user says
    /// yes and the view calls [`Self::set_approval_mode`].
    pub(crate) fn pick_approval_mode(
        &mut self,
        approval_mode: ApprovalMode,
        cx: &mut Context<'_, Self>,
    ) -> Option<NeverAskQuestion> {
        // Before the Task's info arrives its mode is unknown, so it is
        // taken as Ask and a pick of Never ask still asks first.
        let current = self
            .info
            .as_ref()
            .map_or(ApprovalMode::Ask, |info| info.approval_mode);
        let question = ask_before(current, approval_mode);
        if question.is_none() {
            self.set_approval_mode(approval_mode, cx);
        }
        question
    }

    /// Changes the Task's Approval mode.
    pub(crate) fn set_approval_mode(
        &mut self,
        approval_mode: ApprovalMode,
        cx: &mut Context<'_, Self>,
    ) {
        let current = self.info.as_ref().map(|info| info.approval_mode);
        if current == Some(approval_mode) {
            return;
        }
        let widens = current.is_some_and(|current| widens_approval(current, approval_mode));
        if self.refuse_held_back(widens && self.held_back(cx), cx) {
            return;
        }
        let task = self.id;
        self.request(
            cx,
            move |client| async move { client.set_approval_mode(task, approval_mode).await },
            |_, _, _| {},
        );
    }

    /// Moves the Task to `harness`, then onto its `model` at `level`, from
    /// the model picker while the Task has had no message (ADR 0088, 0144).
    /// `level` is `None` to keep what the move gave it, `Some(None)` to
    /// follow the Harness's default (ADR 0094).
    #[expect(
        clippy::option_option,
        reason = "keep, follow and pin are the three answers, as picked_level gives them"
    )]
    pub(crate) fn move_to(
        &mut self,
        harness: Harness,
        model: Option<String>,
        level: Option<Option<ThinkingLevel>>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.changing_harness || self.changing_model {
            return;
        }
        self.changing_harness = true;
        self.changing_model = true;
        let task = self.id;
        self.request_with(
            cx,
            None,
            move |client| async move {
                client
                    .set_harness(task, harness)
                    .await
                    .map_err(|error| Failed(HARNESS_FAILED, error))?;
                client
                    .set_model(task, model)
                    .await
                    .map_err(|error| Failed(MODEL_FAILED, error))?;
                if let Some(level) = level {
                    client
                        .set_thinking_level(task, level)
                        .await
                        .map_err(|error| Failed(LEVEL_FAILED, error))?;
                }
                Ok::<(), Failed>(())
            },
            |this, _, _| {
                this.changing_harness = false;
                this.changing_model = false;
            },
        );
    }

    /// Picks the Account the Task's first message takes it to (ADR 0097).
    /// The daemon reports the Task again with it; after the first message,
    /// or in a Project, it refuses, and the refusal shows under the history.
    pub(crate) fn set_account(&mut self, account: AccountChoice, cx: &mut Context<'_, Self>) {
        let there = self
            .info
            .as_ref()
            .is_some_and(|info| info.account == account);
        if there || self.changing_account {
            return;
        }
        self.changing_account = true;
        let task = self.id;
        self.request_failing_with(
            cx,
            ACCOUNT_FAILED,
            move |client| async move { client.set_account(task, account).await },
            |this, _, _| this.changing_account = false,
        );
    }

    /// Picks the model the Task runs on from its next turn: `None` for
    /// Claude Code's default. The daemon reports the Task again with it.
    pub(crate) fn set_model(&mut self, model: Option<String>, cx: &mut Context<'_, Self>) {
        let current = self.info.as_ref().and_then(|info| info.model.clone());
        if self.changing_model || current == model {
            return;
        }
        self.changing_model = true;
        let task = self.id;
        self.request_failing_with(
            cx,
            MODEL_FAILED,
            move |client| async move { client.set_model(task, model).await },
            |this, _, _| this.changing_model = false,
        );
    }

    /// Picks the model and the thinking level the Task runs at together,
    /// from the model picker's submenu: `None` for Claude Code's default
    /// in either. The model goes first, so the level applies to it. What
    /// the daemon refuses shows under the history.
    pub(crate) fn set_model_and_level(
        &mut self,
        model: Option<String>,
        level: Option<ThinkingLevel>,
        cx: &mut Context<'_, Self>,
    ) {
        let current_model = self.info.as_ref().and_then(|info| info.model.clone());
        let current_level = self.info.as_ref().and_then(|info| info.thinking_level);
        let model = (current_model != model).then_some(model);
        let level = (current_level != level).then_some(level);
        if self.changing_model || (model.is_none() && level.is_none()) {
            return;
        }
        self.changing_model = true;
        let task = self.id;
        self.request_with(
            cx,
            None,
            move |client| async move {
                if let Some(model) = model {
                    client
                        .set_model(task, model)
                        .await
                        .map_err(|error| Failed(MODEL_FAILED, error))?;
                }
                if let Some(level) = level {
                    client
                        .set_thinking_level(task, level)
                        .await
                        .map_err(|error| Failed(LEVEL_FAILED, error))?;
                }
                Ok::<(), Failed>(())
            },
            |this, _, _| this.changing_model = false,
        );
    }

    /// Changes the Task's Access level to `access`; `cx` sends the request. A
    /// lower level stops the agent at once, switches off the Grants it doesn't
    /// permit and says so in the history. A higher one lets a turn at work
    /// finish first. A level the daemon can't provide here is refused, and the
    /// refusal shows under the history.
    pub(crate) fn set_access_level(&mut self, access: AccessLevel, cx: &mut Context<'_, Self>) {
        let current = self.info.as_ref().map(|info| info.access);
        if self.changing_access.is_some() || current == Some(access) {
            return;
        }
        let widens = current.is_some_and(|current| access > current);
        if self.refuse_held_back(widens && self.held_back(cx), cx) {
            return;
        }
        self.changing_access = Some(access);
        let task = self.id;
        self.request_failing_with(
            cx,
            tr_with(
                "app-couldnt-change-access",
                &[("access", ensemblr_ui::labels::access_level(access).into())],
            ),
            move |client| async move { client.set_access_level(task, access).await },
            |this, _, _| this.changing_access = None,
        );
    }

    /// Switches `grant` on or off for the Task. A Grant below its Access
    /// level's floor, or one this machine can't provide, is refused by the
    /// daemon, and the refusal shows under the history.
    pub(crate) fn set_grant(&mut self, grant: Grant, enabled: bool, cx: &mut Context<'_, Self>) {
        let held = self
            .info
            .as_ref()
            .is_some_and(|info| info.grants.contains(&grant));
        if held == enabled
            || self.refuse_held_back(enabled && self.held_back(cx), cx)
            || !self.switching.insert(grant)
        {
            return;
        }
        let task = self.id;
        self.request_failing_with(
            cx,
            if enabled {
                tr_with(
                    "app-couldnt-switch-grant-on",
                    &[("grant", ensemblr_ui::labels::grant(grant).into())],
                )
            } else {
                tr_with(
                    "app-couldnt-switch-grant-off",
                    &[("grant", ensemblr_ui::labels::grant(grant).into())],
                )
            },
            move |client| async move { client.set_grant(task, grant, enabled).await },
            move |this, _, _| {
                this.switching.remove(&grant);
            },
        );
    }

    /// Asks for a Folder, then attaches it to the Task as `mode` says. Not
    /// while a Computer use session runs: a Folder widens what the Task
    /// reaches.
    pub(crate) fn attach_folder(&mut self, mode: FolderMode, cx: &mut Context<'_, Self>) {
        if self.refuse_choosing(cx) {
            return;
        }
        self.choose_and_attach(mode, cx);
    }

    /// Opens the Folder chooser and sends the Folder it returns, to be
    /// attached as `mode` says.
    pub(super) fn choose_and_attach(&mut self, mode: FolderMode, cx: &mut Context<'_, Self>) {
        self.choose_then(cx, move |this, folder, cx| {
            let task = this.id;
            this.request_failing_with(
                cx,
                tr("app-couldnt-attach-the-folder"),
                move |client| async move { client.attach_folder_as(task, folder, mode).await },
                |_, _, _| {},
            );
        });
    }

    /// Refuses to ask for a Folder while a Computer use session runs or
    /// with no daemon to send it to. Returns whether it refused, having
    /// said why.
    pub(super) fn refuse_choosing(&mut self, cx: &mut Context<'_, Self>) -> bool {
        if self.refuse_held_back(self.held_back(cx), cx) {
            return true;
        }
        let offline = self.app.read(cx).client().is_none();
        if offline {
            self.error = Some(NOT_CONNECTED.to_string());
            cx.notify();
        }
        offline
    }

    /// Opens the Folder chooser and hands the directory it returns to
    /// `then`. A Computer use session may have started while the chooser was
    /// open, and then the directory is refused.
    pub(super) fn choose_then(
        &mut self,
        cx: &mut Context<'_, Self>,
        then: impl FnOnce(&mut Self, PathBuf, &mut Context<'_, Self>) + 'static,
    ) {
        self.error = None;
        let chosen = choose_folder(cx);
        cx.spawn(async move |this, cx| {
            let chosen = chosen.await;
            let _gone = this.update(cx, |this, cx| match chosen {
                Ok(Some(_)) if this.refuse_held_back(this.held_back(cx), cx) => {}
                Ok(Some(folder)) => then(this, folder, cx),
                Ok(None) => {}
                Err(error) => {
                    this.error = Some(error);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Takes `folder` away from the Task. The Task view follows the daemon,
    /// which reports the Task again without it. A Folder already being
    /// detached is left alone.
    pub(crate) fn detach_folder(&mut self, folder: PathBuf, cx: &mut Context<'_, Self>) {
        if !self.detaching.insert(folder.clone()) {
            return;
        }
        let task = self.id;
        let detached = folder.clone();
        self.request_failing_with(
            cx,
            tr("app-couldnt-detach-the-folder"),
            move |client| async move { client.detach_folder(task, folder).await },
            move |this, _, _| {
                this.detaching.remove(&detached);
            },
        );
    }

    /// Makes `folder`, one of the Task's own or its Project's, read only or
    /// read and write for the Task. The Task view follows the daemon, which
    /// reports the Task again with it; Read only takes effect at once, Read
    /// and write when the turn at work ends (ADR 0083). Not to Read and
    /// write while a Computer use session runs: that widens what the Task
    /// can do.
    pub(crate) fn set_folder_mode(
        &mut self,
        folder: PathBuf,
        mode: FolderMode,
        cx: &mut Context<'_, Self>,
    ) {
        if self.refuse_held_back(!mode.is_read_only() && self.held_back(cx), cx) {
            return;
        }
        let target = FolderTarget::Task { id: self.id };
        self.request_failing_with(
            cx,
            switch_failure(mode),
            move |client| async move { client.set_folder_mode(target, folder, mode).await },
            |_, _, _| {},
        );
    }
}
