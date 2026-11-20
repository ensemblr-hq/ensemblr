//! A Markdown table's syntax tree, read into a `model::table::Table`.

use gpui_component::text::markdown_ast::{AlignKind, Node};
use gpui_component::text::{MarkdownNode, MarkdownParseContext};

use super::NAME;
use crate::model::table::{Align, Cell, Look, Run, Table};

/// The most cells a table draws as one; a larger one shows as its source.
const MOST_CELLS: usize = 10_000;

/// The table `node` is, as a node of its own that `super::render` draws, or
/// `None` when it isn't a table.
pub(super) fn table(node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
    let Node::Table(table) = node else {
        return None;
    };
    let rows = table
        .children
        .iter()
        .filter_map(|row| match row {
            Node::TableRow(row) => Some(
                row.children
                    .iter()
                    .filter_map(|cell| match cell {
                        Node::TableCell(cell) => Some(self::cell(&cell.children, cx)),
                        _ => None,
                    })
                    .collect(),
            ),
            _ => None,
        })
        .collect::<Vec<Vec<Cell>>>();
    // Every row draws as wide as the longest: a long header over short rows
    // would make far more cells than the source holds.
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    if columns.saturating_mul(rows.len()) > MOST_CELLS {
        let source = node
            .position()
            .and_then(|at| cx.source().get(at.start.offset..at.end.offset))
            .unwrap_or_default();
        return Some(MarkdownNode::new(NAME, ()).text(source).markdown(source));
    }
    let align = table
        .align
        .iter()
        .map(|align| match align {
            AlignKind::Center => Align::Center,
            AlignKind::Right => Align::Right,
            AlignKind::Left | AlignKind::None => Align::Left,
        })
        .collect();
    let table = Table::new(align, rows);
    let text = table.text();
    let markdown = table.markdown.clone();
    Some(MarkdownNode::new(NAME, table).text(text).markdown(markdown))
}

/// A cell of `children`: its source is from its first child to its last,
/// without the pipes and spaces around it.
fn cell(children: &[Node], cx: &MarkdownParseContext<'_>) -> Cell {
    let mut runs = Vec::new();
    flatten(children, Look::default(), &mut runs);
    let source = children
        .first()
        .and_then(Node::position)
        .zip(children.last().and_then(Node::position))
        .and_then(|(first, last)| cx.source().get(first.start.offset..last.end.offset));
    // Without its source, as a cell can be while it streams in, its text is
    // what there is, its pipes escaped as a cell's are.
    let source = source.map_or_else(
        || {
            runs.iter()
                .map(|run| run.text.as_str())
                .collect::<String>()
                .replace('|', "\\|")
        },
        str::to_owned,
    );
    Cell { source, runs }
}

/// The text of `nodes` in runs of one look, `look` being what the nodes
/// around them set.
fn flatten(nodes: &[Node], look: Look, runs: &mut Vec<Run>) {
    for node in nodes {
        match node {
            Node::Text(text) => push(runs, &text.value, look),
            Node::InlineCode(code) => push(runs, &code.value, Look { code: true, ..look }),
            Node::InlineMath(math) => push(runs, &math.value, Look { code: true, ..look }),
            Node::Strong(strong) => flatten(
                &strong.children,
                Look {
                    strong: true,
                    ..look
                },
                runs,
            ),
            Node::Emphasis(emphasis) => flatten(
                &emphasis.children,
                Look {
                    emphasis: true,
                    ..look
                },
                runs,
            ),
            Node::Break(_) => push(runs, "\n", look),
            other => match other.children() {
                Some(children) => flatten(children, look, runs),
                None => push(runs, &other.to_string(), look),
            },
        }
    }
}

/// Adds `text` in `look` to `runs`, joining it to the last run when that
/// has the same look.
fn push(runs: &mut Vec<Run>, text: &str, look: Look) {
    if text.is_empty() {
        return;
    }
    match runs.last_mut() {
        Some(last) if last.look == look => last.text.push_str(text),
        _ => runs.push(Run {
            text: text.to_owned(),
            look,
        }),
    }
}
