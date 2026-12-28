//! The command palette as plain data (phase 15, Builder B): the groups of
//! one query's matches (Commands, Workspaces, Projects, Chats, Files)
//! ordered by their best score with a fixed tiebreak, at most 5 rows each
//! and 8 files, the commands matched here over the table, and Recent on an
//! empty query.
//!
//! Commands are matched in the app (the daemon has no labels for them)
//! with the daemon's own scorer, `nucleo-matcher`, so scores compare across
//! groups (phase 15 Q20). Everything else comes from the daemon as ids,
//! scores and positions; the labels are the app's, from its summaries.
//! [`Requests`] keeps one request in flight and drops a stale answer.

use crate::model::workspace_mark::{WorkspaceMark, workspace_mark};
use ensemblr_client::settings::{Hit, MatchedOn, PaletteResults};
use ensemblr_core::{ProjectId, SessionId, WorkspaceId};
use nucleo_matcher::chars::graphemes;
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Matcher, Utf32Str};
use serde::{Deserialize, Serialize};

use crate::command::review::ReviewCommand;
use crate::command::{self, Availability, CommandId, Ctx, DisabledReason, availability, menus};
use crate::model::workspaces::Store;
use crate::strings::palette as words;

/// The most rows a group shows.
pub(crate) const GROUP_ROWS: usize = 5;

/// The most files the Files group shows.
pub(crate) const FILE_ROWS: usize = 8;

/// How many picks Recent keeps.
pub(crate) const RECENT: usize = 5;

/// How many hits a group asks the daemon for: the most any group shows.
pub(crate) const LIMIT: u16 = 8;

/// A group of rows, in the fixed tiebreak's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Group {
    /// The last picks, on an empty query.
    Recent,
    /// The Workspaces opened last, on an empty query.
    Opened,
    /// Commands.
    Commands,
    /// Workspaces, by name or branch.
    Workspaces,
    /// Projects.
    Projects,
    /// Sessions, by their tab's name.
    Chats,
    /// The selected Workspace's files.
    Files,
}

/// What a row opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Item {
    /// Runs a command.
    Command(CommandId),
    /// Opens a Workspace.
    Workspace(WorkspaceId),
    /// Reveals a Project.
    Project(ProjectId),
    /// Opens a Session's tab in its Workspace.
    Chat {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The Session.
        session: SessionId,
    },
    /// Opens a file of a Workspace.
    File {
        /// The Workspace.
        workspace: WorkspaceId,
        /// Its path in the worktree.
        path: String,
    },
}

/// A pick, as the layout file keeps it for Recent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Pick {
    /// A command, by its id's name.
    Command {
        /// `CommandId`'s debug name.
        name: String,
    },
    /// A Workspace.
    Workspace {
        /// Its id.
        id: WorkspaceId,
    },
    /// A Project.
    Project {
        /// Its id.
        id: ProjectId,
    },
    /// A Session's tab.
    Chat {
        /// Its Workspace.
        workspace: WorkspaceId,
        /// The Session.
        session: SessionId,
    },
    /// A file.
    File {
        /// Its Workspace.
        workspace: WorkspaceId,
        /// Its path in the worktree.
        path: String,
    },
}

impl Pick {
    /// `item` as Recent keeps it.
    pub(crate) fn of(item: &Item) -> Self {
        match item {
            Item::Command(id) => Self::Command {
                name: command_name(*id),
            },
            Item::Workspace(id) => Self::Workspace { id: *id },
            Item::Project(id) => Self::Project { id: *id },
            Item::Chat { workspace, session } => Self::Chat {
                workspace: *workspace,
                session: *session,
            },
            Item::File { workspace, path } => Self::File {
                workspace: *workspace,
                path: path.clone(),
            },
        }
    }

    /// What it opens, if that is still there to name.
    fn item(&self) -> Option<Item> {
        Some(match self {
            Self::Command { name } => {
                Item::Command(commands().find(|id| command_name(*id) == *name)?)
            }
            Self::Workspace { id } => Item::Workspace(*id),
            Self::Project { id } => Item::Project(*id),
            Self::Chat { workspace, session } => Item::Chat {
                workspace: *workspace,
                session: *session,
            },
            Self::File { workspace, path } => Item::File {
                workspace: *workspace,
                path: path.clone(),
            },
        })
    }
}

/// A command's name in the layout file.
// shortcut: the debug name changes if a command is renamed, and the pick
// then drops out of Recent; give `CommandId` stable keys if that matters.
fn command_name(id: CommandId) -> String {
    format!("{id:?}")
}

/// Recent with `pick` first, at most [`RECENT`], each once.
pub(crate) fn remembered(recent: &[Pick], pick: &Pick) -> Vec<Pick> {
    std::iter::once(pick.clone())
        .chain(recent.iter().filter(|kept| *kept != pick).cloned())
        .take(RECENT)
        .collect()
}

/// One row of the palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    /// What it opens.
    pub(crate) item: Item,
    /// What it says.
    pub(crate) label: String,
    /// The label's matched characters, drawn at 600.
    pub(crate) label_hits: Vec<u32>,
    /// What it says after, in secondary: a branch, a folder, a Workspace.
    pub(crate) detail: Option<String>,
    /// The detail's matched characters.
    pub(crate) detail_hits: Vec<u32>,
    /// Why a command can't run now; it is listed all the same.
    pub(crate) disabled: Option<DisabledReason>,
    /// A command's chord, as GPUI writes it.
    pub(crate) keys: Option<&'static str>,
    /// A Workspace's status mark.
    pub(crate) mark: Option<WorkspaceMark>,
}

impl Row {
    pub(crate) fn plain(item: Item, label: String) -> Self {
        Self {
            item,
            label,
            label_hits: Vec::new(),
            detail: None,
            detail_hits: Vec::new(),
            disabled: None,
            keys: None,
            mark: None,
        }
    }
}

/// One line of the list: a group's heading, or a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Line {
    /// A heading.
    Heading(Group),
    /// A row.
    Row(Row),
}

/// The commands the palette offers: every one with a menu place, the
/// bindings left to the reference, as this platform's menus show them.
pub(crate) fn commands() -> impl Iterator<Item = CommandId> {
    command::all()
        .filter(|command| !command.is_binding() && menus::on_this_platform(command.id))
        .map(|command| command.id)
}

/// The matcher, reused for every keystroke.
pub(crate) struct Scorer {
    matcher: Matcher,
    chars: Vec<char>,
    hits: Vec<u32>,
}

impl std::fmt::Debug for Scorer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scorer").finish_non_exhaustive()
    }
}

impl Default for Scorer {
    fn default() -> Self {
        Self {
            matcher: Matcher::new(nucleo_matcher::Config::DEFAULT),
            chars: Vec::new(),
            hits: Vec::new(),
        }
    }
}

impl Scorer {
    /// Returns `text`'s score against `pattern` and its matched characters,
    /// or `None` when it doesn't match.
    pub(crate) fn score(&mut self, pattern: &Pattern, text: &str) -> Option<(u32, Vec<u32>)> {
        self.hits.clear();
        let haystack = Utf32Str::new(text, &mut self.chars);
        let score = pattern.indices(haystack, &mut self.matcher, &mut self.hits)?;
        self.hits.sort_unstable();
        self.hits.dedup();
        Some((score, self.hits.clone()))
    }
}

/// Returns the characters of `text` that the matcher's `hits` name. It
/// counts graphemes, each by its first character, so every character of a
/// matched grapheme is named.
fn char_hits(text: &str, hits: &[u32]) -> Vec<u32> {
    text.char_indices()
        .zip(0_u32..)
        .filter(|((byte, character), _)| {
            let grapheme =
                graphemes(text.get(..byte + character.len_utf8()).unwrap_or_default()).count() - 1;
            u32::try_from(grapheme).is_ok_and(|grapheme| hits.contains(&grapheme))
        })
        .map(|(_, at)| at)
        .collect()
}

/// `query` as the daemon parses it.
fn pattern(query: &str) -> Pattern {
    Pattern::parse(query, CaseMatching::Smart, Normalization::Smart)
}

/// A command matched against `query`: its score and its row. On an empty
/// query every command, A to Z.
pub(crate) fn match_commands(query: &str, ctx: &Ctx, scorer: &mut Scorer) -> Vec<(u32, Row)> {
    let pattern = pattern(query);
    let mut matched: Vec<(u32, Row)> = commands()
        .filter_map(|id| {
            let availability = availability(id, ctx);
            if matches!(id, CommandId::Activity(_)) && !availability.is_live() {
                return None;
            }
            let label = match (id, ctx.review.forge) {
                (CommandId::Review(ReviewCommand::OpenOnGithub), Some(forge)) => {
                    crate::strings::review::open_on(Some(forge))
                }
                _ => words::command(id),
            };
            let (score, hits) = if pattern.atoms.is_empty() {
                (0, Vec::new())
            } else {
                scorer.score(&pattern, &label)?
            };
            let disabled = match availability {
                Availability::Live => None,
                Availability::Disabled(why) => Some(why),
            };
            let keys = command::find(id).and_then(|command| command.keys.global());
            Some((
                score,
                Row {
                    label_hits: char_hits(&label, &hits),
                    disabled,
                    keys,
                    ..Row::plain(Item::Command(id), label)
                },
            ))
        })
        .collect();
    matched.sort_by(|(one, a), (two, b)| two.cmp(one).then_with(|| a.label.cmp(&b.label)));
    matched
}

/// What the palette's lines are made from.
#[derive(Debug)]
pub(crate) struct Sources<'a> {
    /// What the user typed.
    pub(crate) query: &'a str,
    /// The commands matched here, best first.
    pub(crate) commands: &'a [(u32, Row)],
    /// The daemon's answer to this query, once it came.
    pub(crate) results: Option<&'a PaletteResults>,
    /// The summaries, for the labels.
    pub(crate) store: &'a Store,
    /// The Workspace whose files were matched.
    pub(crate) files_of: Option<WorkspaceId>,
    /// Recent picks, newest first.
    pub(crate) recent: &'a [Pick],
    /// The Workspaces opened last, newest first.
    pub(crate) opened: &'a [WorkspaceId],
}

/// The palette's lines for `sources`.
pub(crate) fn lines(sources: &Sources<'_>) -> Vec<Line> {
    let groups = if sources.query.trim().is_empty() {
        empty(sources)
    } else {
        matched(sources)
    };
    groups
        .into_iter()
        .filter(|(_, rows)| !rows.is_empty())
        .flat_map(|(group, rows)| {
            std::iter::once(Line::Heading(group)).chain(rows.into_iter().map(Line::Row))
        })
        .collect()
}

/// Recent, then the Workspaces opened last, then every command.
fn empty(sources: &Sources<'_>) -> Vec<(Group, Vec<Row>)> {
    let recent: Vec<Row> = sources
        .recent
        .iter()
        .filter_map(Pick::item)
        .filter_map(|item| row_of(item, sources))
        .collect();
    let opened = sources
        .opened
        .iter()
        .filter(|id| !sources.recent.contains(&Pick::Workspace { id: **id }))
        .filter_map(|id| row_of(Item::Workspace(*id), sources))
        .take(GROUP_ROWS)
        .collect();
    let commands = sources
        .commands
        .iter()
        .map(|(_, row)| row.clone())
        .collect();
    vec![
        (Group::Recent, recent),
        (Group::Opened, opened),
        (Group::Commands, commands),
    ]
}

/// Each group's best rows, the groups by their best score, ties in
/// [`Group`]'s order.
fn matched(sources: &Sources<'_>) -> Vec<(Group, Vec<Row>)> {
    let mut groups: Vec<(Group, u32, Vec<Row>)> = vec![(
        Group::Commands,
        best(sources.commands.iter().map(|(score, _)| *score)),
        sources
            .commands
            .iter()
            .take(GROUP_ROWS)
            .map(|(_, row)| row.clone())
            .collect(),
    )];
    if let Some(results) = sources.results {
        groups.push(group(
            Group::Workspaces,
            &results.workspaces,
            GROUP_ROWS,
            |hit| workspace_row(hit, sources.store),
        ));
        groups.push(group(
            Group::Projects,
            &results.projects,
            GROUP_ROWS,
            |hit| {
                let project = sources.store.project(hit.id)?;
                Some(Row {
                    label_hits: char_hits(project.name.as_str(), &hit.positions),
                    ..Row::plain(Item::Project(hit.id), project.name.to_string())
                })
            },
        ));
        groups.push(group(Group::Chats, &results.sessions, GROUP_ROWS, |hit| {
            chat_row(hit, sources.store)
        }));
        if let Some(workspace) = sources.files_of {
            groups.push(group(Group::Files, &results.files, FILE_ROWS, |hit| {
                Some(file_row(workspace, &hit.id, &hit.positions))
            }));
        }
    }
    groups.sort_by(|(one, best_one, _), (two, best_two, _)| {
        best_two.cmp(best_one).then(one.cmp(two))
    });
    groups
        .into_iter()
        .map(|(group, _, rows)| (group, rows))
        .collect()
}

fn best(scores: impl Iterator<Item = u32>) -> u32 {
    scores.max().unwrap_or(0)
}

/// A daemon group's rows, at most `max`, and its best score among those
/// the app could name.
fn group<T>(
    group: Group,
    hits: &[Hit<T>],
    max: usize,
    row: impl Fn(&Hit<T>) -> Option<Row>,
) -> (Group, u32, Vec<Row>) {
    let named: Vec<(u32, Row)> = hits
        .iter()
        .filter_map(|hit| Some((hit.score, row(hit)?)))
        .take(max)
        .collect();
    let score = best(named.iter().map(|(score, _)| *score));
    (
        group,
        score,
        named.into_iter().map(|(_, row)| row).collect(),
    )
}

/// Returns the row of the Workspace `hit` names in `store`, its matched
/// characters on the name or the branch; `None` once it is gone.
fn workspace_row(hit: &Hit<WorkspaceId>, store: &Store) -> Option<Row> {
    let workspace = store.workspace(hit.id)?;
    let (label_hits, detail_hits) = match hit.on {
        MatchedOn::Branch => (
            Vec::new(),
            char_hits(workspace.branch.as_str(), &hit.positions),
        ),
        MatchedOn::Name | MatchedOn::Path => (
            char_hits(workspace.name.as_str(), &hit.positions),
            Vec::new(),
        ),
    };
    Some(Row {
        label_hits,
        detail: Some(workspace.branch.to_string()),
        detail_hits,
        mark: Some(workspace_mark(
            workspace.activity.mark,
            workspace.pr,
            workspace.lifecycle,
        )),
        ..Row::plain(Item::Workspace(hit.id), workspace.name.to_string())
    })
}

/// Returns the row of the chat `hit` names in `store`, the matched characters
/// of its name; `None` once it or its Workspace is gone, or it has no name.
fn chat_row(hit: &Hit<SessionId>, store: &Store) -> Option<Row> {
    let session = store.sessions.get(&hit.id)?;
    let name = session.name.clone()?;
    let workspace = store.workspace(session.workspace)?;
    Some(Row {
        label_hits: char_hits(&name, &hit.positions),
        detail: Some(words::chat_in(workspace.name.as_str())),
        ..Row::plain(
            Item::Chat {
                workspace: session.workspace,
                session: hit.id,
            },
            name,
        )
    })
}

/// A file's row: its name, then its folder, each with its own matched
/// characters out of the whole path's.
fn file_row(workspace: WorkspaceId, path: &str, positions: &[u32]) -> Row {
    let (folder, name) = path
        .rsplit_once('/')
        .map_or(("", path), |(folder, name)| (folder, name));
    let name_from = u32::try_from(path.chars().count() - name.chars().count()).unwrap_or(0);
    let label_hits = positions
        .iter()
        .filter(|at| **at >= name_from)
        .map(|at| at - name_from)
        .collect();
    let folder_len = u32::try_from(folder.chars().count()).unwrap_or(0);
    let detail_hits = positions
        .iter()
        .copied()
        .filter(|at| *at < folder_len)
        .collect();
    Row {
        label_hits,
        detail: (!folder.is_empty()).then(|| folder.to_owned()),
        detail_hits,
        ..Row::plain(
            Item::File {
                workspace,
                path: path.to_owned(),
            },
            name.to_owned(),
        )
    }
}

/// Returns the row of `item` as `sources` have it now, with no matched
/// characters; `None` once it is gone.
fn row_of(item: Item, sources: &Sources<'_>) -> Option<Row> {
    let store = sources.store;
    match item {
        Item::Command(id) => sources
            .commands
            .iter()
            .find(|(_, row)| row.item == Item::Command(id))
            .map(|(_, row)| Row {
                label_hits: Vec::new(),
                ..row.clone()
            }),
        Item::Workspace(id) => workspace_row(
            &Hit {
                id,
                score: 0,
                positions: Vec::new(),
                on: MatchedOn::Name,
            },
            store,
        ),
        Item::Project(id) => Some(Row::plain(item, store.project(id)?.name.to_string())),
        Item::Chat { workspace, session } => {
            let name = store.sessions.get(&session)?.name.clone()?;
            let detail = words::chat_in(store.workspace(workspace)?.name.as_str());
            Some(Row {
                detail: Some(detail),
                ..Row::plain(item, name)
            })
        }
        Item::File { workspace, path } => {
            store.workspace(workspace)?;
            Some(file_row(workspace, &path, &[]))
        }
    }
}

/// The palette's requests: one in flight, the latest query waiting behind
/// it, and an answer to anything but the latest dropped.
#[derive(Debug, Default)]
pub(crate) struct Requests {
    latest: u32,
    in_flight: Option<u32>,
    waiting: Option<(u32, String)>,
}

impl Requests {
    /// The user typed `query`: what to send now, if anything. An empty
    /// query asks nothing, and outdates what was asked.
    pub(crate) fn ask(&mut self, query: &str) -> Option<(u32, String)> {
        self.latest = self.latest.wrapping_add(1);
        let asked = (self.latest, query.to_owned());
        if query.trim().is_empty() {
            self.waiting = None;
            return None;
        }
        if self.in_flight.is_some() {
            self.waiting = Some(asked);
            return None;
        }
        self.in_flight = Some(asked.0);
        Some(asked)
    }

    /// The answer to `seq` came, or it failed: whether to show it, and
    /// what to send next.
    pub(crate) fn answered(&mut self, seq: u32) -> (bool, Option<(u32, String)>) {
        if self.in_flight == Some(seq) {
            self.in_flight = None;
        }
        let next = if self.in_flight.is_none() {
            self.waiting.take()
        } else {
            None
        };
        if let Some((next, _)) = &next {
            self.in_flight = Some(*next);
        }
        (seq == self.latest, next)
    }

    /// The latest query's number.
    pub(crate) const fn latest(&self) -> u32 {
        self.latest
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::SessionState;
    use ensemblr_client::settings::{FilesIndex, Hit, MatchedOn, PaletteResults};
    use ensemblr_core::forge::Forge;

    use super::{
        Group, Item, Line, Pick, Requests, Scorer, Sources, lines, match_commands, remembered,
    };
    use crate::command::settings::SettingsCommand;
    use crate::command::{CommandId, Ctx};
    use crate::model::workspaces::Store;
    use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
    use crate::state::app::AppState;
    use crate::state::layout::SavedLayout;
    use crate::ui::chat::view::tests::session;

    fn ctx() -> Ctx {
        Ctx::for_model_test(&AppState::offline(), &SavedLayout::default(), true)
    }

    fn store() -> Store {
        let mut store = Store::default();
        store.projects.insert(project_id(1), project(1, "ensemblr"));
        for (n, name) in [(1, "Settings search"), (2, "Board drag and drop")] {
            store
                .workspaces
                .insert(workspace_id(n), workspace(n, 1, name));
        }
        store
    }

    fn headings(lines: &[Line]) -> Vec<Group> {
        lines
            .iter()
            .filter_map(|line| match line {
                Line::Heading(group) => Some(*group),
                Line::Row(_) => None,
            })
            .collect()
    }

    #[test]
    fn open_on_the_forge_names_the_selected_projects_forge() {
        let labels = |forge| {
            let mut ctx = ctx();
            ctx.review.forge = forge;
            match_commands("open on", &ctx, &mut Scorer::default())
                .into_iter()
                .map(|(_, row)| row.label)
                .collect::<Vec<_>>()
        };
        for (forge, said) in [
            (Some(Forge::Github), "Open on GitHub"),
            (Some(Forge::Gitlab), "Open on GitLab"),
            (None, "Open on Forge"),
        ] {
            assert!(labels(forge).iter().any(|label| label == said), "{said}");
        }
    }

    #[test]
    fn a_stale_palette_answer_is_dropped() {
        let mut requests = Requests::default();

        let first = requests.ask("s");
        let second = requests.ask("se");
        let third = requests.ask("set");
        let (show_first, next) = requests.answered(1);
        let (show_third, after) = requests.answered(3);

        assert_eq!(first, Some((1, "s".to_owned())));
        assert_eq!((second, third), (None, None));
        assert!(!show_first);
        assert_eq!(next, Some((3, "set".to_owned())));
        assert!(show_third);
        assert_eq!(after, None);
        // An empty query outdates the one in flight.
        assert_eq!(requests.ask("x"), Some((4, "x".to_owned())));
        assert_eq!(requests.ask(""), None);
        assert!(!requests.answered(4).0);
    }

    /// The daemon answers the matcher's positions, which count graphemes.
    #[test]
    fn a_match_after_an_emoji_bolds_the_matched_characters() {
        let mut store = store();
        let mut chat = session(1, SessionState::Idle, 0);
        chat.name = Some("\u{2764}\u{fe0f} fix".to_owned());
        let id = chat.id;
        store.sessions.insert(id, chat);
        let results = PaletteResults {
            seq: 1,
            workspaces: Vec::new(),
            projects: Vec::new(),
            sessions: vec![Hit {
                id,
                score: 1,
                positions: vec![2, 3, 4],
                on: MatchedOn::Name,
            }],
            files: Vec::new(),
            files_index: FilesIndex::NoWorkspace,
        };

        let lines = lines(&Sources {
            query: "fix",
            commands: &[],
            results: Some(&results),
            store: &store,
            files_of: None,
            recent: &[],
            opened: &[],
        });

        let row = lines.iter().find_map(|line| match line {
            Line::Row(row) => Some(row),
            Line::Heading(_) => None,
        });
        assert_eq!(row.map(|row| row.label_hits.clone()), Some(vec![3, 4, 5]));
    }

    #[test]
    fn groups_go_by_their_best_score_and_disabled_commands_say_why() {
        let store = store();
        let mut scorer = Scorer::default();
        let commands = match_commands("set", &ctx(), &mut scorer);
        let results = PaletteResults {
            seq: 1,
            workspaces: vec![Hit {
                id: workspace_id(1),
                score: 999,
                positions: vec![0, 1, 2],
                on: MatchedOn::Name,
            }],
            projects: Vec::new(),
            sessions: Vec::new(),
            files: Vec::new(),
            files_index: FilesIndex::NoWorkspace,
        };

        let lines = lines(&Sources {
            query: "set",
            commands: &commands,
            results: Some(&results),
            store: &store,
            files_of: None,
            recent: &[],
            opened: &[],
        });

        assert_eq!(headings(&lines), [Group::Workspaces, Group::Commands]);
        let rows: Vec<_> = lines
            .iter()
            .filter_map(|line| match line {
                Line::Row(row) => Some(row),
                Line::Heading(_) => None,
            })
            .collect();
        assert_eq!(rows[0].label, "Settings search");
        assert_eq!(rows[0].label_hits, [0, 1, 2]);
        let commands: Vec<_> = rows[1..].iter().collect();
        assert!(commands.len() <= super::GROUP_ROWS);
        // The offline state isn't connected: Setup Wizard… is listed, with
        // why it can't run.
        let wizard = match_commands("setup wiz", &ctx(), &mut scorer);
        let wizard = &wizard[0].1;
        assert_eq!(
            wizard.item,
            Item::Command(CommandId::Settings(SettingsCommand::RunSetupWizard))
        );
        assert!(wizard.disabled.is_some());
    }

    #[test]
    fn an_empty_query_lists_recent_then_opened_then_applicable_commands() {
        let store = store();
        let commands = match_commands("", &ctx(), &mut Scorer::default());
        let recent = remembered(
            &[Pick::Workspace {
                id: workspace_id(2),
            }],
            &Pick::of(&Item::Command(CommandId::ShowBoard)),
        );

        let lines = lines(&Sources {
            query: "",
            commands: &commands,
            results: None,
            store: &store,
            files_of: None,
            recent: &recent,
            opened: &[workspace_id(2), workspace_id(1)],
        });

        assert_eq!(
            headings(&lines),
            [Group::Recent, Group::Opened, Group::Commands]
        );
        let Line::Row(first) = &lines[1] else {
            panic!("{lines:?}");
        };
        assert_eq!(first.item, Item::Command(CommandId::ShowBoard));
        // Workspace 2 is in Recent already, so Opened holds only 1.
        let Line::Row(opened) = &lines[4] else {
            panic!("{lines:?}");
        };
        assert_eq!(opened.item, Item::Workspace(workspace_id(1)));
        let commands_listed = lines.len() - 6;
        let listed = super::commands()
            .filter(|id| !matches!(id, CommandId::Activity(_)))
            .count();
        assert_eq!(commands_listed, listed);
    }

    #[test]
    fn a_files_matched_characters_split_between_its_name_and_folder() {
        let row = super::file_row(workspace_id(1), "src/main.rs", &[0, 4, 5, 9, 10]);

        assert_eq!(row.label, "main.rs");
        assert_eq!(row.label_hits, [0, 1, 5, 6]);
        assert_eq!(row.detail.as_deref(), Some("src"));
        assert_eq!(row.detail_hits, [0]);
    }

    #[test]
    fn recent_keeps_five_picks_newest_first_each_once() {
        let mut recent = Vec::new();
        for n in [1, 2, 3, 2, 4, 5, 6] {
            recent = remembered(
                &recent,
                &Pick::Workspace {
                    id: workspace_id(n),
                },
            );
        }

        let ids: Vec<_> = recent
            .iter()
            .map(|pick| match pick {
                Pick::Workspace { id } => *id,
                other => panic!("{other:?}"),
            })
            .collect();

        assert_eq!(ids, [6, 5, 4, 2, 3].map(workspace_id));
    }
}
