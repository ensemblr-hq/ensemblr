//! concierge-core keeps every public name it had before ensemblr-base took
//! some of them: this only compiles while each one resolves through it.
#![expect(unused_imports, reason = "resolving the names is the test")]

use concierge_core::{
    Access, AccessLevel, AccessLevelChange, AccountChoice, AccountId, Action, ActionKind,
    ApprovalMode, AskReason, Automation, AutomationId, BlankName, BlankPrompt, CODEX_APP_PREFIX,
    ConnectorAddress, ConnectorChange, ConnectorChoices, ConnectorKind, ConnectorName,
    ConnectorOrigin, ConnectorSetting, DEFAULT_CONNECTOR_SETTING, Decision, EmailAddress, Folder,
    FolderMode, Grant, GrantNeedsHigherAccess, Grants, Harness, HostAdvice, HostPattern,
    Instructions, InvalidConnectorName, InvalidEmailAddress, InvalidHostPattern,
    InvalidMemoryFileName, InvalidModel, InvalidSchedule, InvalidSignInCode, InvalidSkill,
    InvalidSkillName, InvalidSlug, InvalidWebhookSecret, LeftOut, MAX_CONNECTOR_NAME,
    MAX_LINK_LENGTH, MAX_MEMORY_FILE_NAME, MAX_MODEL_LENGTH, MAX_SHARED_FILES, MAX_SHARED_LINKS,
    MAX_SHARED_TEXT, MAX_SKILL_DESCRIPTION, MAX_SKILL_NAME, MAX_SKILL_TEXT, MAX_TITLE_LENGTH,
    MEMORY_INDEX, Machine, MachineId, MemoryFileName, Model, NEW_AUTOMATION_ACCESS_LEVEL, Name,
    NoRunMachines, NotARunMachine, Opening, Output, OutputChange, ParseIdError, ParsedSchedule,
    Project, ProjectId, Reach, RelativePath, Restart, Run, RunCause, RunId, RunIds, RunMachines,
    RunOutcome, SCHEME, SHARED_SERVICES, Schedule, Scratch, SessionId, Share, ShareArgumentError,
    SignInCode, Skill, SkillName, Slug, Task, TaskDefinition, TaskId, TaskKind, ThinkingLevel,
    Trigger, TriggerKind, WORK_FOLDER, WebhookSecret, WorkingDirectory, WrongProject,
    front_matter_value, index_without, is_work_file, is_work_folder,
};

#[test]
fn the_names_ensemblr_base_took_are_the_same_items_through_concierge_core() {
    let level: concierge_core::AccessLevel = ensemblr_base::AccessLevel::Sandboxed;
    assert_eq!(level, concierge_core::AccessLevel::Sandboxed);
}

#[test]
fn the_shared_constants_keep_their_values_through_concierge_core() {
    assert_eq!(concierge_core::Instructions::FILE_NAME, "CLAUDE.md");
    assert_eq!(concierge_core::CODEX_APP_PREFIX, "Codex ");
}
