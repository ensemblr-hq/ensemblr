//! Reading `settings.toml`: every key on its own, one diagnostic per key
//! that is skipped, in the file's order.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde::de::value::{Error as NotAnIcon, StrDeserializer};
use toml_edit::{DocumentMut, Item, Table};

use super::{
    GitSettings, Infisical, Parsed, Prompts, RepoSettings, RunIcon, RunMode, RunScript, Scripts,
};
use crate::automation::AutomationName;
use crate::automation::declaration::Automation;
use crate::automation::interval::Span;
use crate::diagnostics::{
    self, Diagnostic, DiagnosticCode, Node, Notes, ValueKind, child, is_uri, is_variable_name,
};
use crate::forge::ForgeSetting;

/// Top-level keys that must be strings and that nothing reads.
pub const EXECUTABLE_PATHS: [&str; 8] = [
    "amp_executable_path",
    "claude_executable_path",
    "codex_executable_path",
    "copilot_executable_path",
    "gemini_executable_path",
    "opencode_executable_path",
    "open_code_executable_path",
    "pi_executable_path",
];

/// The settings `text` holds.
pub(super) fn parse(text: &str) -> Parsed {
    match text.parse::<DocumentMut>() {
        Ok(document) => {
            let mut reader = Reader::default();
            let settings = reader.root(document.as_table());
            Parsed {
                settings,
                diagnostics: reader.notes.0,
            }
        }
        Err(error) => {
            let (line, column) = location(text, error.span().map_or(0, |span| span.start));
            Parsed {
                settings: RepoSettings::default(),
                diagnostics: vec![Diagnostic::error(
                    "$",
                    DiagnosticCode::Unparseable { line, column },
                )],
            }
        }
    }
}

/// The line and column, both from 1, of byte `offset` of `text`.
pub(super) fn location(text: &str, offset: usize) -> (u32, u32) {
    let before: String = text
        .char_indices()
        .take_while(|(index, _)| *index < offset)
        .map(|(_, c)| c)
        .collect();
    let line = before.matches('\n').count() + 1;
    let column = before
        .rsplit('\n')
        .next()
        .map_or(0, |last| last.chars().count())
        + 1;
    (diagnostics::position(line), diagnostics::position(column))
}

/// The key-value pairs of a table, borrowed from the document.
type Entries<'a> = Vec<(&'a str, &'a Item)>;

impl Node for Item {
    fn text(&self) -> Option<&str> {
        self.as_str()
    }

    fn flag(&self) -> Option<bool> {
        self.as_bool()
    }

    fn texts(&self) -> Option<Vec<Option<&str>>> {
        self.as_array()
            .map(|array| array.iter().map(toml_edit::Value::as_str).collect())
    }
}

/// Reads the keys one at a time, noting each one it skips.
#[derive(Debug, Default)]
struct Reader {
    notes: Notes,
}

impl Reader {
    /// Reads the top-level `root` table into settings, noting what it skips.
    fn root(&mut self, root: &Table) -> RepoSettings {
        let mut settings = RepoSettings::default();
        for (key, item) in root {
            let path = child("$", key);
            match key {
                "file_include_globs" => {
                    settings.file_include_globs = self.notes.strings(&path, item);
                }
                "environment_variables" => {
                    settings.environment_variables = self.variables(&path, item);
                }
                "enterprise_data_privacy" => {
                    self.notes.boolean(&path, item);
                }
                "spotlight_testing" => {
                    self.table(&path, item);
                }
                key if EXECUTABLE_PATHS.contains(&key) => {
                    self.notes.string(&path, item);
                }
                "automations" => settings.automations = self.automations(&path, item),
                "git" => settings.git = self.git(&path, item),
                "infisical" => settings.infisical = self.infisical(&path, item),
                "kaneo" => settings.kaneo_projects = self.kaneo(&path, item).unwrap_or_default(),
                "linear" => settings.linear_teams = self.linear(&path, item),
                "prompts" => settings.prompts = self.prompts(&path, item),
                "scripts" => settings.scripts = self.scripts(&path, item),
                _ => self.notes.unknown(&path),
            }
        }
        settings
    }

    /// `[environment_variables]`: valid names with string values.
    fn variables(&mut self, path: &str, item: &Item) -> Option<BTreeMap<String, String>> {
        let entries = self.table(path, item)?;
        Some(
            entries
                .into_iter()
                .filter_map(|(name, item)| {
                    let path = child(path, name);
                    if !is_variable_name(name) {
                        self.notes.warn(&path, DiagnosticCode::InvalidValue);
                        return None;
                    }
                    self.notes
                        .string(&path, item)
                        .map(|value| (name.to_owned(), value))
                })
                .collect(),
        )
    }

    fn git(&mut self, path: &str, item: &Item) -> GitSettings {
        let mut git = GitSettings::default();
        for (key, item) in self.table(path, item).into_iter().flatten() {
            let path = child(path, key);
            match key {
                "branch_from" => git.branch_from = self.notes.string(&path, item),
                "branch_prefix" | "branchPrefix" => {
                    let prefix = self.notes.string(&path, item);
                    git.branch_prefix = git.branch_prefix.take().or(prefix);
                }
                "remote_origin" => git.remote_origin = self.notes.string(&path, item),
                "delete_local_branch_on_archive" => {
                    git.delete_local_branch_on_archive = self.notes.boolean(&path, item);
                }
                "archive_after_merge" => git.archive_after_merge = self.notes.boolean(&path, item),
                "update_base_after_merge" => {
                    git.update_base_after_merge = self.notes.boolean(&path, item);
                }
                "set_upstream_on_push" => {
                    git.set_upstream_on_push = self.notes.boolean(&path, item);
                }
                "show_upstream_issues" => {
                    git.show_upstream_issues = self.notes.boolean(&path, item);
                }
                "forge" => git.forge = self.forge(&path, item),
                _ => self.notes.unknown(&path),
            }
        }
        git
    }

    /// `[infisical]`, which allows keys it doesn't model, and is ignored
    /// without both of its required keys.
    fn infisical(&mut self, path: &str, item: &Item) -> Option<Infisical> {
        let entries = self.table(path, item)?;
        let has = |key: &str| entries.iter().any(|(name, _)| *name == key);
        let (has_project_id, has_environment) = (has("project_id"), has("environment"));
        let (mut project_id, mut environment) = (None, None);
        let mut infisical = Infisical {
            project_id: String::new(),
            environment: String::new(),
            path: None,
            recursive: None,
            site_url: None,
            project_name: None,
        };
        for (key, item) in entries {
            let key_path = child(path, key);
            match key {
                "project_id" => project_id = self.required(&key_path, item),
                "environment" => environment = self.required(&key_path, item),
                "path" => infisical.path = self.notes.string(&key_path, item),
                "recursive" => infisical.recursive = self.notes.boolean(&key_path, item),
                "site_url" => infisical.site_url = self.uri(&key_path, item),
                "project_name" => infisical.project_name = self.notes.string(&key_path, item),
                _ => {}
            }
        }
        let project_id = self.present(path, "project_id", has_project_id, project_id);
        let environment = self.present(path, "environment", has_environment, environment);
        Some(Infisical {
            project_id: project_id?,
            environment: environment?,
            ..infisical
        })
    }

    /// `[automations]`: a table of `[automations.<name>]` blocks; a block
    /// with a bad name or a problem it can't recover from is dropped.
    fn automations(&mut self, path: &str, item: &Item) -> BTreeMap<AutomationName, Automation> {
        let mut automations = BTreeMap::new();
        for (key, item) in self.table(path, item).into_iter().flatten() {
            let block_path = child(path, key);
            let Ok(name) = AutomationName::new(key) else {
                self.notes.warn(&block_path, DiagnosticCode::InvalidValue);
                continue;
            };
            if let Some(automation) = self.automation(&block_path, item) {
                automations.insert(name, automation);
            }
        }
        automations
    }

    /// One `[automations.<name>]`: dropped without a valid `command` and
    /// `every`; a bad `timeout` falls back on its default.
    fn automation(&mut self, path: &str, item: &Item) -> Option<Automation> {
        let entries = self.table(path, item)?;
        let has = |key: &str| entries.iter().any(|(name, _)| *name == key);
        let (has_command, has_every) = (has("command"), has("every"));
        let (mut command, mut every) = (None, None);
        let mut timeout = Span::DEFAULT_TIMEOUT;
        for (key, item) in entries {
            let key_path = child(path, key);
            match key {
                "command" => command = self.command(&key_path, item),
                "every" => every = self.every(&key_path, item),
                "timeout" => timeout = self.timeout(&key_path, item),
                _ => self.notes.unknown(&key_path),
            }
        }
        let command = self.present(path, "command", has_command, command);
        let every = self.every_present(path, has_every, every);
        Some(Automation {
            every: every?,
            command: command?,
            timeout,
        })
    }

    /// An automation's `command`: a string with something in it.
    fn command(&mut self, path: &str, item: &Item) -> Option<String> {
        let command = self.required(path, item)?;
        if command.trim().is_empty() {
            self.notes.error(path, DiagnosticCode::EmptyValue);
            return None;
        }
        Some(command)
    }

    /// An automation's `every`: a string in the span grammar, at least 1m.
    fn every(&mut self, path: &str, item: &Item) -> Option<Span> {
        let text = self.notes.string(path, item)?;
        let span = Span::parse_every(&text).ok();
        if span.is_none() {
            self.notes.error(path, DiagnosticCode::InvalidValue);
        }
        span
    }

    /// An automation's `timeout`; the default when it isn't a span.
    fn timeout(&mut self, path: &str, item: &Item) -> Span {
        let Some(text) = self.notes.string(path, item) else {
            return Span::DEFAULT_TIMEOUT;
        };
        Span::parse(&text).unwrap_or_else(|_| {
            self.notes.warn(path, DiagnosticCode::InvalidValue);
            Span::DEFAULT_TIMEOUT
        })
    }

    /// `every`, with an error when the block lacks it.
    fn every_present(&mut self, path: &str, has: bool, every: Option<Span>) -> Option<Span> {
        if !has {
            self.notes.error(
                path,
                DiagnosticCode::MissingRequired {
                    key: "every".to_owned(),
                },
            );
        }
        every
    }

    /// `[linear]`.
    fn linear(&mut self, path: &str, item: &Item) -> Option<Vec<String>> {
        let mut teams = None;
        for (key, item) in self.table(path, item).into_iter().flatten() {
            let path = child(path, key);
            match key {
                "teams" => {
                    teams = self.notes.strings(&path, item).filter(|teams| {
                        let empty = teams.iter().position(String::is_empty);
                        if let Some(index) = empty {
                            self.notes
                                .warn(&diagnostics::item(&path, index), DiagnosticCode::EmptyValue);
                        }
                        empty.is_none()
                    });
                }
                _ => self.notes.unknown(&path),
            }
        }
        teams
    }

    /// Reads `[kaneo]` at `path` from `item`, returning valid project claims or none.
    fn kaneo(&mut self, path: &str, item: &Item) -> Option<Vec<String>> {
        let mut projects = None;
        for (key, item) in self.table(path, item).into_iter().flatten() {
            let path = child(path, key);
            match key {
                "projects" => {
                    projects = self.notes.strings(&path, item).filter(|projects| {
                        let empty = projects.iter().position(String::is_empty);
                        if let Some(index) = empty {
                            self.notes
                                .warn(&diagnostics::item(&path, index), DiagnosticCode::EmptyValue);
                        }
                        empty.is_none()
                    });
                }
                _ => self.notes.unknown(&path),
            }
        }
        projects
    }

    /// `[prompts]`, each alias read into its canonical key; the first one
    /// the file sets wins.
    fn prompts(&mut self, path: &str, item: &Item) -> Prompts {
        let mut prompts = Prompts::default();
        for (key, item) in self.table(path, item).into_iter().flatten() {
            let path = child(path, key);
            let slot = match key {
                "code_review" | "review" | "codeReview" => &mut prompts.code_review,
                "create_pr" | "createPr" => &mut prompts.create_pr,
                "fix_errors" | "fix_check_errors" | "fixCheckErrors" | "fixErrors" => {
                    &mut prompts.fix_errors
                }
                "resolve_conflicts" | "resolveConflicts" => &mut prompts.resolve_conflicts,
                "branch_rename" | "branch_naming" | "branchNaming" | "branchRename" => {
                    &mut prompts.branch_rename
                }
                "general" => &mut prompts.general,
                _ => {
                    self.notes.unknown(&path);
                    continue;
                }
            };
            let prompt = self.notes.string(&path, item);
            *slot = slot.take().or(prompt);
        }
        prompts
    }

    fn scripts(&mut self, path: &str, item: &Item) -> Scripts {
        let mut scripts = Scripts::default();
        for (key, item) in self.table(path, item).into_iter().flatten() {
            let path = child(path, key);
            match key {
                "setup" => scripts.setup = self.notes.string(&path, item),
                "archive" => scripts.archive = self.notes.string(&path, item),
                "run" => scripts.run = self.run(&path, item),
                "run_mode" => scripts.run_mode = self.run_mode(&path, item),
                "auto_run_after_setup" => {
                    scripts.auto_run_after_setup = self.notes.boolean(&path, item);
                }
                _ => self.notes.unknown(&path),
            }
        }
        scripts
    }

    /// `run`: the legacy string, one script named `run` and the default,
    /// or a table of named scripts, of which the first `default` wins.
    fn run(&mut self, path: &str, item: &Item) -> Vec<RunScript> {
        if let Some(command) = item.as_str() {
            if command.trim().is_empty() {
                self.notes
                    .warn(path, DiagnosticCode::RunScriptWithoutCommand);
                return Vec::new();
            }
            return vec![RunScript {
                name: "run".to_owned(),
                command: command.to_owned(),
                icon: RunIcon::Play,
                default: true,
                available_in: None,
            }];
        }
        let mut scripts: Vec<RunScript> = Vec::new();
        for (name, item) in self.table(path, item).into_iter().flatten() {
            let path = child(path, name);
            let Some(script) = self.run_script(&path, name, item) else {
                continue;
            };
            let second = script.default && scripts.iter().any(|script| script.default);
            if second {
                self.notes
                    .warn(&child(&path, "default"), DiagnosticCode::SecondDefault);
            }
            scripts.push(RunScript {
                default: script.default && !second,
                ..script
            });
        }
        scripts
    }

    /// One `[scripts.run.<name>]`: dropped without a command, every other
    /// field falling back on its own.
    fn run_script(&mut self, path: &str, name: &str, item: &Item) -> Option<RunScript> {
        let entries = self.table(path, item)?;
        let mut command = None;
        let mut script = RunScript {
            name: name.to_owned(),
            command: String::new(),
            icon: RunIcon::default(),
            default: false,
            available_in: None,
        };
        for (key, item) in entries {
            let path = child(path, key);
            match key {
                "command" => command = Some(self.notes.string(&path, item)),
                "icon" => script.icon = self.icon(&path, item),
                "default" => script.default = self.notes.boolean(&path, item).unwrap_or(false),
                "available_in" => script.available_in = self.notes.strings(&path, item),
                _ => self.notes.unknown(&path),
            }
        }
        match command {
            Some(Some(command)) if !command.trim().is_empty() => {
                Some(RunScript { command, ..script })
            }
            // Of the wrong type: already diagnosed.
            Some(None) => None,
            Some(Some(_)) | None => {
                self.notes
                    .warn(path, DiagnosticCode::RunScriptWithoutCommand);
                None
            }
        }
    }

    /// A run script's icon; `play` unless it is one of the 57.
    fn icon(&mut self, path: &str, item: &Item) -> RunIcon {
        let Some(name) = self.notes.string(path, item) else {
            return RunIcon::default();
        };
        RunIcon::deserialize(StrDeserializer::<NotAnIcon>::new(&name)).unwrap_or_else(|_| {
            self.notes.warn(path, DiagnosticCode::InvalidValue);
            RunIcon::default()
        })
    }

    /// `forge`; unset unless it is one of the four words.
    fn forge(&mut self, path: &str, item: &Item) -> Option<ForgeSetting> {
        let setting = ForgeSetting::from_word(&self.notes.string(path, item)?);
        if setting.is_none() {
            self.notes.warn(path, DiagnosticCode::InvalidValue);
        }
        setting
    }

    /// `run_mode`; unset unless it is one of the two.
    fn run_mode(&mut self, path: &str, item: &Item) -> Option<RunMode> {
        match self.notes.string(path, item)?.as_str() {
            "concurrent" => Some(RunMode::Concurrent),
            "nonconcurrent" => Some(RunMode::Nonconcurrent),
            _ => {
                self.notes.warn(path, DiagnosticCode::InvalidValue);
                None
            }
        }
    }

    /// A key a block can't do without: a non-empty string. Its problems are
    /// errors, since the block is ignored without it.
    fn required(&mut self, path: &str, item: &Item) -> Option<String> {
        match item.as_str() {
            Some("") => {
                self.notes.error(path, DiagnosticCode::EmptyValue);
                None
            }
            Some(value) => Some(value.to_owned()),
            None => {
                self.notes.error(
                    path,
                    DiagnosticCode::WrongType {
                        expected: ValueKind::String,
                    },
                );
                None
            }
        }
    }

    /// The value of the required `key` of the block at `path`, `None` and
    /// an error if the block lacks it.
    fn present(
        &mut self,
        path: &str,
        key: &str,
        has: bool,
        value: Option<String>,
    ) -> Option<String> {
        if !has {
            self.notes.error(
                path,
                DiagnosticCode::MissingRequired {
                    key: key.to_owned(),
                },
            );
        }
        value
    }

    /// A string that names a URI: a scheme, then a colon.
    fn uri(&mut self, path: &str, item: &Item) -> Option<String> {
        let uri = self.notes.string(path, item)?;
        if is_uri(&uri) {
            Some(uri)
        } else {
            self.notes.warn(path, DiagnosticCode::InvalidValue);
            None
        }
    }

    /// A table's entries, or `None` and a diagnostic if `item` isn't one.
    fn table<'a>(&mut self, path: &str, item: &'a Item) -> Option<Entries<'a>> {
        let entries = item.as_table_like().map(|table| table.iter().collect());
        if entries.is_none() {
            self.notes.wrong_type(path, ValueKind::Table);
        }
        entries
    }
}

#[cfg(test)]
mod tests {
    use super::{is_uri, is_variable_name, location};

    #[test]
    fn a_location_counts_lines_and_characters_from_one() {
        assert_eq!(location("a = 1\nbé = ", 11), (2, 5));
        assert_eq!(location("", 0), (1, 1));
        assert_eq!(location("x", 99), (1, 2));
    }

    #[test]
    fn variable_names_follow_the_shell() {
        assert!(is_variable_name("NODE_ENV"));
        assert!(is_variable_name("_x1"));
        assert!(!is_variable_name("1X"));
        assert!(!is_variable_name("A-B"));
        assert!(!is_variable_name(""));
    }

    #[test]
    fn a_uri_needs_a_scheme_and_more_as_config_json_does() {
        assert!(is_uri("https://app.infisical.com"));
        assert!(is_uri("urn:x"));
        assert!(!is_uri("app.infisical.com"));
        assert!(!is_uri("1http://x"));
        assert!(!is_uri(":x"));
        assert!(!is_uri("https:"));
        assert!(!is_uri("https://my host"));
    }
}
