//! The composer's rules, as plain data: when "/" or "@" opens a popup and
//! what it searches for, which slash commands match, what picking one does
//! to the text, what the model picker says and offers, and when Send is
//! enabled.
//!
//! Offsets are byte offsets into the text, the way the text field counts
//! its cursor. Each function takes the text and cursor as they are and
//! never panics on an offset that isn't on a character boundary.

use concierge_client::{CommandOption, ModelOption, Place};
use concierge_core::{Harness, ThinkingLevel};

/// The value Claude Code lists for its own pick of model.
const DEFAULT_MODEL: &str = "default";

/// What the model picker says for a model or thinking level left to the
/// Harness when it can't name it.
pub(crate) const DEFAULT_LABEL: &str = "Default";

/// What opened the popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TriggerKind {
    /// "/" at the start of the message: a slash command.
    Command,
    /// "@" at the start or after whitespace: a file to mention.
    Mention,
}

/// A "/" or "@" the cursor is in, and what was typed after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Trigger {
    pub(crate) kind: TriggerKind,
    /// Where the "/" or "@" is.
    pub(crate) start: usize,
    /// What lies between it and the cursor.
    pub(crate) query: String,
}

/// The text after a pick, and where the cursor goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Edit {
    pub(crate) text: String,
    pub(crate) cursor: usize,
}

/// The trigger the cursor at `cursor` is in, if any.
///
/// - A message starting with "/" is a slash command while the cursor is in
///   its first word.
/// - "@" at the start of the text or after whitespace mentions a file while
///   the cursor is in the word it starts.
pub(crate) fn trigger_at(text: &str, cursor: usize) -> Option<Trigger> {
    let before = text.get(..cursor)?;
    if let Some(query) = before
        .strip_prefix('/')
        .filter(|query| !query.contains(char::is_whitespace))
    {
        return Some(Trigger {
            kind: TriggerKind::Command,
            start: 0,
            query: query.to_owned(),
        });
    }
    let word = before.rsplit(char::is_whitespace).next().unwrap_or(before);
    let word_start = before.len() - word.len();
    let query = word.strip_prefix('@')?;
    Some(Trigger {
        kind: TriggerKind::Mention,
        start: word_start,
        query: query.to_owned(),
    })
}

/// Replaces the word `trigger` starts, up to the next whitespace, with
/// `insert`, and puts the cursor after a single space behind it.
pub(crate) fn complete(text: &str, trigger: &Trigger, insert: &str) -> Edit {
    let start = trigger.start.min(text.len());
    let Some((head, after)) = text.split_at_checked(start) else {
        return Edit {
            text: text.to_owned(),
            cursor: text.len(),
        };
    };
    let rest = after.trim_start_matches(|c: char| !c.is_whitespace());
    let spaced = rest.starts_with(char::is_whitespace);
    let mut out = String::with_capacity(text.len() + insert.len() + 1);
    out.push_str(head);
    out.push_str(insert);
    if !spaced {
        out.push(' ');
    }
    let cursor = out.len()
        + rest
            .chars()
            .next()
            .filter(|_| spaced)
            .map_or(0, char::len_utf8);
    out.push_str(rest);
    Edit { text: out, cursor }
}

/// The slash commands whose name matches `query`, best first: names that
/// start with it, then names that hold its letters in order. Case is
/// ignored. Within each, the commands that only work in Claude Code's
/// terminal come last.
pub(crate) fn matching_commands<'a>(
    commands: &'a [CommandOption],
    query: &str,
) -> Vec<&'a CommandOption> {
    let query = query.to_lowercase();
    let mut prefixed = Vec::new();
    let mut scattered = Vec::new();
    for command in commands {
        let name = command.name.to_lowercase();
        if name.starts_with(&query) {
            prefixed.push(command);
        } else if let Some(span) = subsequence_span(&name, &query) {
            scattered.push((span, command));
        }
    }
    prefixed.sort_by(|a, b| (a.terminal_only, &a.name).cmp(&(b.terminal_only, &b.name)));
    scattered.sort_by(|(a_span, a), (b_span, b)| {
        (a.terminal_only, a_span, &a.name).cmp(&(b.terminal_only, b_span, &b.name))
    });
    prefixed
        .into_iter()
        .chain(scattered.into_iter().map(|(_, command)| command))
        .collect()
}

/// How many characters of `name` the letters of `query` span, in order;
/// `None` when they aren't all there.
fn subsequence_span(name: &str, query: &str) -> Option<usize> {
    let mut wanted = query.chars().peekable();
    let mut first = None;
    for (index, c) in name.chars().enumerate() {
        if wanted.peek() == Some(&c) {
            wanted.next();
            first.get_or_insert(index);
            if wanted.peek().is_none() {
                return Some(index + 1 - first.unwrap_or(index));
            }
        }
    }
    wanted.peek().is_none().then_some(0)
}

/// The listed model the Task runs on: `current`, or the one its Harness
/// runs a Task that names none on. `None` when the list doesn't have it.
fn running_model<'a>(models: &'a [ModelOption], current: Option<&str>) -> Option<&'a ModelOption> {
    match current.filter(|value| *value != DEFAULT_MODEL) {
        Some(current) => models.iter().find(|model| model.value == current),
        None => models.iter().find(|model| model.is_default),
    }
}

/// What the model picker says for `current`: its display name, the value
/// itself when the Harness doesn't list it. On the Harness's default, the
/// name of the model that is, or [`DEFAULT_LABEL`] when it didn't say.
pub(crate) fn model_label(models: &[ModelOption], current: Option<&str>) -> String {
    if let Some(model) = running_model(models, current) {
        return shown_name(model).to_owned();
    }
    current
        .filter(|value| *value != DEFAULT_MODEL)
        .unwrap_or(DEFAULT_LABEL)
        .to_owned()
}

/// The name to show for `model`.
pub(crate) fn shown_name(model: &ModelOption) -> &str {
    if model.display_name.is_empty() {
        &model.value
    } else {
        &model.display_name
    }
}

/// Whether `model` is the one the Task runs on.
pub(crate) fn is_current_model(model: &ModelOption, current: Option<&str>) -> bool {
    match current {
        Some(current) => model.value == current,
        None => model.value == DEFAULT_MODEL,
    }
}

/// What the model picker says: the model, then the thinking level the Task
/// runs at on it after a dot, as in "Opus 5.5 · High". On the Harness's
/// default level that is the level the Harness runs the model at, or
/// "Default" when it didn't say (ADR 0094). A model without levels, or one
/// the picker can't name, shows alone.
pub(crate) fn picker_label(
    models: &[ModelOption],
    current: Option<&str>,
    level: Option<ThinkingLevel>,
) -> String {
    let model = model_label(models, current);
    if let Some(level) = shown_level(models, current, level) {
        return format!("{model} · {level}");
    }
    let running = running_model(models, current)
        .filter(|running| level.is_none() && !offered_levels(running).is_empty());
    match running {
        Some(running) => format!("{model} · {}", default_level_label(running)),
        None => model,
    }
}

/// What the picker calls the level the Harness runs `model` at when the
/// Task leaves it the level: its name, or [`DEFAULT_LABEL`] when the
/// Harness didn't say.
fn default_level_label(model: &ModelOption) -> String {
    model
        .default_level
        .map_or_else(|| DEFAULT_LABEL.to_owned(), |level| level.to_string())
}

/// The level a Task at `level` runs at on the model `current`: `level` if
/// the model offers it, the closest one it does otherwise, and none on a
/// model that offers none. When Claude Code doesn't say what the model
/// offers, `level` itself. The daemon fits the level the same way (ADR
/// 0040); the Task keeps the one the user picked.
pub(crate) fn shown_level(
    models: &[ModelOption],
    current: Option<&str>,
    level: Option<ThinkingLevel>,
) -> Option<ThinkingLevel> {
    let level = level?;
    let value = current.unwrap_or(DEFAULT_MODEL);
    let supported = models
        .iter()
        .find(|model| model.value == value)
        .and_then(|model| model.thinking_levels.as_deref());
    match supported {
        Some(supported) => level.closest_supported(supported),
        None => Some(level),
    }
}

/// The thinking levels the picker offers for `model`, the quickest first:
/// the ones Claude Code lists for it. None for a model that has none or
/// that Claude Code says nothing about, which is picked without a level.
pub(crate) fn offered_levels(model: &ModelOption) -> &[ThinkingLevel] {
    model.thinking_levels.as_deref().unwrap_or_default()
}

/// What picking `model` asks the daemon for: `None` for Claude Code's
/// default.
pub(crate) fn model_choice(model: &ModelOption) -> Option<String> {
    (model.value != DEFAULT_MODEL).then(|| model.value.clone())
}

/// What the empty field says, on one line: who to ask, and what "/" and
/// "@" do. Send's tooltip names the send key (ADR 0094).
pub(crate) fn placeholder(harness: Harness) -> String {
    format!(
        "Ask {} anything. Type / for commands or @ for files.",
        harness.agent()
    )
}

/// How much of the window a composer's text field may take before it
/// scrolls inside: about two fifths of its height.
pub(crate) const GROW_SHARE: f32 = 0.4;

/// The most lines a composer's text field grows to in `room` pixels, with
/// lines `line_height` apart, and never less than one line.
pub(crate) fn grow_rows(room: f32, line_height: f32) -> usize {
    if line_height <= 0. {
        return 1;
    }
    let rows = (room / line_height).floor();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a positive, small row count"
    )]
    let rows = rows.max(1.) as usize;
    rows
}

/// Whether Send goes out: something to send, and nothing on its way.
pub(crate) fn can_send(text: &str, attachments: usize, sending: bool) -> bool {
    !sending && (!text.trim().is_empty() || attachments > 0)
}

/// `words` as they go in at `cursor`, with a space on each side where the
/// text beside it isn't already whitespace.
pub(crate) fn spaced_insert(text: &str, cursor: usize, words: &str) -> String {
    let before = text.get(..cursor).and_then(|text| text.chars().next_back());
    let after = text.get(cursor..).and_then(|text| text.chars().next());
    let needs = |c: Option<char>| c.is_some_and(|c| !c.is_whitespace());
    let mut out = String::with_capacity(words.len() + 2);
    if needs(before) {
        out.push(' ');
    }
    out.push_str(words);
    if needs(after) {
        out.push(' ');
    }
    out
}

/// The line and character `offset` is at, both from 0, the way the text
/// field places its cursor.
pub(crate) fn position_of(text: &str, offset: usize) -> (u32, u32) {
    let before = text.get(..offset).unwrap_or(text);
    let line = before.matches('\n').count();
    let column = before.rsplit('\n').next().unwrap_or(before).chars().count();
    (
        u32::try_from(line).unwrap_or(u32::MAX),
        u32::try_from(column).unwrap_or(u32::MAX),
    )
}

/// What the "@" popup calls where a file was found.
pub(crate) const fn place_label(place: Place) -> &'static str {
    match place {
        Place::Folder => "Folder",
        Place::Project => "Project",
        Place::Scratch => "Scratch",
        Place::Output => "Output",
        Place::Home => "Home",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_field_grows_to_two_fifths_of_the_window() {
        assert_eq!(grow_rows(800. * GROW_SHARE, 20.), 16);
        assert_eq!(grow_rows(1000. * GROW_SHARE, 20.), 20);
    }

    #[test]
    fn the_field_always_keeps_one_line() {
        assert_eq!(grow_rows(12., 20.), 1);
        assert_eq!(grow_rows(800., 0.), 1);
    }

    fn command(name: &str) -> CommandOption {
        CommandOption {
            name: name.to_owned(),
            description: String::new(),
            argument_hint: String::new(),
            terminal_only: false,
        }
    }

    fn model(value: &str, display_name: &str) -> ModelOption {
        ModelOption {
            value: value.to_owned(),
            display_name: display_name.to_owned(),
            description: String::new(),
            thinking_levels: None,
            is_default: false,
            default_level: None,
        }
    }

    fn names(commands: &[&CommandOption]) -> Vec<String> {
        commands
            .iter()
            .map(|command| command.name.clone())
            .collect()
    }

    fn mention(start: usize, query: &str) -> Trigger {
        Trigger {
            kind: TriggerKind::Mention,
            start,
            query: query.to_owned(),
        }
    }

    fn command_trigger(query: &str) -> Trigger {
        Trigger {
            kind: TriggerKind::Command,
            start: 0,
            query: query.to_owned(),
        }
    }

    #[test]
    fn a_slash_at_the_start_opens_commands_while_the_cursor_is_in_the_first_word() {
        assert_eq!(trigger_at("/", 1), Some(command_trigger("")));
        assert_eq!(trigger_at("/com", 4), Some(command_trigger("com")));
        assert_eq!(trigger_at("/compact now", 3), Some(command_trigger("co")));
        assert_eq!(trigger_at("/compact now", 9), None);
        assert_eq!(trigger_at("/compact", 0), None);
    }

    #[test]
    fn a_slash_anywhere_else_is_just_text() {
        assert_eq!(trigger_at(" /com", 5), None);
        assert_eq!(trigger_at("and/or", 6), None);
        assert_eq!(trigger_at("see /usr", 8), None);
    }

    #[test]
    fn an_at_sign_opens_files_at_the_start_or_after_whitespace() {
        assert_eq!(trigger_at("@", 1), Some(mention(0, "")));
        assert_eq!(trigger_at("read @inv", 9), Some(mention(5, "inv")));
        assert_eq!(trigger_at("read\n@inv", 9), Some(mention(5, "inv")));
        assert_eq!(trigger_at("read @invoices now", 8), Some(mention(5, "in")));
        assert_eq!(trigger_at("read @inv now", 13), None);
        assert_eq!(trigger_at("me@example.com", 14), None);
    }

    #[test]
    fn multibyte_text_keeps_triggers_on_character_boundaries() {
        let text = "Grüße @Bü";
        assert_eq!(trigger_at(text, text.len()), Some(mention(8, "Bü")));
        // Inside the "ü" of "Grüße": not a boundary, so nothing opens.
        assert_eq!(trigger_at(text, 3), None);
        assert_eq!(trigger_at("/ü", 3), Some(command_trigger("ü")));
        assert_eq!(
            trigger_at("日本 @文", "日本 @文".len()),
            Some(mention(7, "文"))
        );
        assert_eq!(trigger_at("x", 10), None);
    }

    #[test]
    fn picking_a_command_replaces_the_first_word_and_adds_a_space() {
        let trigger = trigger_at("/com", 4).unwrap();
        assert_eq!(
            complete("/com", &trigger, "/compact"),
            Edit {
                text: "/compact ".to_owned(),
                cursor: 9
            }
        );
        let trigger = trigger_at("/co keep this", 2).unwrap();
        assert_eq!(
            complete("/co keep this", &trigger, "/compact"),
            Edit {
                text: "/compact keep this".to_owned(),
                cursor: 9
            }
        );
    }

    #[test]
    fn picking_a_file_replaces_the_mention_and_keeps_the_rest() {
        let text = "sum up @inv please";
        let trigger = trigger_at(text, 10).unwrap();
        let edit = complete(text, &trigger, "@Invoices/march.pdf");
        assert_eq!(edit.text, "sum up @Invoices/march.pdf please");
        assert_eq!(&edit.text[edit.cursor..], "please");

        let text = "Grüße @Bü";
        let trigger = trigger_at(text, text.len()).unwrap();
        let edit = complete(text, &trigger, "@\"Büro Notizen.md\"");
        assert_eq!(edit.text, "Grüße @\"Büro Notizen.md\" ");
        assert_eq!(edit.cursor, edit.text.len());
    }

    #[test]
    fn commands_that_start_with_the_query_come_before_scattered_ones() {
        let commands = [
            command("context"),
            command("compact"),
            command("cost"),
            command("doctor"),
            command("Clear"),
        ];
        assert_eq!(
            names(&matching_commands(&commands, "co")),
            ["compact", "context", "cost", "doctor"]
        );
        assert_eq!(names(&matching_commands(&commands, "CL")), ["Clear"]);
        // The tighter the letters sit, the higher the command.
        assert_eq!(
            names(&matching_commands(&commands, "ct")),
            ["doctor", "context", "cost", "compact"]
        );
        assert_eq!(matching_commands(&commands, "").len(), 5);
        assert_eq!(
            matching_commands(&commands, "zz"),
            Vec::<&CommandOption>::new()
        );
    }

    #[test]
    fn commands_that_only_work_in_the_terminal_stay_listed_but_come_last() {
        let terminal = |name: &str| CommandOption {
            terminal_only: true,
            ..command(name)
        };
        let commands = [
            terminal("color"),
            command("compact"),
            terminal("doctor"),
            command("context"),
        ];

        assert_eq!(
            names(&matching_commands(&commands, "co")),
            ["compact", "context", "color", "doctor"]
        );
        assert_eq!(names(&matching_commands(&commands, "")).len(), 4);
    }

    #[test]
    fn the_model_label_names_the_current_model() {
        let models = [
            model("default", "Default (recommended)"),
            model("opus", "Opus"),
            model("haiku", ""),
        ];
        assert_eq!(model_label(&models, None), "Default");
        assert_eq!(model_label(&models, Some("default")), "Default");
        assert_eq!(model_label(&models, Some("opus")), "Opus");
        assert_eq!(model_label(&models, Some("haiku")), "haiku");
        assert_eq!(model_label(&models, Some("claude-x-1")), "claude-x-1");
        assert_eq!(model_label(&[], Some("opus")), "opus");
    }

    #[test]
    fn on_the_default_the_label_names_the_model_the_harness_picks() {
        let models = [
            model("default", "Default (recommended)"),
            ModelOption {
                is_default: true,
                ..model("opus", "Opus 5.5")
            },
        ];
        assert_eq!(model_label(&models, None), "Opus 5.5");
        assert_eq!(model_label(&models, Some("default")), "Opus 5.5");
        // Codex lists no `default` of its own.
        assert_eq!(model_label(&models[1..], None), "Opus 5.5");
    }

    fn with_levels(
        value: &str,
        display_name: &str,
        levels: Option<&[ThinkingLevel]>,
    ) -> ModelOption {
        ModelOption {
            thinking_levels: levels.map(<[ThinkingLevel]>::to_vec),
            ..model(value, display_name)
        }
    }

    #[test]
    fn the_picker_shows_the_model_and_the_level_it_runs_at() {
        use ThinkingLevel::{High, Low, Max, Medium, Xhigh};
        let models = [
            with_levels(
                "default",
                "Default (recommended)",
                Some(&[Low, Medium, High]),
            ),
            with_levels("opus", "Opus 5.5", Some(&ThinkingLevel::ALL)),
            with_levels("plain", "Plain 1", Some(&[])),
            with_levels("older", "Older 2", None),
        ];

        assert_eq!(
            picker_label(&models, Some("opus"), Some(High)),
            "Opus 5.5 · High"
        );
        assert_eq!(
            picker_label(&models, Some("opus"), Some(Xhigh)),
            "Opus 5.5 · Extra high"
        );
        assert_eq!(
            picker_label(&models, Some("opus"), None),
            "Opus 5.5 · Default"
        );
        // A level the model doesn't offer shows as the closest it does.
        assert_eq!(picker_label(&models, None, Some(Max)), "Default · High");
        // A model the picker can't name says "Default" once, not twice.
        assert_eq!(picker_label(&models, None, None), "Default");
        assert_eq!(picker_label(&models, Some("plain"), Some(Max)), "Plain 1");
        assert_eq!(picker_label(&models, Some("plain"), None), "Plain 1");
        assert_eq!(picker_label(&models, Some("older"), None), "Older 2");
        // Claude Code didn't say what the model offers: the level as set.
        assert_eq!(
            picker_label(&models, Some("older"), Some(Max)),
            "Older 2 · Max"
        );
        assert_eq!(picker_label(&[], Some("opus"), Some(Low)), "opus · Low");
    }

    #[test]
    fn on_the_defaults_the_picker_names_the_model_and_says_default_for_the_level() {
        use ThinkingLevel::{High, Low, Medium, Xhigh};
        let models = [
            with_levels("default", "Default (recommended)", Some(&[Low, High])),
            ModelOption {
                is_default: true,
                ..with_levels("opus", "Opus 5.5", Some(&[Low, Medium, High]))
            },
        ];
        assert_eq!(picker_label(&models, None, None), "Opus 5.5 · Default");
        assert_eq!(picker_label(&models, None, Some(High)), "Opus 5.5 · High");
        // The level fits the levels of Claude Code's `default`.
        assert_eq!(picker_label(&models, None, Some(Xhigh)), "Opus 5.5 · High");
    }

    #[test]
    fn on_the_harness_level_the_picker_names_the_level_the_harness_runs_the_model_at() {
        use ThinkingLevel::{High, Low, Medium, Xhigh};
        let named = |level| ModelOption {
            default_level: Some(level),
            ..with_levels("opus", "Opus 5.5", Some(&ThinkingLevel::ALL))
        };
        let models = [
            ModelOption {
                is_default: true,
                ..named(Xhigh)
            },
            ModelOption {
                default_level: Some(Low),
                ..with_levels("fable", "Fable 5.1", Some(&[Low, Medium, High]))
            },
            with_levels("sonnet", "Sonnet 5.5", Some(&[Low, High])),
        ];

        assert_eq!(picker_label(&models, None, None), "Opus 5.5 · Extra high");
        assert_eq!(
            picker_label(&models, Some("fable"), None),
            "Fable 5.1 · Low"
        );
        // A level the Task picked wins over the Harness's.
        assert_eq!(
            picker_label(&models, Some("fable"), Some(High)),
            "Fable 5.1 · High"
        );
        // The Harness didn't say for this one.
        assert_eq!(
            picker_label(&models, Some("sonnet"), None),
            "Sonnet 5.5 · Default"
        );
    }

    #[test]
    fn only_a_model_that_lists_levels_offers_them() {
        use ThinkingLevel::{High, Low};
        assert_eq!(
            offered_levels(&with_levels("opus", "Opus", Some(&[Low, High]))),
            [Low, High]
        );
        assert_eq!(
            offered_levels(&with_levels("plain", "Plain", Some(&[]))),
            []
        );
        assert_eq!(offered_levels(&with_levels("older", "Older", None)), []);
    }

    #[test]
    fn the_default_model_is_current_when_the_task_has_none() {
        let default = model("default", "Default");
        let opus = model("opus", "Opus");
        assert!(is_current_model(&default, None));
        assert!(!is_current_model(&opus, None));
        assert!(is_current_model(&opus, Some("opus")));
        assert_eq!(model_choice(&default), None);
        assert_eq!(model_choice(&opus), Some("opus".to_owned()));
    }

    #[test]
    fn the_empty_field_says_who_to_ask_and_how_on_one_line() {
        assert_eq!(
            placeholder(Harness::Codex),
            "Ask Codex anything. Type / for commands or @ for files."
        );
        assert!(!placeholder(Harness::ClaudeCode).contains('\n'));
    }

    #[test]
    fn send_needs_text_or_an_attachment_and_nothing_on_its_way() {
        assert!(!can_send("  \n", 0, false));
        assert!(can_send("hi", 0, false));
        assert!(can_send("", 1, false));
        assert!(!can_send("hi", 1, true));
    }

    #[test]
    fn dictated_words_are_spaced_from_the_text_around_them() {
        assert_eq!(spaced_insert("", 0, "hello"), "hello");
        assert_eq!(spaced_insert("Say", 3, "hello"), " hello");
        assert_eq!(spaced_insert("Say ", 4, "hello"), "hello");
        assert_eq!(spaced_insert("Say there", 3, "hello"), " hello");
        assert_eq!(spaced_insert("Saythere", 3, "hello"), " hello ");
        assert_eq!(spaced_insert("Grüße", "Grü".len(), "x"), " x ");
    }

    #[test]
    fn positions_count_lines_and_characters() {
        assert_eq!(position_of("", 0), (0, 0));
        assert_eq!(position_of("ab\ncd", 4), (1, 1));
        assert_eq!(position_of("ü\nüx", "ü\nüx".len()), (1, 2));
    }
}
