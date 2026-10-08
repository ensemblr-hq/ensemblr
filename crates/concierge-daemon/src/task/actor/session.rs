//! Starting and stopping the Task's `claude`.

use std::mem;

use concierge_claude::{
    Backend, CliBackend, CliSession, Exit, PermissionMode, Session, SessionStart, SpawnSettings,
    StartError,
};
use concierge_core::WorkingDirectory;
use concierge_protocol::{TaskStatus, TurnOutcome};
use tokio::sync::oneshot;

use super::{Actor, Slot, describe};
use crate::task::record;

impl Actor {
    /// Starts `claude` in the background; [`Actor::started`] takes it from
    /// there.
    pub(super) fn start_session(&mut self) {
        let Some(backend) = self.shared.backend.clone() else {
            self.start_failed(
                "Couldn't find Claude Code. Install it, then restart the Concierge daemon."
                    .to_owned(),
            );
            return;
        };
        let settings = match self.spawn_settings() {
            Ok(settings) => settings,
            Err(message) => {
                self.start_failed(message);
                return;
            }
        };
        let session = self.task.claude_session();
        let (start, fallback) = if self.resume {
            (SessionStart::Resume(session), SessionStart::New(session))
        } else {
            (SessionStart::New(session), SessionStart::Resume(session))
        };
        let (sender, receiver) = oneshot::channel();
        tokio::spawn(async move {
            let started = start_claude(&backend, &settings, start, fallback).await;
            // If the actor stopped waiting, dropping the session ends it.
            let _gone = sender.send(started);
        });
        self.session = Slot::Starting(receiver);
    }

    pub(super) fn spawn_settings(&self) -> Result<SpawnSettings, String> {
        let directory = match self.task.working_directory() {
            WorkingDirectory::Home => self.shared.home.clone(),
            WorkingDirectory::Scratch | WorkingDirectory::Project(_) => {
                return Err(
                    "This Task needs a Scratch or a Project directory, which this daemon \
                     doesn't make yet."
                        .to_owned(),
                );
            }
        };
        Ok(SpawnSettings {
            // The daemon decides every permission request by the Approval
            // mode, so `claude` asks about everything the user's own rules
            // don't settle, whatever mode their settings pick.
            permission_mode: Some(PermissionMode::Default),
            ..SpawnSettings::new(directory)
        })
    }

    pub(super) async fn started(&mut self, started: Result<CliSession, String>) {
        match started {
            Ok(session) => {
                tracing::info!(task = %self.task.id(), "claude started");
                self.session = Slot::Running(Box::new(session));
                for text in mem::take(&mut self.queued) {
                    self.write_message(&text).await;
                }
                if !self.turn.running && self.prompts.is_empty() {
                    self.set_status(TaskStatus::Idle);
                }
            }
            Err(message) => {
                self.session = Slot::Stopped;
                self.start_failed(message);
            }
        }
    }

    pub(super) fn start_failed(&mut self, message: String) {
        tracing::warn!(task = %self.task.id(), %message, "claude couldn't start");
        self.queued.clear();
        if self.turn.running {
            self.finish_turn(TurnOutcome::Failed {
                message: message.clone(),
            });
        }
        self.set_status(TaskStatus::Failed { message });
    }

    pub(super) async fn write_message(&mut self, text: &str) {
        let Slot::Running(session) = &mut self.session else {
            return;
        };
        match session.send_user_message(text).await {
            Ok(()) => self.resume = true,
            // The process is gone; its exit arrives as the end of its
            // events and fails the Task there.
            Err(error) => {
                tracing::warn!(task = %self.task.id(), error = %describe(&error), "couldn't send a message to claude");
            }
        }
    }

    /// `claude` ended without being asked to.
    pub(super) async fn exited(&mut self) {
        let session = match mem::replace(&mut self.session, Slot::Stopped) {
            Slot::Running(session) => *session,
            other => {
                self.session = other;
                return;
            }
        };
        let message = match session.stop().await {
            Ok(exit) => describe_exit(&exit),
            Err(error) => format!("Claude stopped unexpectedly: {}", describe(&error)),
        };
        tracing::warn!(task = %self.task.id(), %message, "claude exited");
        self.withdraw_prompts();
        if self.turn.running {
            self.finish_turn(TurnOutcome::Failed {
                message: message.clone(),
            });
        }
        self.set_status(TaskStatus::Failed { message });
    }

    /// Stops `claude` because the Task was archived or the daemon stops.
    pub(super) async fn stop_session(&mut self) {
        match mem::replace(&mut self.session, Slot::Stopped) {
            Slot::Running(session) => {
                if let Err(error) = (*session).stop().await {
                    tracing::warn!(task = %self.task.id(), error = %describe(&error), "couldn't stop claude cleanly");
                }
            }
            // Dropping the receiver ends the session once it starts.
            Slot::Starting(_) | Slot::Stopped => {}
        }
        self.queued.clear();
        self.withdraw_prompts();
        if self.turn.running {
            self.finish_turn(TurnOutcome::Interrupted);
        }
    }
}

/// Starts `claude` as `start`, and as `fallback` if that exits straight
/// away: a session the daemon thought was new can already exist, and one
/// it thought existed can be gone, for example when `claude` died before
/// it wrote anything down.
async fn start_claude(
    backend: &CliBackend,
    settings: &SpawnSettings,
    start: SessionStart,
    fallback: SessionStart,
) -> Result<CliSession, String> {
    match backend.start(settings, start).await {
        Ok(session) => Ok(session),
        Err(error @ StartError::Exited { .. }) => {
            tracing::info!(error = %describe(&error), ?fallback, "claude exited while starting; trying the other way");
            backend
                .start(settings, fallback)
                .await
                .map_err(|error| describe(&error))
        }
        Err(error) => Err(describe(&error)),
    }
}

fn describe_exit(exit: &Exit) -> String {
    let how = exit.code.map_or_else(
        || "Claude was stopped by a signal".to_owned(),
        |code| format!("Claude exited with code {code}"),
    );
    match exit.stderr.trim().lines().last() {
        Some(line) => format!("{how}: {}", record::sanitize(line)),
        None => format!("{how}."),
    }
}
