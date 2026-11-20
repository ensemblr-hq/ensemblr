//! A Project's Memory and Concierge Skills (ADR 0090).

use concierge_core::{AccountChoice, ProjectId};
use concierge_protocol::{ProjectMemory, Request, Response, SkillsList};

use super::Client;
use crate::error::ClientError;

impl Client {
    /// What the file `name` of `project`'s Memory holds.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the file isn't there.
    pub async fn read_memory_file(
        &self,
        project: ProjectId,
        name: impl Into<String>,
    ) -> Result<String, ClientError> {
        let name = name.into();
        match self
            .request(Request::ReadMemoryFile { project, name })
            .await?
        {
            Response::MemoryText { text } => Ok(text),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Writes the file `name` of `project`'s Memory, making it if it isn't
    /// there, and returns the Memory as it is now.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because `name` isn't a Markdown file's.
    pub async fn write_memory_file(
        &self,
        project: ProjectId,
        name: impl Into<String>,
        text: impl Into<String>,
    ) -> Result<ProjectMemory, ClientError> {
        let (name, text) = (name.into(), text.into());
        match self
            .request(Request::WriteMemoryFile {
                project,
                name,
                text,
            })
            .await?
        {
            Response::Memory { memory } => Ok(memory),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Deletes the file `name` of `project`'s Memory, and the index lines
    /// that link to it, and returns the Memory as it is now.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the file isn't there.
    pub async fn delete_memory_file(
        &self,
        project: ProjectId,
        name: impl Into<String>,
    ) -> Result<ProjectMemory, ClientError> {
        let name = name.into();
        match self
            .request(Request::DeleteMemoryFile { project, name })
            .await?
        {
            Response::Memory { memory } => Ok(memory),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Concierge Skills and each installed Harness's own.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn skills(&self) -> Result<SkillsList, ClientError> {
        skills(self.request(Request::ListSkills).await?)
    }

    /// The whole `SKILL.md` of the Concierge Skill `name`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because there is no such Skill.
    pub async fn read_skill(&self, name: impl Into<String>) -> Result<String, ClientError> {
        let name = name.into();
        match self.request(Request::ReadSkill { name }).await? {
            Response::SkillText { text } => Ok(text),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Keeps the Concierge Skill `text` is, under the `name:` its front
    /// matter gives, replacing `previous` when that names another one.
    /// `previous` is the Skill's own name to save it again; `None` makes a
    /// new one.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because `text` has no `description:`, or `previous` is
    /// `None` and a Skill is already called so.
    pub async fn save_skill(
        &self,
        previous: Option<String>,
        text: impl Into<String>,
    ) -> Result<SkillsList, ClientError> {
        self.save_skill_in(previous, text, None).await
    }

    /// Keeps a Skill like [`Client::save_skill`]; a new one goes in
    /// `account`, or the Default Account with `None` (ADR 0097).
    ///
    /// # Errors
    ///
    /// As [`Client::save_skill`], and an Account the Machine isn't signed
    /// in to.
    pub async fn save_skill_in(
        &self,
        previous: Option<String>,
        text: impl Into<String>,
        account: Option<AccountChoice>,
    ) -> Result<SkillsList, ClientError> {
        let text = text.into();
        skills(
            self.request(Request::SaveSkill {
                previous,
                text,
                account,
            })
            .await?,
        )
    }

    /// Turns the Concierge Skill `name` on or off for new Tasks.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because there is no such Skill.
    pub async fn set_skill_enabled(
        &self,
        name: impl Into<String>,
        enabled: bool,
    ) -> Result<SkillsList, ClientError> {
        let name = name.into();
        skills(
            self.request(Request::SetSkillEnabled { name, enabled })
                .await?,
        )
    }

    /// Deletes the Concierge Skill `name` on every Machine.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because there is no such Skill.
    pub async fn delete_skill(&self, name: impl Into<String>) -> Result<SkillsList, ClientError> {
        let name = name.into();
        skills(self.request(Request::DeleteSkill { name }).await?)
    }
}

/// The Skills in `response`.
fn skills(response: Response) -> Result<SkillsList, ClientError> {
    match response {
        Response::Skills { skills } => Ok(skills),
        _ => Err(ClientError::Unexpected),
    }
}
